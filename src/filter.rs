//! THE FILTER (0.3): eight filter characters in one self-contained block.
//!
//! Used by the global FILTER (PRE / LOOP / POST) and by the new PIT modes
//! HP, LADDER, VOWEL and MORPH. The old PIT modes LP, BP, COMB and HOLLOW keep
//! their own code in fx.rs so old projects sound exactly the same.
//!
//! The six values are the PIT values: FREQ, RES, DEPTH (the input's loudness
//! moves the filter), DRIFT (it wanders by itself), DRIVE, MIX.

use std::f32::consts::PI;

pub const FILT_MODES: [&str; 8] = ["LP", "BP", "COMB", "HOLLOW", "HP", "LADDER", "VOWEL", "MORPH"];
pub const FILT_POS: [&str; 3] = ["PRE", "LOOP", "POST"];

/// the five vowels as three formants (Hz) and their levels
const VOWELS: [[f32; 3]; 5] = [
    [800.0, 1150.0, 2900.0], // A
    [400.0, 1900.0, 2600.0], // E
    [280.0, 2200.0, 3000.0], // I
    [450.0, 800.0, 2830.0],  // O
    [325.0, 700.0, 2530.0],  // U
];
const FORMANT_G: [f32; 3] = [1.0, 0.55, 0.3];
const CL: usize = 4096;

/// a zero delay state variable filter: (lp, bp, hp)
#[derive(Clone, Copy, Default)]
pub struct Tpt {
    s1: f32,
    s2: f32,
}

impl Tpt {
    #[inline]
    pub fn run(&mut self, x: f32, g: f32, k: f32) -> (f32, f32, f32) {
        let hp = (x - (k + g) * self.s1 - self.s2) / (1.0 + g * (k + g));
        let bp = g * hp + self.s1;
        self.s1 = g * hp + bp;
        let lp = g * bp + self.s2;
        self.s2 = g * bp + lp;
        (lp, bp, hp)
    }
}

