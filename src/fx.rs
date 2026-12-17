//! One processor per layer. Every processor owns a stereo ring buffer (the
//! "disc"); DISC reads echoes from it, LOOP and SCRAMBLE re-read the past
//! from it, PIT uses it as a comb, PHASE as a flanger line. All memory is
//! allocated up front; changing a layer's type only clears it.

use crate::smear::Smear;
use crate::state::{burn_curve, div_idx, free_ms, grab_idx, grab_step, hash, loop_semis, qidx, scr_step, LType, DIVB, GRAB_DIVB, PHASE_SYNCB, SCR_SLICES};
use std::f32::consts::{PI, TAU};

pub struct Ctx {
    pub sr: f32,
    /// position in beats at this sample
    pub beat: f64,
    /// samples per beat
    pub spb: f64,
    /// seconds since the plugin started (free-running motion)
    pub t: f64,
}

pub struct Ring {
    b: Vec<[f32; 2]>,
    mask: usize,
    /// samples written so far (absolute write position)
    pub wc: u64,
}

impl Ring {
    pub fn new(len: usize) -> Self {
        let n = len.next_power_of_two();
        Ring { b: vec![[0.0; 2]; n], mask: n - 1, wc: 0 }
    }
    pub fn len(&self) -> usize {
        self.b.len()
    }
    pub fn clear(&mut self) {
        self.b.iter_mut().for_each(|v| *v = [0.0; 2]);
    }
    #[inline]
    pub fn push(&mut self, x: [f32; 2]) {
        let i = (self.wc as usize) & self.mask;
        self.b[i] = x;
        self.wc += 1;
    }
    #[inline]
    fn at(&self, i: i64) -> [f32; 2] {
        self.b[(i as usize) & self.mask]
    }
    /// one channel `d` samples back (fractional, cubic)
    #[inline]
    pub fn tap(&self, d: f32, ch: usize) -> f32 {
        let d = d.clamp(1.0, (self.b.len() - 4) as f32);
        let p = self.wc as f64 - d as f64;
        self.abs_ch(p, ch)
    }
    #[inline]
    pub fn abs_ch(&self, p: f64, ch: usize) -> f32 {
        let i = p.floor() as i64;
        let f = (p - i as f64) as f32;
        let (y0, y1, y2, y3) = (self.at(i - 1)[ch], self.at(i)[ch], self.at(i + 1)[ch], self.at(i + 2)[ch]);
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * f + c2) * f + c1) * f + y1
    }
    #[inline]
    pub fn abs(&self, p: f64) -> [f32; 2] {
        // never read what has not been written yet
        let p = p.min(self.wc as f64 - 3.0).max(self.wc as f64 - (self.b.len() - 4) as f64);
        [self.abs_ch(p, 0), self.abs_ch(p, 1)]
    }
}

#[derive(Clone, Copy, Default)]
struct Svf {
    a: f32,
    b: f32,
}

impl Svf {
    /// returns (low, band, high)
    #[inline]
    fn run(&mut self, x: f32, g: f32, k: f32) -> (f32, f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.b;
        let v1 = a1 * self.a + a2 * v3;
        let v2 = self.b + a2 * self.a + a3 * v3;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1, x - k * v1 - v2)
    }
}

#[inline]
fn ap_coef(f: f32, sr: f32) -> f32 {
    let t = (PI * (f / sr).clamp(0.0001, 0.49)).tan();
    (t - 1.0) / (t + 1.0)
}

#[inline]
fn onepole(f: f32, sr: f32) -> f32 {
    1.0 - (-TAU * (f / sr).min(0.49)).exp()
}

#[inline]
fn sat(x: f32) -> f32 {
    // linear up to 0.6, then a soft knee that meets it with the same value and
    // slope (the old version jumped from 0.6 to tanh(0.6) there: a click)
    let a = x.abs();
    if a < 0.6 {
        x
    } else {
        x.signum() * (0.6 + 0.4 * ((a - 0.6) / 0.4).tanh())
    }
}

#[inline]
fn q16(x: f32) -> i32 {
    (x.clamp(-1.0, 1.0) * 32767.0) as i32
}

const AP_N: usize = 36;

/// PHASE SHAPE: the sweep's form at phase `ph` (sweep `n` so far), -1..1.
/// 0 = the sine of every version before 0.5
pub fn lfo_shape(shape: usize, ph: f32, n: i64, id: i64) -> f32 {
    match shape {
        0 => (TAU * ph).sin(),
        1 => 4.0 * ((ph - 0.25).rem_euclid(1.0) - 0.5).abs() - 1.0,
        2 => {
            // DICE: a new random target every half sweep, glided to
            let q = ph * 2.0;
            let i = q.floor();
            let f = q - i;
            let k = n * 2 + i as i64;
            let (a, b) = (hash(k, 41, id) * 2.0 - 1.0, hash(k + 1, 41, id) * 2.0 - 1.0);
            let f = f * f * (3.0 - 2.0 * f);
            a + (b - a) * f
        }
        _ => {
            let st = ((ph.rem_euclid(1.0) * 8.0).floor() + 0.5) / 8.0;
            (TAU * st).sin()
        }
    }
}

