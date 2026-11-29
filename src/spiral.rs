//! THE DISC (0.2): the delay is a spinning disc with a spiral track.
//! What comes in is burned on the inside; every turn it wanders one winding
//! further out (one repeat). Three lasers sit on the track. Every echo that
//! passes a laser is read by it, and changed: a bit darker, worn, scratched,
//! pitched, reversed or smeared. So the first repeat is close to what you
//! played and the fifth has become its own thing.
//!
//! Inside, one turn is cut into four pieces of track, one between each two
//! lasers and the last one back to the start:
//!   in + feedback → [seg 1] → laser 1 → [seg 2] → laser 2 → [seg 3] → laser 3 → [seg 4] → back
//! You hear what the lasers read. The disc type works on the way back (once
//! per turn): that is how the echo ages.

use crate::state::{hash, DiscP, PITCH_SEMIS, SPINB};

pub const SB: usize = 1 << 18;
pub const NL: usize = 3;
/// hits remembered for the window (echo dots)
pub const NH: usize = 12;

#[inline]
fn herm(y0: f32, y1: f32, y2: f32, y3: f32, x: f32) -> f32 {
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * x + c2) * x + c1) * x + y1
}

struct Line {
    buf: Vec<[f32; 2]>,
    w: usize,
}

impl Line {
    fn new() -> Self {
        Line { buf: vec![[0.0; 2]; SB], w: 0 }
    }
    fn clear(&mut self) {
        self.buf.iter_mut().for_each(|v| *v = [0.0; 2]);
    }
    #[inline]
    fn push(&mut self, x: [f32; 2]) {
        self.w = (self.w + 1) & (SB - 1);
        self.buf[self.w] = x;
    }
    /// `d` samples back on channel `c` (0 = the sample just written)
    #[inline]
    fn rd(&self, d: f32, c: usize) -> f32 {
        let d = d.clamp(0.0, (SB - 8) as f32);
        let i = d as usize;
        let x = d - i as f32;
        let at = |k: usize| self.buf[(self.w + SB - k) & (SB - 1)][c];
        let y1 = at(i);
        let y0 = if i == 0 { y1 } else { at(i - 1) };
        herm(y0, y1, at(i + 1), at(i + 2), x)
    }
}

#[derive(Clone)]
struct Ap {
    buf: Vec<f32>,
    i: usize,
    d: usize,
    g: f32,
}

impl Ap {
    fn new(d: usize, g: f32) -> Self {
        Ap { buf: vec![0.0; d.max(1)], i: 0, d: d.max(1), g }
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let z = self.buf[self.i];
        let v = x + z * self.g;
        self.buf[self.i] = v;
        self.i = (self.i + 1) % self.d;
        z - v * self.g
    }
}

#[inline]
fn op(fc: f32, sr: f32) -> f32 {
    1.0 - (-std::f32::consts::TAU * fc.min(sr * 0.45) / sr).exp()
}

/// what one laser keeps between samples
struct Laser {
    /// FILTER laser (0.3)
    svf: [crate::filter::Tpt; 2],
    lp: [f32; 2],
    hp: [f32; 2],
    ph: f32,
    sc_ex: f32,
    sc_prev: f32,
    sc_x: f32,
    ap: [[Ap; 4]; 2],
    /// how loud it reads right now (for the window)
    pub glow: f32,
}

impl Laser {
    fn new(sr: f32, k: usize) -> Self {
        let ms = [11.3f32, 7.1, 4.3, 2.9];
        let mk = |c: usize| std::array::from_fn(|j| Ap::new((ms[j] * (1.0 + 0.07 * c as f32 + 0.03 * k as f32) * sr / 1000.0) as usize, 0.62));
        Laser { svf: Default::default(), lp: [0.0; 2], hp: [0.0; 2], ph: 0.0, sc_ex: 0.0, sc_prev: 0.0, sc_x: 1.0, ap: [mk(0), mk(1)], glow: 0.0 }
    }
}

