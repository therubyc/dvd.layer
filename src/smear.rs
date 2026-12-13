//! SMEAR: a spectral delay. The sound is cut into 1024-point frames (hop
//! 256); every band gets its own delay in whole frames, its own feedback,
//! can freeze, be grouped into coarse bins and slide up or down.

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub const N: usize = 1024;
pub const HOP: usize = 256;
pub const NB: usize = N / 2 + 1;
/// frames of history (max band delay)
pub const H: usize = 64;
const MAXD: f32 = 46.0;

type C = Complex<f32>;

pub struct Smear {
    fwd: Arc<dyn Fft<f32>>,
    inv: Arc<dyn Fft<f32>>,
    win: Vec<f32>,
    inb: [Vec<f32>; 2],
    ola: [Vec<f32>; 2],
    pos: usize,
    xh: [Vec<C>; 2],
    yh: [Vec<C>; 2],
    fr: usize,
    buf: Vec<C>,
    out: Vec<C>,
    scratch: Vec<C>,
    rnd: Vec<f32>,
    rnd2: Vec<f32>,
    fmag: [Vec<f32>; 2],
    fph: [Vec<f32>; 2],
    frozen: Vec<bool>,
    noise: u32,
    /// band energies for the display (0..1, 16 bands)
    pub bands: [f32; 16],
    /// ADVANCED (0.5): how much the drawn delays replace TILT/SPREAD, the drawn
    /// delays (0..15, in frames) and frozen bands (16..31)
    pub drawn: f32,
    pub xp: [i8; 32],
    band_of: Vec<u8>,
}

impl Smear {
    pub fn new() -> Self {
        let mut pl = FftPlanner::new();
        let fwd = pl.plan_fft_forward(N);
        let inv = pl.plan_fft_inverse(N);
        let sl = fwd.get_inplace_scratch_len().max(inv.get_inplace_scratch_len());
        let win = (0..N).map(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()).collect();
        Smear {
            fwd,
            inv,
            win,
            inb: [vec![0.0; N], vec![0.0; N]],
            ola: [vec![0.0; N], vec![0.0; N]],
            pos: 0,
            xh: [vec![C::default(); H * NB], vec![C::default(); H * NB]],
            yh: [vec![C::default(); H * NB], vec![C::default(); H * NB]],
            fr: 0,
            buf: vec![C::default(); N],
            out: vec![C::default(); NB],
            scratch: vec![C::default(); sl],
            rnd: vec![0.0; NB],
            rnd2: vec![0.0; NB],
            fmag: [vec![0.0; NB], vec![0.0; NB]],
            fph: [vec![0.0; NB], vec![0.0; NB]],
            frozen: vec![false; NB],
            noise: 1,
            bands: [0.0; 16],
            drawn: 0.0,
            xp: [0; 32],
            band_of: (0..NB).map(|k| crate::state::smear_band(k, NB) as u8).collect(),
        }
    }