pub struct Proc {
    pub ty: LType,
    pub id: u32,
    pub ring: Ring,
    sr: f32,
    noise: u32,
    // envelope of the input and of the output (the output one drives interference)
    env_in: f32,
    pub env_out: f32,
    // DISC
    dtime: f32,
    /// DIGI: the time it is fading away from, and how far the fade is (1 = done)
    dold: f32,
    dxf: f32,
    wear_g: f32,
    wear_chunk: i64,
    fb_lp: [f32; 2],
    fb_hp: [f32; 2],
    /// LOOP GUARD: the layers inside this disc's loop may not make the echo louder
    pub guard: crate::guard::Guard,
    digi: [f32; 2],
    digi_lp: [f32; 2],
    digi_ph: f32,
    // PIT
    svf: [Svf; 2],
    drift: f32,
    drift_tg: f32,
    drift_n: i64,
    comb_lp: [f32; 2],
    /// PIT HP / LADDER / VOWEL / MORPH (0.3)
    pub filt: Box<crate::filter::Filt>,
    // PIT HOLLOW / PHASE
    ap: [[f32; AP_N]; 2],
    apfb: [f32; 2],
    lfo: f64,
    lfo_b: f64,
    // LOOP
    seg: i64,
    seg_t: f64,
    seg_len: f64,
    pos: f64,
    rate: f64,
    rev: bool,
    gr: f32,
    // SCRAMBLE
    sl: i64,
    sl_t: f64,
    sw: bool,
    src0: f64,
    chunk: f64,
    srate: f64,
    gate: bool,
    mixsw: f32,
    sl_age: f64,
    slb: f64,
    gate_g: f32,
    // BURN
    hold: [f32; 2],
    hph: f32,
    tone: [[f32; 2]; 2],
    pub smear: Box<Smear>,
    // GRAB
    /// the pattern of this layer (the engine copies it in before each sample block)
    pub gp: [u8; 16],
    /// ADVANCED extras and patterns of this layer (0.5, copied in like gp)
    pub xa: [f32; 4],
    /// 0.5.1 milder resonance (false for 0.1.3 projects)
    pub tame: bool,
    pub xp: [i8; 32],
    /// SCRAMBLE: this slice's way (from the pattern), if it came from the pattern, backwards
    smode: u8,
    spat: bool,
    srev: bool,
    /// BURN PRE CUT
    pre_lp: [f32; 2],
    /// PHASE: whole sweeps so far (DICE shape)
    lfo_n: i64,
    g_fast: f32,
    g_slow: f32,
    g_cool: f64,
    g_pk: f32,
    /// where the grabbed hit starts (absolute ring position, < 0 = nothing yet)
    g_hit: f64,
    g_beat: i64,
    g_step: i64,
    g_cnt: u8,
    g_src: f64,
    g_t: f64,
    g_age: f64,
    /// the step's first strike is the live hit itself (it came right at the step)
    g_live: bool,
    g_lg: f32,
    g_ref: f32,
    // 0.5.2 LOOP: the head of the slice before keeps sounding for the crossfade
    xf_pos: f64,
    xf_rate: f64,
    xf_rev: bool,
    xf_g: f32,
    xf_n: f64,
    lp_g: f32,
    lp_cont: bool,
    /// HOLD: the slice group that shares one grab, where that grab ends
    hold_grp: i64,
    hold_n: i64,
    hold_end: f64,
    // 0.5.2 GRAB: the detector listens below the hats; LOCK keeps one hit per period
    g_lp: [f32; 2],
    g_lock: f64,
    g_lper: i64,
    /// a hit re-arms the detector only once it has died down (no second trigger inside a long kick)
    g_arm: bool,
    g_opk: f32,
}

impl Proc {
    pub fn new(sr: f32) -> Self {
        Proc {
            ty: LType::Disc,
            id: 0,
            ring: Ring::new((sr * 5.0) as usize),
            sr,
            noise: 0x1234_5678,
            env_in: 0.0,
            env_out: 0.0,
            dtime: 0.0,
            dold: 0.0,
            dxf: 1.0,
            wear_g: 1.0,
            wear_chunk: -1,
            fb_lp: [0.0; 2],
            fb_hp: [0.0; 2],
            guard: crate::guard::Guard::new(sr),
            digi: [0.0; 2],
            digi_lp: [0.0; 2],
            digi_ph: 0.0,
            svf: [Svf::default(); 2],
            drift: 0.0,
            drift_tg: 0.0,
            drift_n: -1,
            comb_lp: [0.0; 2],
            filt: Box::new(crate::filter::Filt::new(sr, 0)),
            ap: [[0.0; AP_N]; 2],
            apfb: [0.0; 2],
            lfo: 0.0,
            lfo_b: 0.0,
            seg: i64::MIN,
            seg_t: 0.0,
            seg_len: 1.0,
            pos: 0.0,
            rate: 1.0,
            rev: false,
            gr: 1.0,
            sl: i64::MIN,
            sl_t: 0.0,
            sw: false,
            src0: 0.0,
            chunk: 1.0,
            srate: 1.0,
            gate: false,
            mixsw: 0.0,
            sl_age: 0.0,
            slb: 0.0,
            gate_g: 1.0,
            hold: [0.0; 2],
            hph: 0.0,
            tone: [[0.0; 2]; 2],
            smear: Box::new(Smear::new()),
            gp: crate::state::grab_pat0(),
            xa: [0.0; 4],
            tame: true,
            xp: [0; 32],
            smode: 0,
            spat: false,
            srev: false,
            pre_lp: [0.0; 2],
            lfo_n: 0,
            g_fast: 0.0,
            g_slow: 0.0,
            g_cool: 0.0,
            g_pk: 0.0,
            g_hit: -1.0,
            g_beat: i64::MIN,
            g_step: i64::MIN,
            g_cnt: 0,
            g_src: 0.0,
            g_t: 0.0,
            g_age: 0.0,
            g_live: false,
            g_lg: 1.0,
            g_ref: 0.0,
            xf_pos: 0.0,
            xf_rate: 1.0,
            xf_rev: false,
            xf_g: 0.0,
            xf_n: 0.0,
            lp_g: 0.0,
            lp_cont: false,
            hold_grp: i64::MIN,
            hold_n: 1,
            hold_end: 0.0,
            g_lp: [0.0; 2],
            g_lock: -1.0,
            g_lper: i64::MIN,
            g_arm: true,
            g_opk: 0.0,
        }
    }

    /// a fresh disc for a layer (no allocation)
    pub fn reset(&mut self, ty: LType, id: u32, seed: u32) {
        self.ty = ty;
        self.id = id;
        self.ring.clear();
        self.filt.reset();
        self.noise = 0x1234_5678 ^ seed.wrapping_mul(2654435761);
        self.env_in = 0.0;
        self.env_out = 0.0;
        self.dtime = 0.0;
        self.dxf = 1.0;
        self.wear_g = 1.0;
        self.fb_lp = [0.0; 2];
        self.fb_hp = [0.0; 2];
        self.guard.reset();
        self.digi = [0.0; 2];
        self.digi_lp = [0.0; 2];
        self.svf = [Svf::default(); 2];
        self.comb_lp = [0.0; 2];
        self.ap = [[0.0; AP_N]; 2];
        self.apfb = [0.0; 2];
        self.seg = i64::MIN;
        self.sl = i64::MIN;
        self.slb = 0.0;
        self.sw = false;
        self.mixsw = 0.0;
        self.gate_g = 1.0;
        self.hold = [0.0; 2];
        self.tone = [[0.0; 2]; 2];
        self.g_fast = 0.0;
        self.g_slow = 0.0;
        self.g_pk = 0.0;
        self.g_ref = 0.0;
        self.g_hit = -1.0;
        self.g_beat = i64::MIN;
        self.g_step = i64::MIN;
        self.g_cnt = 0;
        self.xf_n = 0.0;
        self.lp_g = 0.0;
        self.hold_grp = i64::MIN;
        self.g_lp = [0.0; 2];
        self.g_lock = -1.0;
        self.g_lper = i64::MIN;
        self.g_arm = true;
        self.g_opk = 0.0;
        self.pre_lp = [0.0; 2];
        self.spat = false;
        self.srev = false;
        if ty == LType::Smear {
            self.smear.reset(seed);
        }
    }