pub struct Spiral {
    sr: f32,
    seg: [Line; 4],
    /// delay of each piece of track per channel, gliding (samples)
    d: [[f32; 4]; 2],
    tgt: [[f32; 4]; 2],
    wo: [f32; 2],
    /// one turn in beats
    pub tb: f64,
    las: [Laser; NL],
    /// the way back: tone and age
    blp: [f32; 2],
    bhp: [f32; 2],
    comp: f32,
    flut: f32,
    flut_t: f32,
    n: i64,
    /// the beat the last time the turn length was set (for a fresh start)
    fresh: bool,
    // hits, for the window
    env: f32,
    slow: f32,
    hold: u32,
    pub hits: [f64; NH],
    pub hit_lv: [f32; NH],
    pub hit_n: usize,
    pub out_lv: f32,
    /// where the disc is in its turn (0..1)
    pub turn: f32,
    pub glow: [f32; NL],
    wet_g: f32,
}

impl Spiral {
    pub fn new(sr: f32) -> Self {
        Spiral {
            sr,
            seg: std::array::from_fn(|_| Line::new()),
            d: [[0.0; 4]; 2],
            tgt: [[0.0; 4]; 2],
            wo: [0.0; 2],
            tb: 2.0,
            las: std::array::from_fn(|k| Laser::new(sr, k)),
            blp: [0.0; 2],
            bhp: [0.0; 2],
            comp: 0.0,
            flut: 0.0,
            flut_t: 0.0,
            n: 0,
            fresh: true,
            env: 0.0,
            slow: 0.0,
            hold: 0,
            hits: [-1e9; NH],
            hit_lv: [0.0; NH],
            hit_n: 0,
            out_lv: 0.0,
            turn: 0.0,
            glow: [0.0; NL],
            wet_g: 0.0,
        }
    }

    pub fn reset(&mut self) {
        for s in self.seg.iter_mut() {
            s.clear();
        }
        self.fresh = true;
    }

    /// the length of each piece of track for one channel (samples)
    fn targets(p: &DiscP, turn_s: f32, spb: f32, sr: f32, ch: usize) -> [f32; 4] {
        let mut ord: [(u8, usize); NL] = std::array::from_fn(|k| (p.las[k].pos.clamp(1, 16), k));
        ord.sort();
        let mut turn = turn_s;
        let mut pos: [f32; NL] = std::array::from_fn(|k| ord[k].0 as f32 / 16.0 * turn);
        if ch == 1 {
            match p.lr {
                // the right side: everything a 1/16 later
                2 => {
                    for v in pos.iter_mut() {
                        *v += 0.25 * spb;
                    }
                }
                // the right side turns at 3/4 of the speed
                3 => {
                    turn *= 0.75;
                    for v in pos.iter_mut() {
                        *v *= 0.75;
                    }
                }
                _ => {}
            }
        }
        // SWING: what lands on an odd 1/16 comes late (full = triplet feel)
        let sw = p.swing.clamp(0.0, 1.0) * 0.25 * spb / 3.0;
        for v in pos.iter_mut() {
            let six = *v / (0.25 * spb);
            let r = six.round();
            if (six - r).abs() < 0.08 && (r as i64) % 2 != 0 {
                *v += sw;
            }
        }
        let mut d = [0.0f32; 4];
        let mut prev = 0.0;
        for k in 0..NL {
            d[k] = (pos[k] - prev).max(0.0);
            prev = pos[k].max(prev);
        }
        d[3] = (turn - prev).max(0.0);
        // FEEL: every turn a little early or late (it adds up, like a drummer)
        let feel = (p.feel - 0.5) * 2.0 * 0.025 * sr;
        let big = (0..4).max_by(|&a, &b| d[a].total_cmp(&d[b])).unwrap_or(3);
        let tgt = if d[3] > feel.abs() + 64.0 { 3 } else { big };
        d[tgt] = (d[tgt] + feel).max(0.0);
        for v in d.iter_mut() {
            *v = v.min((SB - 16) as f32);
        }
        d
    }

