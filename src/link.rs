//! What one link does to the audio of its target. The source is always the
//! other layer's output one sample ago. Most ops listen to the source's
//! envelope (musical), RING and BITS use the waveform itself.
//!
//! 1 RING    the source is the carrier of a ring mod
//! 2 DUCK    the source pushes the target down (sidechain pump)
//! 3 BITS    the target loses bits while the source is loud (breathing crush)
//! 4 BEND    the source's swells bend where the target is read: tape pitch
//! 5 VOCODE  the source's spectrum is printed onto the target (8 bands)
//! 6 CATCH   on every hit of the source the target sticks and stutters

const NB: usize = 8;

#[derive(Clone, Copy, Default)]
struct Bp {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Bp {
    fn new(f: f32, q: f32, sr: f32) -> Self {
        let w = std::f32::consts::TAU * f / sr;
        let al = w.sin() / (2.0 * q);
        let a0 = 1.0 + al;
        Bp { b0: al / a0, b2: -al / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - al) / a0, z1: 0.0, z2: 0.0 }
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = -self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

pub struct LinkSt {
    sr: f32,
    /// source envelope: fast (5 ms up, 120 ms down) and slow (for hit detection)
    pub env: f32,
    slow: f32,
    hold: u32,
    bend: f32,
    src_bp: [Bp; NB],
    dst_bp: [[Bp; NB]; 2],
    benv: [f32; NB],
    gain: [f32; NB],
    /// set when a hit of the source should make the target stick: (length, repeats)
    pub catch: Option<(f32, u32)>,
}

impl LinkSt {
    pub fn new(sr: f32) -> Self {
        let mut s = LinkSt { sr, env: 0.0, slow: 0.0, hold: 0, bend: 0.0, src_bp: [Bp::default(); NB], dst_bp: [[Bp::default(); NB]; 2], benv: [0.0; NB], gain: [0.0; NB], catch: None };
        for b in 0..NB {
            let f = 160.0 * (5600.0f32 / 160.0).powf(b as f32 / (NB - 1) as f32);
            s.src_bp[b] = Bp::new(f, 3.5, sr);
            s.dst_bp[0][b] = Bp::new(f, 3.5, sr);
            s.dst_bp[1][b] = Bp::new(f, 3.5, sr);
        }
        s
    }

    /// one sample. `x` the target, `s` the source, `a` 0..1 how much.
    /// returns the new target and adds to `rt` (read offset in samples for BEND)
    #[inline]
    pub fn run(&mut self, op: u8, x: [f32; 2], s: [f32; 2], a: f32, spb: f32, rt: &mut f32) -> [f32; 2] {
        let sm = 0.5 * (s[0] + s[1]);
        let lv = sm.abs();
        let up = 1.0 - (-1.0 / (0.005 * self.sr)).exp();
        let dn = 1.0 - (-1.0 / (0.12 * self.sr)).exp();
        self.env += (lv - self.env) * if lv > self.env { up } else { dn };
        let mix = |r: [f32; 2]| [x[0] + (r[0] - x[0]) * a, x[1] + (r[1] - x[1]) * a];
        match op {
            1 => {
                let r: [f32; 2] = std::array::from_fn(|c| {
                    let v = s[c] * 5.0;
                    x[c] * v / (1.0 + v.abs()) * 1.4
                });
                mix(r)
            }
            2 => {
                let g = 1.0 - a * (self.env * 5.0).min(1.0) * 0.92;
                [x[0] * g, x[1] * g]
            }
            3 => {
                let bits = 16.0 - 12.0 * a * (self.env * 4.0).min(1.0);
                let q = 2f32.powf(bits - 1.0);
                let r: [f32; 2] = std::array::from_fn(|c| (x[c] * q).round() / q);
                mix(r)
            }
            4 => {
                // a slow tape bend: the louder the source, the further back (and lower) it reads
                let tgt = a * (self.env * 3.0).min(1.0) * 0.012 * self.sr;
                self.bend += (tgt - self.bend) * 0.0008;
                *rt += self.bend;
                x
            }
            5 => {
                let mut mx = 1e-5f32;
                for b in 0..NB {
                    let v = self.src_bp[b].run(sm).abs();
                    self.benv[b] += (v - self.benv[b]) * if v > self.benv[b] { 0.004 } else { 0.0006 };
                    mx = mx.max(self.benv[b]);
                }
                let open = (self.env * 25.0).min(1.0);
                for b in 0..NB {
                    let gt = self.benv[b] / mx * open;
                    self.gain[b] += (gt - self.gain[b]) * 0.003;
                }
                let r: [f32; 2] = std::array::from_fn(|c| {
                    let mut o = 0.0;
                    for b in 0..NB {
                        o += self.dst_bp[c][b].run(x[c]) * self.gain[b];
                    }
                    o * 2.2
                });
                mix(r)
            }
            6 => {
                self.slow += (lv - self.slow) * (1.0 / (0.25 * self.sr));
                if self.hold > 0 {
                    self.hold -= 1;
                } else if self.env > 0.04 && self.env > self.slow * 2.2 {
                    // a hit: stick on a 1/32 or 1/16, repeats grow with the amount
                    let len = spb * if a > 0.6 { 0.125 } else { 0.25 };
                    let reps = 2 + (a * 4.0) as u32;
                    self.catch = Some((len, reps));
                    self.hold = (spb * 0.5) as u32;
                }
                x
            }
            _ => x,
        }
    }
}