    #[inline]
    fn rnd(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        self.noise as f32 / 4294967296.0
    }

    #[inline]
    fn follow_in(&mut self, x: [f32; 2]) -> f32 {
        let a = x[0].abs().max(x[1].abs());
        let c = if a > self.env_in { 0.02 } else { 0.0004 };
        self.env_in += (a - self.env_in) * c * (48000.0 / self.sr);
        self.env_in
    }

    #[inline]
    pub fn follow_out(&mut self, y: [f32; 2]) {
        let a = y[0].abs().max(y[1].abs());
        let c = if a > self.env_out { 0.01 } else { 0.0003 };
        self.env_out += (a - self.env_out) * c * (48000.0 / self.sr);
    }

    /// 0..1 loudness of this layer's output (what other layers read)
    pub fn level(&self) -> f32 {
        (self.env_out * 2.5).clamp(0.0, 1.0)
    }

    // ------------------------------------------------------------ DISC

    /// the echo the laser reads right now
    pub fn disc_read(&mut self, e: &[f32; 6], mode: u8, sync: bool, c: &Ctx) -> [f32; 2] {
        let sr = self.sr;
        let max = (self.ring.len() - 8) as f32;
        let target = if sync { (DIVB[div_idx(e[0])] * c.spb) as f32 } else { free_ms(e[0]) * 0.001 * sr };
        let target = target.clamp(16.0, max * 0.8);
        if self.dtime <= 0.0 {
            self.dtime = target;
        }
        // CLEAN glides a little, DIRTY drags like tape, SEEK slides (pitch).
        // DIGI jumps like a digital delay: a short crossfade to the new time,
        // no pitch sweep (a 10 ms glide used to chirp/click)
        // CLEAN also jumps when the new time is far away (a glide over a big
        // distance would read at many times the speed: a zip, not an echo)
        // GLIDE (ADVANCED): an own glide time, CLEAN then never jumps
        let glide = self.xa[0];
        let jump = mode == 1 || (mode == 0 && glide <= 0.0 && (target - self.dtime).abs() > 0.03 * sr);
        if jump {
            if self.dxf >= 1.0 && (target - self.dtime).abs() > 4.0 {
                self.dold = self.dtime;
                self.dtime = target;
                self.dxf = 0.0;
            }
        } else {
            let tau = if glide > 0.0 { 0.005 * 400f32.powf(glide) } else { [0.06, 0.01, 0.16, 0.8][mode as usize & 3] };
            self.dtime += (target - self.dtime) / (tau * sr);
        }
        let t = c.t as f32;
        let wob = if mode == 2 { e[2].max(0.15) } else { e[2] };
        let w = wob * (0.0035 * (TAU * 0.6 * t).sin() + 0.0012 * (TAU * 4.7 * t + 1.3).sin()) * sr;
        let sp = 1.0 + e[4] * 0.5;
        let dl = self.dtime + w;
        let dr = self.dtime * sp + w * 0.8;
        let mut r = [self.ring.tap(dl, 0), self.ring.tap(dr, 1)];
        if self.dxf < 1.0 {
            // equal power fade from the old read point (about 20 ms)
            let g = self.dxf * std::f32::consts::FRAC_PI_2;
            let (gn, go) = (g.sin(), g.cos());
            let o = [self.ring.tap(self.dold + w, 0), self.ring.tap(self.dold * sp + w * 0.8, 1)];
            r = [r[0] * gn + o[0] * go, r[1] * gn + o[1] * go];
            self.dxf = (self.dxf + 1.0 / (0.02 * sr)).min(1.0);
        }
        // WEAR: the laser loses whole chunks of the repeat
        let ch = (c.t * 25.0).floor() as i64;
        if ch != self.wear_chunk {
            self.wear_chunk = ch;
            let lose = hash(ch, 5, self.id as i64) < e[3] * 0.35;
            self.drift_tg = if lose { 0.08 } else { 1.0 };
        }
        self.wear_g += (self.drift_tg - self.wear_g) * (1.0 / (0.006 * sr));
        r[0] *= self.wear_g;
        r[1] *= self.wear_g;
        r
    }

    /// write the next revolution: the input plus the echo that came back
    /// through everything stacked above
    pub fn disc_write(&mut self, dry: [f32; 2], w: [f32; 2], e: &[f32; 6], mode: u8) {
        let sr = self.sr;
        let fb = e[1] * 1.05;
        let mut cross = e[4] * 0.5;
        if self.xa[2] > 0.0 {
            // PING (ADVANCED): every repeat crosses to the other side
            cross += (1.0 - cross) * self.xa[2];
        }
        let f = [(w[0] * (1.0 - cross) + w[1] * cross) * fb, (w[1] * (1.0 - cross) + w[0] * cross) * fb];
        let mut fc = 400.0 * 45f32.powf(e[5]);
        if mode == 2 {
            fc *= 0.6;
        }
        let a = onepole(fc, sr);
        let hpa = onepole(25.0, sr);
        let mut x = [0.0; 2];
        for ch in 0..2 {
            self.fb_lp[ch] += (f[ch] - self.fb_lp[ch]) * a;
            self.fb_hp[ch] += (self.fb_lp[ch] - self.fb_hp[ch]) * hpa;
            x[ch] = dry[ch] + self.fb_lp[ch] - self.fb_hp[ch];
        }
        if mode != 1 {
            // keep the DIGI state where the signal is, so switching to it is smooth
            self.digi = x;
            self.digi_lp = x;
        }
        match mode {
            1 => {
                // DIGI: every repeat is resampled (16 kHz) and requantised (10 bit)
                // again. dithered, so decaying tails turn to hiss instead of
                // crackle, and the steps are smoothed (a DAC's output filter)
                let grit = self.xa[1];
                self.digi_ph += if grit > 0.0 { 16000.0 * (1.0 - 0.85 * grit) } else { 16000.0 } / sr;
                if self.digi_ph >= 1.0 {
                    self.digi_ph -= 1.0;
                    let d = self.rnd() - self.rnd();
                    // DIGI GRIT (ADVANCED): fewer bits
                    let q = if grit > 0.0 { 2f32.powf(9.0 - 7.0 * grit) } else { 512.0 };
                    for ch in 0..2 {
                        self.digi[ch] = ((x[ch] * q) + d).round() / q;
                    }
                }
                let a = onepole(7000.0, sr);
                for ch in 0..2 {
                    self.digi_lp[ch] += (self.digi[ch] - self.digi_lp[ch]) * a;
                }
                x = [sat(self.digi_lp[0]), sat(self.digi_lp[1])];
            }
            2 => {
                let h = (self.rnd() - 0.5) * e[3] * 0.006;
                x = [(x[0] * 1.3).tanh() / 1.3 + h, (x[1] * 1.3).tanh() / 1.3 + h];
            }
            _ => x = [sat(x[0]), sat(x[1])],
        }
        self.ring.push(x);
    }