    /// the order of the lasers along the track
    fn order(p: &DiscP) -> [usize; NL] {
        let mut ord: [(u8, usize); NL] = std::array::from_fn(|k| (p.las[k].pos.clamp(1, 16), k));
        ord.sort();
        std::array::from_fn(|k| ord[k].1)
    }

    /// one sample as the stand-alone disc after the layers (with MIX)
    pub fn tick(&mut self, x: [f32; 2], p: &DiscP, beat: f64, spb: f32) -> [f32; 2] {
        let tb = SPINB[(p.spin as usize).min(SPINB.len() - 1)];
        let wg = if p.on { 1.0 } else { 0.0 };
        self.wet_g += (wg - self.wet_g) * 0.002;
        if !p.on && self.wet_g < 1e-4 {
            self.wet_g = 0.0;
            self.out_lv *= 0.999;
            if !self.fresh {
                self.reset();
            }
            return x;
        }
        let back = self.begin(x, p, beat, spb, tb as f32 * spb);
        let out = self.end(x, back, p, beat, spb, 1.0);
        let mix = p.mix.clamp(0.0, 1.0);
        let (dg, wg) = ((2.0 * (1.0 - mix)).min(1.0), (2.0 * mix).min(1.0) * self.wet_g);
        let dg = 1.0 + (dg - 1.0) * self.wet_g;
        [x[0] * dg + out[0] * wg, x[1] * dg + out[1] * wg]
    }

    /// first half of a sample: what comes back at the end of the turn, aged by the disc.
    /// `turn_s` = one turn in samples. Whatever sits above the disc can work on it
    /// before it goes into `end` (it is inside the echo loop)
    pub fn begin(&mut self, x: [f32; 2], p: &DiscP, beat: f64, spb: f32, turn_s: f32) -> [f32; 2] {
        let sr = self.sr;
        let turn_s = turn_s.clamp(64.0, (SB - 64) as f32);
        self.tb = (turn_s / spb.max(1.0)) as f64;
        self.turn = (beat / self.tb).rem_euclid(1.0) as f32;
        // the window's echo dots: hits on the input
        let lv = x[0].abs().max(x[1].abs());
        self.env += (lv - self.env) * if lv > self.env { 0.02 } else { 0.0004 };
        self.slow += (lv - self.slow) * 0.00005;
        if self.hold > 0 {
            self.hold -= 1;
        } else if self.env > 0.05 && self.env > self.slow * 2.5 {
            let i = self.hit_n % NH;
            self.hits[i] = beat;
            self.hit_lv[i] = self.env.min(1.0);
            self.hit_n += 1;
            self.hold = (spb * 0.24) as u32;
        }
        // where every piece of track wants to be; glide there (a slow glide = tape pitch)
        if self.n % 32 == 0 || self.fresh {
            let tl = Self::targets(p, turn_s, spb, sr, 0);
            let tr = Self::targets(p, turn_s, spb, sr, 1);
            if self.fresh {
                self.d = [tl, tr];
                self.fresh = false;
            }
            self.tgt = [tl, tr];
        }
        self.n += 1;
        let gk = 1.0 - (-1.0 / (0.09 * sr)).exp();
        for c in 0..2 {
            for s in 0..4 {
                self.d[c][s] += (self.tgt[c][s] - self.d[c][s]) * gk;
            }
        }
        // WOW: the spindle is not perfect (slow wow, fast flutter); SCRATCHED wobbles more
        let t = self.n as f32 / sr;
        let kind = p.kind;
        let wow = p.wow.clamp(0.0, 1.0) + if kind == 3 { 0.35 } else { 0.0 };
        if self.n % 64 == 0 {
            self.flut_t = (hash(self.n / 2400, 5, 9) * 2.0 - 1.0) * if kind == 3 { 1.0 } else { 0.3 };
        }
        self.flut += (self.flut_t - self.flut) * 0.0004;
        let wv = |ph: f32| {
            let s = (std::f32::consts::TAU * 0.55 * t + ph).sin() * 0.5 + 0.5;
            let f = (std::f32::consts::TAU * 5.7 * t + ph * 1.7).sin() * 0.5 + 0.5;
            wow * (s * 0.0035 + f * 0.00022 + (self.flut * 0.5 + 0.5) * 0.002) * sr
        };
        let wph = if kind == 1 { 1.4 } else { 0.25 };
        self.wo = [wv(0.0), wv(wph)];
        let mut back = [0.0f32; 2];
        for c in 0..2 {
            back[c] = self.seg[3].rd(self.d[c][3].max(1.0), c);
        }
        if p.lr == 1 {
            back = [back[1], back[0]];
        }
        self.age(back, p, beat, spb)
    }

