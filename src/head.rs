//! The laser head behind every layer. Normally it just passes the signal on.
//! READ links pull its read position back and forth (the source audio bends
//! where the laser reads), and when DEPTH goes past 70 the disc cracks: the
//! head sticks on a few milliseconds, skips back, or loses the signal.
//! Every jump is a short crossfade between two taps, so cracks never click.

use crate::state::hash;

const HB: usize = 1 << 15;
const XF: f32 = 1.0 / 128.0;

pub struct Head {
    buf: Vec<[f32; 2]>,
    w: usize,
    /// read offsets behind the write position (samples) of tap a and tap b
    a: f32,
    b: f32,
    xf: f32,
    xing: bool,
    /// a jump asked for while another one is still fading
    pend: Option<f32>,
    /// READ: where the source wants the laser, and where it is
    pub rt: f32,
    rm: f32,
    g: f32,
    stick_left: u32,
    stick_len: f32,
    stick_ph: f32,
    skip_left: u32,
    drop_left: u32,
    /// lights up on a crack event and fades
    pub hurt: f32,
    n: i64,
}

impl Head {
    pub fn new() -> Self {
        Head { buf: vec![[0.0; 2]; HB], w: 0, a: 0.0, b: 0.0, xf: 0.0, xing: false, pend: None, rt: 0.0, rm: 0.0, g: 1.0, stick_left: 0, stick_len: 0.0, stick_ph: 0.0, skip_left: 0, drop_left: 0, hurt: 0.0, n: 0 }
    }

    pub fn reset(&mut self) {
        self.buf.iter_mut().for_each(|v| *v = [0.0; 2]);
        self.a = 0.0;
        self.b = 0.0;
        self.xing = false;
        self.pend = None;
        self.rt = 0.0;
        self.rm = 0.0;
        self.g = 1.0;
        self.stick_left = 0;
        self.skip_left = 0;
        self.drop_left = 0;
        self.hurt = 0.0;
    }

    fn jump(&mut self, to: f32) {
        if self.xing {
            self.pend = Some(to);
            return;
        }
        self.b = to.clamp(0.0, (HB - 8) as f32);
        self.xf = 0.0;
        self.xing = true;
    }

    /// once per control block: maybe a crack event. `crack` 0..1, `spb` samples per beat
    pub fn control(&mut self, crack: f32, spb: f32, seed: i64, blocks_per_s: f32) {
        self.hurt *= 0.985;
        self.n += 1;
        if crack <= 0.0 || self.stick_left > 0 || self.skip_left > 0 || self.drop_left > 0 {
            return;
        }
        // about 0.3 events a second where the cracks start, 2 at full DEPTH
        let p = (0.3 + crack * 1.7) / blocks_per_s;
        let r = hash(self.n, seed, 77);
        if r >= p {
            return;
        }
        let k = hash(self.n, seed, 78);
        let pick = |x: f32, n: usize| ((x * n as f32) as usize).min(n - 1);
        self.hurt = 1.0;
        if k < 0.45 {
            // the laser sticks: a tiny piece repeats
            let len = (spb * [0.0625f32, 0.125, 0.25][pick(hash(self.n, seed, 79), 3)]).clamp(400.0, 9000.0);
            let reps = 2 + pick(hash(self.n, seed, 80), 2 + (crack * 5.0) as usize) as u32;
            self.stick_len = len;
            self.stick_ph = 0.0;
            self.stick_left = (len * reps as f32) as u32;
        } else if k < 0.75 {
            // it skips back
            let back = (spb * [0.25f32, 0.5, 1.0][pick(hash(self.n, seed, 81), 3)]).min((HB - 8) as f32);
            self.skip_left = (spb * (0.25 + hash(self.n, seed, 82) * 0.75)) as u32;
            self.jump(back);
        } else {
            // the signal drops out
            self.drop_left = (spb * [0.125f32, 0.25, 0.5][pick(hash(self.n, seed, 83), 3)]) as u32;
        }
    }

    /// CATCH: stick on the last `len` samples for `reps` times (no-op while busy)
    pub fn catch(&mut self, len: f32, reps: u32) {
        if self.stick_left > 0 || self.skip_left > 0 {
            return;
        }
        self.stick_len = len.clamp(200.0, 12000.0);
        self.stick_ph = 0.0;
        self.stick_left = (self.stick_len * reps as f32) as u32;
    }

    #[inline]
    fn read(&self, off: f32) -> [f32; 2] {
        if off < 0.001 {
            return self.buf[self.w];
        }
        let off = off.min((HB - 4) as f32);
        let i = off.floor();
        let fr = off - i;
        let p0 = (self.w + HB - i as usize) & (HB - 1);
        let p1 = (p0 + HB - 1) & (HB - 1);
        let (u, v) = (self.buf[p0], self.buf[p1]);
        [u[0] + (v[0] - u[0]) * fr, u[1] + (v[1] - u[1]) * fr]
    }

    /// true when the head does nothing (the signal goes straight through)
    #[inline]
    pub fn idle(&self) -> bool {
        !self.xing && self.pend.is_none() && self.a == 0.0 && self.rt == 0.0 && self.rm.abs() < 0.01 && self.g >= 1.0 && self.stick_left == 0 && self.skip_left == 0 && self.drop_left == 0
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        self.w = (self.w + 1) & (HB - 1);
        self.buf[self.w] = x;
        if self.idle() {
            self.rm = 0.0;
            return x;
        }
        self.rm += (self.rt - self.rm) * 0.015;
        if self.stick_left > 0 {
            // the read position stands still while the write goes on
            self.a += 1.0;
            if self.xing {
                self.b += 1.0;
            }
            if let Some(p) = self.pend.as_mut() {
                *p += 1.0;
            }
            self.stick_ph += 1.0;
            if self.stick_ph >= self.stick_len {
                self.stick_ph = 0.0;
                let to = (if self.xing { self.b } else { self.a }) - self.stick_len;
                self.jump(to);
            }
            self.stick_left -= 1;
            if self.stick_left == 0 {
                self.jump(0.0);
            }
        }
        if self.skip_left > 0 {
            self.skip_left -= 1;
            if self.skip_left == 0 {
                self.jump(0.0);
            }
        }
        let gt = if self.drop_left > 0 {
            self.drop_left -= 1;
            0.0
        } else {
            1.0
        };
        self.g += (gt - self.g).clamp(-1.0 / 96.0, 1.0 / 96.0);
        let ya = self.read(self.a + self.rm);
        let y = if self.xing {
            let yb = self.read(self.b + self.rm);
            // equal power
            let s = self.xf * std::f32::consts::FRAC_PI_2;
            let (ca, cb) = (s.cos(), s.sin());
            self.xf += XF;
            if self.xf >= 1.0 {
                self.a = self.b;
                self.xing = false;
                if let Some(p) = self.pend.take() {
                    self.jump(p);
                }
            }
            [ya[0] * ca + yb[0] * cb, ya[1] * ca + yb[1] * cb]
        } else {
            ya
        };
        if !self.xing && self.a < 0.5 && self.stick_left == 0 {
            self.a = 0.0;
        }
        [y[0] * self.g, y[1] * self.g]
    }
}

impl Default for Head {
    fn default() -> Self {
        Self::new()
    }
}