    // ------------------------------------------------------------ the rest

    pub fn process(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8, c: &Ctx) -> [f32; 2] {
        let y = match self.ty {
            LType::Disc => x, // handled by the stack (it needs the layers above)
            LType::Pit => self.pit(x, e, mode, c),
            LType::Smear => {
                self.smear.drawn = self.xa[0];
                self.smear.xp = self.xp;
                let wet = self.smear.process(x, e, mode);
                [x[0] + wet[0] * 0.75, x[1] + wet[1] * 0.75]
            }
            LType::Loop if self.tame => self.looper2(x, e, mode, c),
            LType::Loop => self.looper(x, e, mode, c),
            LType::Scramble => self.scramble(x, e, mode, c),
            LType::Burn => self.burn(x, e, mode),
            LType::Phase => self.phase(x, e, mode, c),
            LType::Grab => self.grab(x, e, mode, c),
        };
        let y = [if y[0].is_finite() { y[0] } else { 0.0 }, if y[1].is_finite() { y[1] } else { 0.0 }];
        self.follow_out(y);
        y
    }

    fn pit(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8, c: &Ctx) -> [f32; 2] {
        if mode >= 4 {
            self.filt.tame = self.tame;
            return self.filt.process(x, e, mode, c.t);
        }
        let sr = self.sr;
        let env = self.follow_in(x);
        // DRIFT: the filter wanders by itself
        let n = (c.t * 2.5).floor() as i64;
        if n != self.drift_n {
            self.drift_n = n;
            self.drift_tg = hash(n, 11, self.id as i64) * 2.0 - 1.0;
        }
        self.drift += (self.drift_tg - self.drift) * (1.0 / (0.35 * sr));
        let oct = e[3] * 2.5 * self.drift + e[2] * 5.0 * (env * 3.0).min(1.0);
        let f = (40.0 * 500f32.powf(e[0]) * 2f32.powf(oct)).clamp(20.0, sr * 0.45);
        let g = 1.0 + e[4] * 9.0;
        let gn = g.powf(-0.6);
        let r = crate::filter::tame_r(e[1], self.tame);
        let k = 2.0 - 1.94 * r;
        let rc = crate::filter::res_comp(k, self.tame);
        let gg = (PI * f / sr).tan();
        let mut out = [0.0; 2];
        for ch in 0..2 {
            let xd = (x[ch] * g).tanh() * gn;
            let wet = match mode {
                0 => self.svf[ch].run(xd, gg, k).0 * rc,
                1 => self.svf[ch].run(xd, gg, k).1 * k * 1.4,
                2 => {
                    let d = (sr / f.min(4000.0)).clamp(2.0, 4000.0);
                    let y = xd + self.ring.tap(d, ch) * r * 0.95;
                    self.comb_lp[ch] += (y - self.comb_lp[ch]) * 0.6;
                    y * (1.0 - r * 0.45)
                }
                _ => {
                    // HOLLOW: the pit is a quarter wave deep, the reflection cancels
                    let a = ap_coef(f, sr);
                    let mut v = xd + self.apfb[ch] * r * 0.6;
                    for s in 0..4 {
                        let st = &mut self.ap[ch][s];
                        let y = a * v + *st;
                        *st = v - a * y;
                        v = y;
                    }
                    self.apfb[ch] = v;
                    (xd + v) * 0.5
                }
            };
            out[ch] = x[ch] * (1.0 - e[5]) + wet * e[5];
        }
        if mode == 2 {
            self.ring.push([self.comb_lp[0], self.comb_lp[1]]);
        }
        out
    }

    fn looper(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8, c: &Ctx) -> [f32; 2] {
        let sr = self.sr as f64;
        let len_b = 2f64.powi((e[1] * 5.0).round() as i32 - 4);
        let seg = (c.beat / len_b).floor() as i64;
        if seg != self.seg {
            self.seg = seg;
            let sd = self.id as i64 * 31 + 7;
            let (h1, h2) = (hash(seg, 3, sd), hash(seg, 4, sd));
            let semis = loop_semis(seg, e, mode, &self.xa, &self.xp, self.id).0;
            self.rate = 2f64.powf(semis as f64 / 12.0);
            self.rev = (mode == 2) ^ (h2 < e[3] * 0.8);
            self.seg_len = (len_b * c.spb).max(64.0);
            self.seg_t = (c.beat - seg as f64 * len_b) * c.spb;
            let mut jit = h1 as f64 * e[2] as f64 * self.seg_len * 2.0;
            if self.xa[1] > 0.0 {
                // REACH: grab it from further back (up to two beats)
                jit += (self.xa[1] as f64 * 2.0 * c.spb).min(self.ring.len() as f64 * 0.3);
            }
            let wc = self.ring.wc as f64;
            self.pos = if self.rev { wc - jit - 4.0 } else { wc - self.seg_len * self.rate - jit - 4.0 };
        }
        let ph = (self.seg_t / self.seg_len).clamp(0.0, 1.0) as f32;
        let s = self.ring.abs(self.pos);
        self.pos += if self.rev { -self.rate } else { self.rate };
        let fs = 0.002 * sr;
        let edge = (self.seg_t / fs).min((self.seg_len - self.seg_t) / fs).clamp(0.0, 1.0) as f32;
        self.seg_t += 1.0;
        let fade = 1.0 - e[4] * 0.85 * ph;
        let pieces = 2.0 + (e[5] * 14.0).floor();
        let gt = if e[5] >= 0.08 && ((ph * pieces).floor() as i32) % 2 == 1 { 0.15 } else { 1.0 };
        self.gr += (gt - self.gr) * (1.0 / (0.001 * self.sr));
        self.ring.push(x);
        let g = fade * edge * self.gr;
        [s[0] * g, s[1] * g]
    }