    /// second half: burn input + feedback, run along the track, return what the lasers read.
    /// `width` spreads the lasers left and right (0 = all in the middle)
    pub fn end(&mut self, x: [f32; 2], back: [f32; 2], p: &DiscP, beat: f64, spb: f32, width: f32) -> [f32; 2] {
        let fb = DiscP::fb(p.turns);
        let mut w = [0.0f32; 2];
        for c in 0..2 {
            let inp = if p.lr == 1 { if c == 0 { (x[0] + x[1]) * 0.5 } else { 0.0 } } else { x[c] };
            let v = inp + back[c] * fb;
            // nothing runs away: soft above 0.8; when the feedback is past 1 the
            // knee comes down so the howl stays warm instead of loud
            let over = (fb - 1.0).max(0.0);
            let th = 0.8 - over * 1.6;
            let room = 0.7 - over * 1.2;
            w[c] = if v.abs() < th { v } else { v.signum() * (th + ((v.abs() - th) / room).tanh() * room) };
        }
        let ord = Self::order(p);
        let mut y = w;
        let mut out = [0.0f32; 2];
        let width = width * if p.kind == 1 { 1.5 } else { 1.0 };
        let pans = [-0.45f32, 0.45, 0.0];
        let wo = self.wo;
        for s in 0..NL {
            self.seg[s].push(y);
            let k = ord[s];
            let lp = p.las[k];
            let base = [self.d[0][s] + if s == 0 { wo[0] } else { 0.0 }, self.d[1][s] + if s == 0 { wo[1] } else { 0.0 }];
            y = self.read(s, k, base, &lp, p, beat, spb);
            let g = lp.lvl.clamp(0.0, 1.0);
            let pan = (pans[k] * width).clamp(-1.0, 1.0);
            let (gl, gr) = (1.0 - pan.max(0.0), 1.0 + pan.min(0.0));
            out[0] += y[0] * g * gl;
            out[1] += y[1] * g * gr;
            let a = y[0].abs().max(y[1].abs()) * g;
            let la = &mut self.las[k];
            la.glow += (a - la.glow) * if a > la.glow { 0.01 } else { 0.0002 };
            self.glow[k] = la.glow;
        }
        self.seg[3].push(y);
        let out = [out[0] * 0.8, out[1] * 0.8];
        let o = out[0].abs().max(out[1].abs());
        self.out_lv += (o - self.out_lv) * if o > self.out_lv { 0.01 } else { 0.0003 };
        out
    }