/// a hash to 0..1 (for DRIFT)
pub fn hash01(n: i64, a: i64, b: i64) -> f32 {
    let mut h = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (a as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ (b as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    h ^= h >> 32;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

pub struct Filt {
    sr: f32,
    seed: i64,
    svf: [Tpt; 2],
    ladder: [[f32; 4]; 2],
    lfb: [f32; 2],
    form: [[Tpt; 3]; 2],
    comb: Vec<[f32; 2]>,
    cw: usize,
    comb_lp: [f32; 2],
    ap: [[f32; 4]; 2],
    apfb: [f32; 2],
    env: f32,
    drift: f32,
    drift_tg: f32,
    drift_n: i64,
    /// for the window: where the filter is right now (0..1 like FREQ) and its shape
    pub now_f: f32,
    pub now_shape: f32,
    pub lv: f32,
    /// 0.5.1: milder resonance (off for 0.1.3 projects, which keep the old curve)
    pub tame: bool,
}

/// 0.5.1 resonance taming: RES 100% now sits well below self oscillation and
/// the curve rises slower, so the middle of the knob stays musical
#[inline]
pub fn tame_r(r: f32, tame: bool) -> f32 {
    if tame { 0.9 * r.max(0.0).powf(1.4) } else { r }
}

/// level trim for the resonant peak (LP/HP shapes): 1.0 for the old curve
#[inline]
pub fn res_comp(k: f32, tame: bool) -> f32 {
    if tame { (k * 0.5).powf(0.15) } else { 1.0 }
}

impl Filt {
    pub fn new(sr: f32, seed: i64) -> Self {
        Filt {
            sr,
            seed,
            svf: [Tpt::default(); 2],
            ladder: [[0.0; 4]; 2],
            lfb: [0.0; 2],
            form: [[Tpt::default(); 3]; 2],
            comb: vec![[0.0; 2]; CL],
            cw: 0,
            comb_lp: [0.0; 2],
            ap: [[0.0; 4]; 2],
            apfb: [0.0; 2],
            env: 0.0,
            drift: 0.0,
            drift_tg: 0.0,
            drift_n: -1,
            now_f: 0.5,
            now_shape: 0.0,
            lv: 0.0,
            tame: true,
        }
    }

    pub fn reset(&mut self) {
        let (sr, seed) = (self.sr, self.seed);
        let tame = self.tame;
        *self = Filt::new(sr, seed);
        self.tame = tame;
    }

    /// the cutoff in Hz for a FREQ value (same curve as PIT: 40 Hz .. 20 kHz)
    pub fn hz(f: f32) -> f32 {
        40.0 * 500f32.powf(f.clamp(0.0, 1.0))
    }

    /// one sample. `t` is the time in seconds (for DRIFT)
    pub fn process(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8, t: f64) -> [f32; 2] {
        let sr = self.sr;
        let a = x[0].abs().max(x[1].abs());
        self.env += (a - self.env) * if a > self.env { 0.01 } else { 0.0005 };
        let n = (t * 2.5).floor() as i64;
        if n != self.drift_n {
            self.drift_n = n;
            self.drift_tg = hash01(n, 11, self.seed) * 2.0 - 1.0;
        }
        self.drift += (self.drift_tg - self.drift) * (1.0 / (0.35 * sr));
        let env = (self.env * 3.0).min(1.0);
        // MORPH: DEPTH and DRIFT move the shape (LP > BP > HP), not the frequency
        let morph = mode == 7;
        let oct = if morph { 0.0 } else { e[3] * 2.5 * self.drift + e[2] * 5.0 * env };
        let shape = if morph { (e[2] * env * 1.6 + e[3] * 0.5 * (self.drift + 1.0)).clamp(0.0, 1.0) } else { 0.0 };
        let f = (Self::hz(e[0]) * 2f32.powf(oct)).clamp(20.0, sr * 0.45);
        self.now_f = ((f / 40.0).ln() / 500f32.ln()).clamp(0.0, 1.0);
        self.now_shape = shape;
        let g_in = 1.0 + e[4] * 9.0;
        let gn = g_in.powf(-0.6);
        let r = tame_r(e[1], self.tame);
        let k = 2.0 - 1.94 * r;
        let rc = res_comp(k, self.tame);
        let g = (PI * f / sr).tan();
        let mut out = [0.0; 2];
        let mut cw = [0.0f32; 2];
        for ch in 0..2 {
            let xd = (x[ch] * g_in).tanh() * gn;
            let wet = match mode {
                0 => self.svf[ch].run(xd, g, k).0 * rc,
                1 => self.svf[ch].run(xd, g, k).1 * k * 1.4,
                2 => {
                    let d = (sr / f.min(4000.0)).clamp(2.0, (CL - 2) as f32);
                    let y = xd + self.tap(d, ch) * r * 0.95;
                    self.comb_lp[ch] += (y - self.comb_lp[ch]) * 0.6;
                    cw[ch] = self.comb_lp[ch];
                    y * (1.0 - r * 0.45)
                }
                3 => {
                    let t = (PI * (f / sr).clamp(0.0001, 0.49)).tan();
                    let c = (t - 1.0) / (t + 1.0);
                    let mut v = xd + self.apfb[ch] * r * 0.6;
                    for s in 0..4 {
                        let st = &mut self.ap[ch][s];
                        let y = c * v + *st;
                        *st = v - c * y;
                        v = y;
                    }
                    self.apfb[ch] = v;
                    (xd + v) * 0.5
                }
                4 => self.svf[ch].run(xd, g, k).2 * rc,
                5 => {
                    // LADDER: four one pole stages, the end fed back through a tanh.
                    // RES past ~0.9 whistles by itself
                    let gg = g / (1.0 + g);
                    let fb = r * 4.3;
                    let mut u = (xd * (1.0 + fb * 0.4) - fb * self.lfb[ch]).tanh();
                    for s in 0..4 {
                        let st = &mut self.ladder[ch][s];
                        let v = (u - *st) * gg;
                        let y = v + *st;
                        *st = y + v;
                        u = y;
                    }
                    self.lfb[ch] = u;
                    u * 1.15
                }
                6 => {
                    // VOWEL: FREQ walks A E I O U, DEPTH and DRIFT move the mouth
                    let pos = (e[0] + e[2] * env * 0.5 + e[3] * 0.25 * self.drift).clamp(0.0, 1.0) * 4.0;
                    let i0 = (pos.floor() as usize).min(3);
                    let fr = pos - i0 as f32;
                    let kq = 0.5 - 0.42 * r;
                    let mut s = 0.0;
                    for j in 0..3 {
                        let fj = VOWELS[i0][j] + (VOWELS[i0 + 1][j] - VOWELS[i0][j]) * fr;
                        let gj = (PI * fj.min(sr * 0.45) / sr).tan();
                        s += self.form[ch][j].run(xd, gj, kq).1 * FORMANT_G[j];
                    }
                    s * (0.9 + kq) * 0.6
                }
                _ => {
                    let (lp, bp, hp) = self.svf[ch].run(xd, g, k);
                    let bp = bp * k * 1.4;
                    if shape < 0.5 {
                        let m = shape * 2.0;
                        lp * rc * (1.0 - m) + bp * m
                    } else {
                        let m = shape * 2.0 - 1.0;
                        bp * (1.0 - m) + hp * rc * m
                    }
                }
            };
            out[ch] = x[ch] * (1.0 - e[5]) + wet * e[5];
        }
        if mode == 2 {
            self.comb[self.cw] = cw;
            self.cw = (self.cw + 1) % CL;
        }
        for v in out.iter_mut() {
            if !v.is_finite() {
                *v = 0.0;
                self.reset_state();
            }
        }
        let o = out[0].abs().max(out[1].abs());
        self.lv += (o - self.lv) * if o > self.lv { 0.01 } else { 0.0003 };
        out
    }

    fn reset_state(&mut self) {
        self.svf = [Tpt::default(); 2];
        self.ladder = [[0.0; 4]; 2];
        self.lfb = [0.0; 2];
        self.form = [[Tpt::default(); 3]; 2];
    }

    #[inline]
    fn tap(&self, d: f32, ch: usize) -> f32 {
        let p = self.cw as f32 - d;
        let p = if p < 0.0 { p + CL as f32 } else { p };
        let i = p.floor() as usize % CL;
        let fr = p - p.floor();
        let a = self.comb[i][ch];
        let b = self.comb[(i + 1) % CL][ch];
        a + (b - a) * fr
    }

    /// the magnitude curve for the window (dB per point, `n` points from 20 Hz
    /// to 20 kHz), measured with an impulse through a fresh copy (no drive, no
    /// drift, no envelope)
    pub fn curve(e: &[f32; 6], mode: u8, sr: f32, n: usize) -> Vec<f32> {
        let mut f = Filt::new(sr, 1);
        let mut p = *e;
        p[2] = 0.0;
        p[3] = if mode == 7 { p[3] } else { 0.0 };
        p[4] = 0.0;
        p[5] = 1.0;
        let len = 2048;
        let mut ir = Vec::with_capacity(len);
        for i in 0..len {
            let x = if i == 0 { 0.25 } else { 0.0 };
            ir.push(f.process([x, x], &p, mode, 0.0)[0] * 4.0);
        }
        (0..n)
            .map(|j| {
                let hz = 20.0 * 1000f32.powf(j as f32 / (n - 1) as f32);
                let w = 2.0 * PI * hz / sr;
                let (mut re, mut im) = (0.0f32, 0.0f32);
                for (i, v) in ir.iter().enumerate() {
                    let a = w * i as f32;
                    re += v * a.cos();
                    im -= v * a.sin();
                }
                20.0 * (re * re + im * im).sqrt().max(1e-5).log10()
            })
            .collect()
    }
}