    /// LOOP since 0.5.2 (0.1.3 projects keep `looper`): slices start on the
    /// grid, the slice before crossfades out instead of leaving a gap, the
    /// new slice keeps its attack, and HOLD replays one grab for 2..16 slices.
    fn looper2(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8, c: &Ctx) -> [f32; 2] {
        let sr = self.sr as f64;
        let len_b = 2f64.powi((e[1] * 5.0).round() as i32 - 4);
        let seg = (c.beat / len_b).floor() as i64;
        let xfl = 0.0015 * sr;
        if seg != self.seg {
            let first = self.seg == i64::MIN;
            if !first {
                // the old head plays on and fades (no hole between slices)
                self.xf_pos = self.pos;
                self.xf_rate = self.rate;
                self.xf_rev = self.rev;
                self.xf_g = self.lp_g;
                self.xf_n = xfl;
            }
            self.seg = seg;
            let sd = self.id as i64 * 31 + 7;
            let semis = loop_semis(seg, e, mode, &self.xa, &self.xp, self.id).0;
            self.rate = 2f64.powf(semis as f64 / 12.0);
            self.seg_len = (len_b * c.spb).max(64.0);
            self.seg_t = (c.beat - seg as f64 * len_b) * c.spb;
            // HOLD: n slices share one grab (fewer if the disc is too short for it)
            let mut n = crate::state::LOOP_HOLD[crate::state::loop_hold_idx(self.xa[2])] as i64;
            let room = self.ring.len() as f64 * 0.85;
            while n > 1 && (n as f64 + 4.0) * self.seg_len * self.rate.max(1.0) + 2.0 * c.spb > room {
                n /= 2;
            }
            let grp = seg.div_euclid(n);
            let (h1, h2) = (hash(grp, 3, sd), hash(grp, 4, sd));
            self.rev = (mode == 2) ^ (h2 < e[3] * 0.8);
            if grp != self.hold_grp || n != self.hold_n {
                self.hold_grp = grp;
                self.hold_n = n;
                // JITTER and REACH move the grab by whole grid steps
                let mut jit = h1 as f64 * e[2] as f64 * self.seg_len * 2.0;
                if self.xa[1] > 0.0 {
                    jit += (self.xa[1] as f64 * 2.0 * c.spb).min(self.ring.len() as f64 * 0.3);
                }
                let q = len_b.min(0.25) * c.spb;
                jit = (jit / q).round() * q;
                // measured from the grid line, not from where this block began
                self.hold_end = self.ring.wc as f64 - self.seg_t - jit;
            }
            // 0.5 ms of run-up, so the slice's first transient lands after the fade in
            let run = 0.0005 * sr * self.rate;
            let start = if self.rev { self.hold_end + run } else { self.hold_end - self.seg_len * self.rate - run };
            self.pos = start + if self.rev { -self.seg_t * self.rate } else { self.seg_t * self.rate };
            // the new slice simply goes on where the old head is: no crossfade
            // (two heads on the same audio would add up to a bump)
            self.lp_cont = !first && self.rev == self.xf_rev && (self.rate - self.xf_rate).abs() < 1e-9 && (self.pos - self.xf_pos).abs() < 1.5;
            if first || self.lp_cont {
                self.xf_n = 0.0;
            }
        }
        let ph = (self.seg_t / self.seg_len).clamp(0.0, 1.0) as f32;
        let s = self.ring.abs(self.pos);
        self.pos += if self.rev { -self.rate } else { self.rate };
        // the new slice comes in within 0.25 ms (keeps its attack), the old one leaves in 1.5 ms
        let sm = |w: f64| {
            let w = w.clamp(0.0, 1.0) as f32;
            w * w * (3.0 - 2.0 * w)
        };
        let win = if self.lp_cont { 1.0 } else { sm(self.seg_t / (0.00025 * sr)) };
        self.seg_t += 1.0;
        let fade = 1.0 - e[4] * 0.85 * ph;
        let pieces = 2.0 + (e[5] * 14.0).floor();
        let gt = if e[5] >= 0.08 && ((ph * pieces).floor() as i32) % 2 == 1 { 0.15 } else { 1.0 };
        self.gr += (gt - self.gr) * (1.0 / (0.001 * self.sr));
        let g = fade * self.gr;
        self.lp_g = g;
        let mut y = [s[0] * g * win, s[1] * g * win];
        if self.xf_n > 0.0 {
            let w = sm(self.xf_n / xfl) * self.xf_g;
            let o = self.ring.abs(self.xf_pos);
            self.xf_pos += if self.xf_rev { -self.xf_rate } else { self.xf_rate };
            y[0] += o[0] * w;
            y[1] += o[1] * w;
            self.xf_n -= 1.0;
        }
        self.ring.push(x);
        y
    }

