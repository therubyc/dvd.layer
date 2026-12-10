//! LOOP GUARD (0.4.1): whatever sits inside a feedback loop may colour the echo,
//! but not make it louder. It compares what goes into the layers inside the
//! loop with what comes out of them; when they add gain (a resonant PIT, DRIVE,
//! a VOWEL peak, the whole stack in RING) only the part that is fed back again
//! is turned down by that much. Echoes that already got quieter on their way
//! are not touched, so ordinary settings sound as before.

pub struct Guard {
    ein: f32,
    eout: f32,
    g: f32,
    att: f32,
    rel: f32,
    down: f32,
    up: f32,
}

impl Guard {
    pub fn new(sr: f32) -> Self {
        let k = |s: f32| 1.0 - (-1.0 / (s * sr)).exp();
        Guard { ein: 0.0, eout: 0.0, g: 1.0, att: k(0.02), rel: k(0.3), down: k(0.02), up: k(0.5) }
    }

    pub fn reset(&mut self) {
        self.ein = 0.0;
        self.eout = 0.0;
        self.g = 1.0;
    }

    #[inline]
    fn env(e: &mut f32, x: [f32; 2], att: f32, rel: f32) {
        let a = x[0].abs().max(x[1].abs());
        *e += (a - *e) * if a > *e { att } else { rel };
    }

    /// `inp` went into the layers inside the loop, `out` came back; `lim` is how
    /// much louder it may come back (1 = not at all). returns `out` to feed back
    #[inline]
    pub fn run(&mut self, inp: [f32; 2], out: [f32; 2], lim: f32) -> [f32; 2] {
        Self::env(&mut self.ein, inp, self.att, self.rel);
        Self::env(&mut self.eout, out, self.att, self.rel);
        // below this nothing can run away audibly: leave it alone
        let tg = if self.eout < 0.003 { 1.0 } else { (lim * self.ein.max(1e-5) / self.eout).min(1.0) };
        self.g += (tg - self.g) * if tg < self.g { self.down } else { self.up };
        [out[0] * self.g, out[1] * self.g]
    }

    /// how hard it is holding back right now (0 = not at all)
    pub fn hold(&self) -> f32 {
        1.0 - self.g
    }
}