    /// one laser reads its piece of track and changes what it reads
    #[allow(clippy::too_many_arguments)]
    fn read(&mut self, s: usize, k: usize, base: [f32; 2], lp: &crate::state::LaserP, _p: &DiscP, beat: f64, spb: f32) -> [f32; 2] {
        let sr = self.sr;
        let amt = lp.amt.clamp(0.0, 1.0);
        let seg = &self.seg[s];
        let la = &mut self.las[k];
        let mut y = [0.0f32; 2];
        match lp.kind {
            // PITCH and REVERSE: two read heads that slide and cross-fade
            3 | 4 => {
                let (ratio, win) = if lp.kind == 3 {
                    let semi = PITCH_SEMIS[((amt * (PITCH_SEMIS.len() - 1) as f32).round() as usize).min(PITCH_SEMIS.len() - 1)];
                    (2f32.powf(semi / 12.0), 0.06 * sr)
                } else {
                    (-1.0, (0.25 + 0.5 * amt) * spb)
                };
                let span = (1.0 - ratio) * win;
                la.ph = (la.ph + 1.0 / win).rem_euclid(1.0);
                for c in 0..2 {
                    let b0 = (base[c] - span.abs() * 0.5).max(0.0);
                    let tap = |ph: f32| if span >= 0.0 { ph * span } else { (1.0 - ph) * -span };
                    let p2 = (la.ph + 0.5).rem_euclid(1.0);
                    let g1 = (std::f32::consts::PI * la.ph).sin().powi(2);
                    let g2 = 1.0 - g1;
                    y[c] = seg.rd(b0 + tap(la.ph), c) * g1 + seg.rd(b0 + tap(p2), c) * g2;
                }
            }
            // SCRATCH: at one fixed spot of the turn the laser sticks and repeats a 1/32
            2 => {
                let tb = self.tb;
                let turn_s = tb as f32 * spb;
                let spot = (0.5 + 0.23 * k as f32 + 0.11 * s as f32).rem_euclid(1.0);
                let len = 0.125 * spb;
                let reps = 1.0 + (amt * 3.0).round();
                let ph = ((beat / tb) as f32 - spot).rem_euclid(1.0) * turn_s;
                let ex = if ph < (reps + 1.0) * len { (ph / len).floor() * len } else { 0.0 };
                if (ex - la.sc_ex).abs() > 0.5 {
                    la.sc_prev = la.sc_ex;
                    la.sc_ex = ex;
                    la.sc_x = 0.0;
                }
                la.sc_x = (la.sc_x + 1.0 / (0.003 * sr)).min(1.0);
                for c in 0..2 {
                    let a = seg.rd(base[c] + la.sc_ex, c);
                    y[c] = if la.sc_x < 1.0 { seg.rd(base[c] + la.sc_prev, c) * (1.0 - la.sc_x) + a * la.sc_x } else { a };
                }
            }
            _ => {
                for c in 0..2 {
                    y[c] = seg.rd(base[c], c);
                }
            }
        }
        // the colour of the read
        let (lpf, hpf, drive) = match lp.kind {
            0 => (14000.0 - 7000.0 * amt, 20.0, 0.0),
            1 => (5200.0 - 3200.0 * amt, 110.0 + 220.0 * amt, 0.5 + 2.5 * amt),
            2 => (9000.0, 40.0, 0.3),
            3 => (7500.0, 60.0, 0.0),
            4 => (10000.0, 40.0, 0.0),
            6 => (16000.0, 20.0, 0.0),
            _ => (6500.0 - 2500.0 * amt, 60.0, 0.0),
        };
        // FILTER: a singing filter the echo passes every turn, so each repeat
        // goes one step further: left darker (LP), middle a band, right thinner (HP)
        let fl = if lp.kind == 6 {
            let f = 220.0 * 2f32.powf(amt * 4.5);
            Some(((std::f32::consts::PI * f / sr).tan(), 0.55))
        } else {
            None
        };
        let (kl, kh) = (op(lpf, sr), op(hpf, sr));
        for c in 0..2 {
            let mut v = y[c];
            if let Some((g, k)) = fl {
                let (l, b, h) = la.svf[c].run(v, g, k);
                v = if amt < 0.5 { l * (1.0 - amt * 2.0) + b * k * amt * 2.0 } else { b * k * (2.0 - amt * 2.0) + h * (amt * 2.0 - 1.0) } * (0.95 + (amt - 0.5).max(0.0) * 0.7);
            }
            if lp.kind == 5 {
                let dry = v;
                for a in la.ap[c].iter_mut() {
                    v = a.run(v);
                }
                v = dry * (0.35 - 0.3 * amt) + v * (0.65 + 0.3 * amt);
            }
            la.lp[c] += (v - la.lp[c]) * kl;
            la.hp[c] += (la.lp[c] - la.hp[c]) * kh;
            v = la.lp[c] - la.hp[c];
            if drive > 0.0 {
                let k = 1.0 + drive;
                v = (v * k).tanh() / k.powf(0.7);
            }
            y[c] = v;
        }
        y
    }