    fn scramble(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8, c: &Ctx) -> [f32; 2] {
        let sr = self.sr as f64;
        // SLICE only takes effect at the next slice edge, so a mod or link
        // moving it never cuts a slice in half
        let want = SCR_SLICES[((e[0] * 5.0).round() as usize).min(5)];
        if self.slb <= 0.0 {
            self.slb = want;
        }
        let mut slice_b = self.slb;
        let mut sl = (c.beat / slice_b).floor() as i64;
        if sl != self.sl && want != slice_b {
            slice_b = want;
            self.slb = want;
            sl = (c.beat / slice_b).floor() as i64;
        }
        let slice_s = (slice_b * c.spb).max(64.0);
        if sl != self.sl {
            self.sl = sl;
            let sd = self.id as i64 * 17 + 3;
            let (sw, sm, gate, pat) = scr_step(sl, e, mode, &self.xa, &self.xp, self.id);
            self.sw = sw;
            self.smode = sm;
            self.spat = pat;
            self.srev = sw && self.xa[1] > 0.0 && hash(sl, 33, sd) < self.xa[1];
            let mode = if pat { sm } else { mode };
            self.sl_t = (c.beat - sl as f64 * slice_b) * c.spb;
            self.sl_age = 0.0;
            let wc = self.ring.wc as f64 - self.sl_t;
            let back = 1.0 + (hash(sl, 2, sd) * (1.0 + e[3] * 15.0)).floor() as f64;
            let reps = 1.0 + (e[2] * 3.0).floor() as f64;
            match mode {
                0 => {
                    self.src0 = wc - slice_s;
                    self.chunk = slice_s / (1.0 + (e[2] * 7.0).floor() as f64);
                }
                3 => {
                    self.src0 = wc - back * slice_s;
                    self.chunk = (slice_s / 16.0 / (1.0 + e[2] as f64 * 3.0)).max(0.004 * sr);
                }
                _ => {
                    self.src0 = wc - back * slice_s;
                    self.chunk = slice_s / reps;
                }
            }
            self.srate = 2f64.powf((e[4] as f64 - 0.5) * 2.0);
            self.gate = gate;
        }
        // v = the replayed slice (dips to silence between repeats),
        // g = how much of it replaces the live signal (fades at slice edges,
        // so leaving or entering a scrambled slice never jumps)
        let mut v = [0.0f32; 2];
        let mut g = 0.0f32;
        let mode = if self.spat { self.smode } else { mode };
        if self.sw {
            let off = (self.sl_t * self.srate) % self.chunk;
            let fl = 0.003 * sr; // 3 ms edges: crisp, but no click
            let sm = |w: f64| {
                let w = w.clamp(0.0, 1.0) as f32;
                w * w * (3.0 - 2.0 * w)
            };
            let w = sm((off / fl).min((self.chunk - off) / fl));
            // age, not position: a mod or link can move SLICE so a new slice starts midway
            g = sm((self.sl_age / fl).min((slice_s - self.sl_t) / fl));
            let s = self.ring.abs(self.src0 + if self.srev { self.chunk - off } else { off });
            v = [s[0] * w, s[1] * w];
            if mode == 2 {
                // XOR: the bits of the live sample against the bits of the old one
                for ch in 0..2 {
                    let xo = (q16(x[ch]) ^ q16(s[ch])) as f32 / 32768.0;
                    v[ch] = (s[ch] * 0.3 + xo.clamp(-1.0, 1.0) * 0.7) * w;
                }
            }
        }
        self.sl_t += 1.0;
        self.sl_age += 1.0;
        let k = 1.0 / (0.003 * self.sr);
        self.mixsw = g;
        self.gate_g += ((if self.gate { 0.0 } else { 1.0 }) - self.gate_g) * k;
        self.ring.push(x);
        [(x[0] * (1.0 - g) + v[0] * g) * self.gate_g, (x[1] * (1.0 - g) + v[1] * g) * self.gate_g]
    }

    /// GRAB: where the current step reads from (absolute ring position; tests)
    pub fn grab_src(&self) -> f64 {
        self.g_src
    }

    /// GRAB: where the hit really began. The detector fires a few ms into the
    /// hit; look back (up to 10 ms) for the last quiet millisecond before it
    fn hit_start(&self, wc: f64) -> f64 {
        let blk = (0.001 * self.sr as f64).max(8.0);
        let pk = |from: f64| -> f32 {
            let mut m = 0.0f32;
            let mut p = from;
            while p < from + blk {
                let v = self.ring.abs(p.floor());
                m = m.max(v[0].abs()).max(v[1].abs());
                p += 1.0;
            }
            m
        };
        let now = pk(wc - blk);
        let mut p = wc - blk;
        for _ in 0..10 {
            let q = p - blk;
            if pk(q) < now * 0.12 {
                return p - 0.0005 * self.sr as f64;
            }
            p = q;
        }
        wc - 0.002 * self.sr as f64
    }