    pub fn reset(&mut self, seed: u32) {
        for ch in 0..2 {
            self.inb[ch].iter_mut().for_each(|v| *v = 0.0);
            self.ola[ch].iter_mut().for_each(|v| *v = 0.0);
            self.xh[ch].iter_mut().for_each(|v| *v = C::default());
            self.yh[ch].iter_mut().for_each(|v| *v = C::default());
            self.fmag[ch].iter_mut().for_each(|v| *v = 0.0);
        }
        self.frozen.iter_mut().for_each(|v| *v = false);
        let mut s = seed.wrapping_mul(2654435761) | 1;
        let mut r = move || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s as f32 / 4294967296.0
        };
        for k in 0..NB {
            self.rnd[k] = r();
            self.rnd2[k] = r();
        }
        self.pos = 0;
        self.fr = 0;
    }

    fn nz(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        self.noise as f32 / 4294967296.0
    }

    /// one sample in, one wet sample out (latency N)
    pub fn process(&mut self, x: [f32; 2], e: &[f32; 6], mode: u8) -> [f32; 2] {
        let mut y = [0.0; 2];
        for ch in 0..2 {
            self.inb[ch][N - HOP + self.pos] = x[ch];
            y[ch] = self.ola[ch][self.pos];
        }
        self.pos += 1;
        if self.pos == HOP {
            self.pos = 0;
            self.frame(e, mode);
        }
        y
    }

    fn frame(&mut self, e: &[f32; 6], mode: u8) {
        let t = self.fr % H;
        let slope = (e[0] - 0.5) * 2.0;
        let gs = 1 + (e[4] * e[4] * 47.0) as usize;
        let fb = e[3] * 0.92;
        let sh = ((e[5] - 0.5) * 48.0).round() as i32;
        let frz = e[2];
        // which bands are frozen (they keep their magnitude and roll on)
        for k in 0..NB {
            let g = (k / gs) * gs;
            let f = (frz > 0.03 && self.rnd2[g.min(NB - 1)] < frz) || self.xp[16 + self.band_of[k] as usize] != 0;
            if f && !self.frozen[k] {
                for ch in 0..2 {
                    let v = self.yh[ch][((t + H - 1) % H) * NB + k];
                    self.fmag[ch][k] = v.norm().max(self.fmag[ch][k] * 0.5);
                    self.fph[ch][k] = v.arg();
                }
            }
            self.frozen[k] = f;
        }
        let mut bandacc = [0.0f32; 16];
        for ch in 0..2 {
            // analysis
            for i in 0..N {
                self.buf[i] = C::new(self.inb[ch][i] * self.win[i], 0.0);
            }
            self.fwd.process_with_scratch(&mut self.buf, &mut self.scratch);
            for k in 0..NB {
                self.xh[ch][t * NB + k] = self.buf[k];
            }
            for k in 0..NB {
                let g = ((k / gs) * gs + gs / 2).min(NB - 1);
                let frac = g as f32 / NB as f32;
                let tilt = if slope > 0.0 { slope * frac } else { -slope * (1.0 - frac) };
                let mut df = MAXD * tilt + self.rnd[g] * e[1] * 40.0;
                if self.drawn > 0.0 {
                    let own = self.xp[self.band_of[g] as usize].clamp(0, 46) as f32;
                    df += (own - df) * self.drawn;
                }
                let d = (1.0 + df.round()).clamp(1.0, (H - 1) as f32) as usize;
                let tp = (t + H - d) % H;
                let src = if mode == 2 { (k as i32 - sh).clamp(0, NB as i32 - 1) as usize } else { k };
                let mut v = self.xh[ch][tp * NB + k] + self.yh[ch][tp * NB + src] * fb;
                if self.frozen[k] {
                    // a frozen band holds the loudest it has heard and rolls on
                    let nz = self.nz();
                    self.fph[ch][k] += PI * k as f32 * HOP as f32 * 2.0 / N as f32 + (nz - 0.5) * 0.4;
                    // a band frozen on the page holds like FREEZE at 97
                    let fz = if self.xp[16 + self.band_of[k] as usize] != 0 { frz.max(0.97) } else { frz };
                    self.fmag[ch][k] = (self.fmag[ch][k] * (1.0 - (1.0 - fz) * 0.02)).max(self.xh[ch][t * NB + k].norm() * 0.5);
                    v = C::from_polar(self.fmag[ch][k], self.fph[ch][k]) + v * 0.3;
                }
                if v.norm_sqr() > 1e6 {
                    v = v * (1000.0 / v.norm());
                }
                self.yh[ch][t * NB + k] = v;
            }
            // what leaves: grouped (BINS), smeared (BLUR) or shifted
            for k in 0..NB {
                let src = if mode != 2 { (k as i32 - sh).clamp(0, NB as i32 - 1) as usize } else { k };
                let v = self.yh[ch][t * NB + src];
                self.out[k] = match mode {
                    0 if gs > 1 => {
                        let g0 = (k / gs) * gs;
                        let g1 = (g0 + gs).min(NB);
                        let m: f32 = (g0..g1).map(|j| self.yh[ch][t * NB + j].norm()).sum::<f32>() / (g1 - g0) as f32;
                        C::from_polar(m, v.arg())
                    }
                    1 => {
                        let a = (k.max(1) - 1).min(NB - 1);
                        let b = (k + 1).min(NB - 1);
                        let m = (self.yh[ch][t * NB + a].norm() + v.norm() + self.yh[ch][t * NB + b].norm()) / 3.0;
                        C::from_polar(m, v.arg() + (self.nz() - 0.5) * PI)
                    }
                    _ => v,
                };
                if k < 400 {
                    bandacc[(k * 16 / 400).min(15)] += self.out[k].norm();
                }
            }
            // synthesis
            for k in 0..NB {
                self.buf[k] = self.out[k];
            }
            self.buf[0].im = 0.0;
            self.buf[NB - 1].im = 0.0;
            for k in 1..N / 2 {
                self.buf[N - k] = self.out[k].conj();
            }
            self.inv.process_with_scratch(&mut self.buf, &mut self.scratch);
            let norm = 1.0 / (N as f32 * 1.5);
            // shift the overlap-add buffer by one hop and add the new frame
            self.ola[ch].copy_within(HOP.., 0);
            for v in self.ola[ch][N - HOP..].iter_mut() {
                *v = 0.0;
            }
            for i in 0..N {
                self.ola[ch][i] += self.buf[i].re * self.win[i] * norm;
            }
            self.inb[ch].copy_within(HOP.., 0);
        }
        for (b, a) in self.bands.iter_mut().zip(bandacc.iter()) {
            let v = (a * 0.004).min(1.0);
            *b += (v - *b) * 0.3;
        }
        self.fr = self.fr.wrapping_add(1);
    }
}

impl Default for Smear {
    fn default() -> Self {
        Self::new()
    }
}