    /// the way back: the disc type and AGE decide how a turn ages the echo
    fn age(&mut self, x: [f32; 2], p: &DiscP, beat: f64, spb: f32) -> [f32; 2] {
        let sr = self.sr;
        let age = p.age.clamp(0.0, 1.0);
        let tone = p.tone.clamp(0.0, 1.0);
        let mut fc = 1400.0 * 10f32.powf(tone * 1.05) * (1.0 - 0.55 * age);
        let mut hc = 35.0 + 260.0 * age;
        match p.kind {
            0 => fc *= 0.85,
            2 => {
                fc = fc.min(7000.0);
                hc = hc.max(180.0);
            }
            4 => fc *= 0.7,
            _ => {}
        }
        let (kl, kh) = (op(fc, sr), op(hc, sr));
        let mut y = x;
        // MINIDISC squeezes the loop (it pumps against what comes in)
        if p.kind == 2 {
            let a = x[0].abs().max(x[1].abs());
            self.comp += (a - self.comp) * if a > self.comp { 0.004 } else { 0.00015 };
            let g = 1.0 / (1.0 + 5.0 * (self.comp - 0.08).max(0.0));
            y = [y[0] * g * 1.15, y[1] * g * 1.15];
        }
        for c in 0..2 {
            let mut v = y[c];
            self.blp[c] += (v - self.blp[c]) * kl;
            self.bhp[c] += (self.blp[c] - self.bhp[c]) * kh;
            v = self.blp[c] - self.bhp[c];
            v = match p.kind {
                // CD-R: warm, a soft knee every turn
                0 => (v * (1.3 + age)).tanh() / (1.3 + age) * 1.06,
                // DVD: clean, a little wider every turn
                1 => v,
                2 => (v * 1.2).tanh() / 1.2,
                3 => (v * 1.5).tanh() / 1.5,
                // BURNT: clipped and crushed, the loud one
                _ => {
                    let h = (v * (2.5 + 3.0 * age)).clamp(-0.7, 0.7);
                    let q = 2f32.powf(7.0 - 3.0 * age);
                    (h * q).round() / q * 0.78
                }
            };
            y[c] = v;
        }
        if p.kind == 1 {
            // a touch of side every turn
            let m = (y[0] + y[1]) * 0.5;
            let sd = (y[0] - y[1]) * 0.5 * 1.08;
            y = [m + sd, m - sd];
        }
        // SCRATCHED and BURNT lose a piece now and then (on the grid)
        if p.kind >= 3 {
            let step = (beat * 8.0).floor() as i64;
            let ph = (beat * 8.0).rem_euclid(1.0) as f32;
            let chance = if p.kind == 3 { 0.08 } else { 0.18 } * (0.5 + age);
            if hash(step, 41, p.kind as i64) < chance {
                // a short dip with soft edges
                let e = (ph * 12.0).min((1.0 - ph) * 12.0).min(1.0);
                let depth = if p.kind == 3 { 0.75 } else { 1.0 };
                let g = 1.0 - depth * e;
                y = [y[0] * g, y[1] * g];
            }
            let _ = spb;
        }
        y
    }
}