    /// GRAB: catch a hit, play it back on the 16 steps (a step can ratchet)
    fn grab(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8, c: &Ctx) -> [f32; 2] {
        let sr = self.sr as f64;
        let k48 = 48000.0 / self.sr;
        let wc = self.ring.wc as f64;
        // the hit detector: a fast envelope jumps over a slow one. Since 0.5.2 it
        // listens below about 1.5 kHz, so hi-hats rarely count as hits, and its
        // floor sits at -56 dB, so quiet tracks are caught like loud ones
        let lpa = 1.0 - (-TAU * 1500.0 / self.sr).exp();
        self.g_lp[0] += (x[0] - self.g_lp[0]) * lpa;
        self.g_lp[1] += (x[1] - self.g_lp[1]) * lpa;
        let a = self.g_lp[0].abs().max(self.g_lp[1].abs());
        self.g_fast += (a - self.g_fast) * if a > self.g_fast { 0.3 } else { 0.0015 * k48 };
        self.g_slow += (a - self.g_slow) * 0.00014 * k48;
        self.g_cool += 1.0;
        let mut onset = false;
        // only hits that matter: louder than about half of the last beat's loudest
        self.g_ref = (self.g_ref * (1.0 - 1.0 / (2.0 * c.spb.max(1.0))) as f32).max(self.g_fast);
        let mut start = wc - 0.002 * sr;
        if !self.g_arm {
            self.g_opk = self.g_opk.max(self.g_fast);
            if self.g_fast < self.g_opk * 0.35 {
                self.g_arm = true;
            }
        }
        if self.g_arm && self.g_fast > self.g_slow * 1.9 + 0.0015 && self.g_fast > self.g_ref * 0.45 && self.g_cool > 0.06 * sr {
            self.g_cool = 0.0;
            self.g_arm = false;
            self.g_opk = self.g_fast;
            onset = true;
            start = self.hit_start(wc);
            match mode {
                0 => self.g_hit = start,
                2 => {
                    if self.g_fast > self.g_pk * 0.92 || self.g_hit < 0.0 {
                        self.g_pk = self.g_fast;
                        self.g_hit = start;
                    }
                }
                _ => {}
            }
        }
        // LOUD forgets the old peak over about two bars
        self.g_pk *= (1.0 - 1.0 / (8.0 * c.spb.max(1.0))) as f32;
        if mode == 1 || self.g_hit < 0.0 {
            // BEAT: the beat before, on the grid (so it is always in the past)
            let b = c.beat.floor() as i64;
            if b != self.g_beat {
                self.g_beat = b;
                if mode == 1 || self.g_hit < 0.0 {
                    let into = (c.beat - b as f64) * c.spb;
                    self.g_hit = wc - into - c.spb;
                }
            }
        }
        // the step grid
        let div = GRAB_DIVB[grab_idx(e[1])];
        let st = (c.beat / div).floor() as i64;
        let step_s = (div * c.spb).max(64.0);
        if st != self.g_step {
            self.g_step = st;
            self.g_cnt = grab_step(&self.gp, st, e[2], self.id as i64).0;
            self.g_t = (c.beat - st as f64 * div) * c.spb;
            self.g_age = 0.0;
            self.g_live = false;
            self.g_src = self.g_hit.max(wc - self.ring.len() as f64 * 0.9);
            // LOCK: one hit for the whole bar (or two); a new one at the period's start
            let lock = crate::state::GRAB_LOCK[crate::state::grab_lock_idx(self.xa[0])] as f64;
            if lock > 0.0 {
                let per = (c.beat / (4.0 * lock)).floor() as i64;
                if per != self.g_lper || self.g_lock < wc - self.ring.len() as f64 * 0.85 {
                    self.g_lper = per;
                    self.g_lock = self.g_src;
                }
                self.g_src = self.g_lock;
            } else {
                self.g_lper = i64::MIN;
            }
        }
        // a hit right at the start of a step: that hit is the first strike
        // (it plays live) and the ratchet repeats it
        let locked = self.xa[0] > 0.17;
        let lock_first = locked && self.g_t < 0.025 * sr && {
            let lock = crate::state::GRAB_LOCK[crate::state::grab_lock_idx(self.xa[0])] as f64;
            ((c.beat / (4.0 * lock)).fract() * 4.0 * lock) < GRAB_DIVB[grab_idx(e[1])] + 1e-9
        };
        if onset && mode != 1 && self.g_cnt > 0 && self.g_t < 0.025 * sr && self.g_t < step_s / self.g_cnt as f64 * 0.5 && (!locked || lock_first) {
            self.g_live = true;
            if mode == 2 && self.g_hit != start {
                // LOUD keeps its loud hit, but a new hit still plays through
            } else {
                self.g_src = start;
                if locked {
                    self.g_lock = start;
                }
            }
        }
        let mut v = [0.0f32; 2];
        let mut g = 0.0f32;
        if self.g_cnt > 0 {
            let cnt = self.g_cnt as f64;
            let sub = step_s / cnt;
            let n = (self.g_t / sub).floor().min(cnt - 1.0);
            let off = self.g_t - n * sub;
            let len = (sub * (0.08 + 0.92 * e[0] as f64)).max(0.002 * sr);
            let semis = (e[3] as f64 - 0.5) * (12.0 + 12.0 * n);
            let rate = 2f64.powf(semis / 12.0);
            let rp = (self.g_src + off * rate).min(wc - 4.0);
            let sm = |w: f64| {
                let w = w.clamp(0.0, 1.0) as f32;
                w * w * (3.0 - 2.0 * w)
            };
            let fl = 0.002 * sr;
            let w = sm((off / fl).min((len - off) / fl));
            let amp = (1.0 - e[4] * 0.85).powi(n as i32) * (1.0 - e[4] * 0.6 * (off / len).min(1.0) as f32);
            let s = self.ring.abs(rp);
            // 0.5.2: the strikes are kicks and snares now (not hats), so they sit
            // 2 dB lower to keep the presets about as loud as before
            let amp = amp * 0.8;
            v = [s[0] * w * amp, s[1] * w * amp];
            g = sm((self.g_age / fl).min((step_s - self.g_t) / fl)) * e[5];
            if self.g_live && n == 0.0 {
                g *= self.g_lg;
            }
        }
        // the live first strike fades the grab out in 2 ms
        let lg_t = if self.g_live { 0.0 } else { 1.0 };
        self.g_lg += (lg_t - self.g_lg) * (1.0 / (0.002 * self.sr));
        if self.g_cnt > 0 && self.g_live && self.g_t >= step_s / self.g_cnt as f64 {
            self.g_lg = 1.0;
        }
        self.g_t += 1.0;
        self.g_age += 1.0;
        self.mixsw = g;
        self.ring.push(x);
        [x[0] * (1.0 - g) + v[0] * g, x[1] * (1.0 - g) + v[1] * g]
    }

    fn burn(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8) -> [f32; 2] {
        let sr = self.sr;
        let env = self.follow_in(x);
        let g = 1.0 + e[0] * 24.0;
        let comp = 1.0 / (1.0 + e[0] * 0.8);
        let mut tgt = 400.0 * 110f32.powf(e[2]);
        if mode == 2 {
            tgt = tgt.min(26040.0);
        }
        self.hph += tgt / sr;
        let take = self.hph >= 1.0;
        if take {
            self.hph -= 1.0;
        }
        let lv = if mode == 2 { 2f32.powf(1.0 + e[1] * 11.0) } else { 2f32.powf(1.0 + e[1] * 15.0) } * 0.5;
        let tone = onepole(300.0 * 60f32.powf(e[4]), sr);
        let nz = e[3] * 0.25 * (env * 4.0).min(1.0) * (self.rnd() * 2.0 - 1.0) * if self.rnd() < 0.3 { 1.0 } else { 0.2 };
        let mut out = [0.0; 2];
        let (own, cut) = (self.xa[0], self.xa[1]);
        let pa = if cut > 0.0 { onepole(30.0 * 15f32.powf(cut), sr) } else { 0.0 };
        for ch in 0..2 {
            let mut xi = x[ch];
            if cut > 0.0 {
                // PRE CUT: the lows leave before the burn
                self.pre_lp[ch] += (xi - self.pre_lp[ch]) * pa;
                xi -= self.pre_lp[ch];
            }
            let xd = xi * g;
            let mut y = match mode {
                0 => (xd * 1.2).sin(),
                1 => {
                    let s = if xd >= 0.0 { 1.0 } else { -1.0 };
                    s * (env * 2.5).min(1.0) * 0.8
                }
                2 => (xd * 0.7).tanh(),
                _ => xd.clamp(-0.9, 0.9),
            } * comp;
            if own > 0.0 {
                // OWN CURVE: the curve drawn on the page
                y += (burn_curve(&self.xp, xd.clamp(-1.0, 1.0)) * comp - y) * own;
            }
            if mode != 1 {
                y = (y * lv).round() / lv;
            }
            if take || tgt >= sr {
                self.hold[ch] = y;
            }
            let mut v = self.hold[ch] + nz;
            for st in self.tone[ch].iter_mut() {
                *st += (v - *st) * tone;
                v = *st;
            }
            out[ch] = x[ch] * (1.0 - e[5]) + v * e[5];
        }
        out
    }

    fn phase(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8, c: &Ctx) -> [f32; 2] {
        let sr = self.sr;
        let rate = 0.03 * 2f64.powf(e[0] as f64 * 8.0);
        let sync = qidx(self.xa[1], PHASE_SYNCB.len());
        if sync > 0 {
            // SYNC: the sweep locks to the bar
            let b = c.beat / PHASE_SYNCB[sync];
            self.lfo = b.rem_euclid(1.0);
            self.lfo_n = b.floor() as i64;
            self.lfo_b = (b * 1.37).rem_euclid(1.0);
        } else {
            let nl = self.lfo + rate / sr as f64;
            if nl >= 1.0 {
                self.lfo_n += 1;
            }
            self.lfo = nl.fract();
            // the second WOBBLE voice runs on its own phase (1.37 x lfo jumped when lfo wrapped)
            self.lfo_b = (self.lfo_b + 1.37 * rate / sr as f64).fract();
        }
        let shape = qidx(self.xa[0], 4);
        let (lfo_n, sid) = (self.lfo_n, self.id as i64);
        let wave = move |ph: f32| -> f32 { lfo_shape(shape, ph, lfo_n, sid) };
        let mut out = [0.0; 2];
        let fb = e[3];
        match mode {
            0 => {
                // STAGES morphs between stage counts (switching them used to click)
                let sc = e[2] * 5.0;
                let lo = sc.floor().min(4.0);
                let fr = (sc - lo).clamp(0.0, 1.0);
                let (n_lo, n_hi) = (2 + 2 * lo as usize, 4 + 2 * lo as usize);
                let fc = 100.0 * 40f32.powf(e[5]);
                for ch in 0..2 {
                    let ph = self.lfo as f32 + ch as f32 * e[4] * 0.5;
                    let f = fc * 2f32.powf(e[1] * 3.0 * wave(ph));
                    let a = ap_coef(f, sr);
                    let mut v = x[ch] + self.apfb[ch] * fb * 0.85;
                    let mut at_lo = 0.0;
                    for s in 0..n_hi {
                        let st = &mut self.ap[ch][s];
                        let y = a * v + *st;
                        *st = v - a * y;
                        v = y;
                        if s + 1 == n_lo {
                            at_lo = v;
                        }
                    }
                    let v = at_lo + (v - at_lo) * fr;
                    self.apfb[ch] = sat(v);
                    out[ch] = (x[ch] + v) * 0.6;
                }
            }
            1 | 3 => {
                // FLANGE: up to three voices; STAGES fades them in one after
                // another (switching the count used to jump)
                let nv = if mode == 1 { e[2] * 2.0 } else { 1.0 };
                let base = if mode == 1 { 0.0003 * 25f32.powf(e[5]) } else { 0.003 + e[5] * 0.02 } * sr;
                let dep = if mode == 1 { e[1] * 0.95 } else { e[1] * 0.8 };
                let mut wet = [0.0; 2];
                for ch in 0..2 {
                    let mut norm = 0.0;
                    for v in 0..3 {
                        let g = if mode == 1 {
                            (nv - v as f32 + 1.0).clamp(0.0, 1.0)
                        } else if v == 0 {
                            1.0
                        } else if v == 1 {
                            e[2]
                        } else {
                            0.0
                        };
                        if g <= 0.0 {
                            continue;
                        }
                        let off = if mode == 1 { v as f32 / 3.0 } else { v as f32 * 0.5 };
                        let ph = if v == 1 && mode == 3 { self.lfo_b } else { self.lfo } as f32 + ch as f32 * e[4] * 0.5 + off;
                        let d = base * (1.0 + dep * wave(ph));
                        wet[ch] += self.ring.tap(d.max(2.0), ch) * g;
                        norm += g;
                    }
                    wet[ch] /= norm.max(1.0);
                    out[ch] = if mode == 1 { (x[ch] + wet[ch]) * 0.6 } else { x[ch] * 0.3 + wet[ch] * 0.75 };
                }
                let k = if mode == 1 { 0.9 } else { 0.7 };
                self.ring.push([sat(x[0] + wet[0] * fb * k), sat(x[1] + wet[1] * fb * k)]);
            }
            _ => {
                // BARBER: three phasers rising forever, each fading in and out
                let sc = e[2] * 4.0;
                let lo = sc.floor().min(3.0);
                let fr = (sc - lo).clamp(0.0, 1.0);
                let (n_lo, n_hi) = (2 + 2 * lo as usize, 4 + 2 * lo as usize);
                let fc = 100.0 * 40f32.powf(e[5]);
                for ch in 0..2 {
                    let mut acc = 0.0;
                    for k in 0..3 {
                        let p = (self.lfo as f32 + k as f32 / 3.0 + ch as f32 * e[4] * 0.5).fract();
                        let f = fc * 2f32.powf((0.3 + e[1]) * 4.0 * (p - 0.5));
                        let a = ap_coef(f, sr);
                        let mut v = x[ch] + self.ap[ch][34 + (k & 1)] * fb * 0.5 * (k == 0) as i32 as f32;
                        let mut at_lo = 0.0;
                        for s in 0..n_hi {
                            let st = &mut self.ap[ch][k * 11 + s];
                            let y = a * v + *st;
                            *st = v - a * y;
                            v = y;
                            if s + 1 == n_lo {
                                at_lo = v;
                            }
                        }
                        let v = at_lo + (v - at_lo) * fr;
                        if k == 0 {
                            self.ap[ch][34] = sat(v);
                        }
                        let w = (PI * p).sin();
                        acc += w * w * v;
                    }
                    out[ch] = (x[ch] + acc / 1.5) * 0.6;
                }
            }
        }
        out
    }
}
