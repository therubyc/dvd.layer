//! Everything the editor draws inside its three canvases: the discs (side,
//! close and top view), the overview stack, the parameter displays, the mod
//! source displays and the model of what each layer does to a waveform.
//! Ported 1:1 from the v5 design mockup.

use crate::px::{bay, Al, Px, F, GREY, HUB, INK, LCOL, LGREY, RED, WELL};
use crate::state::{hash, Kind, LType, Layer, Rng, DIVS};
use std::f32::consts::{PI, TAU};

pub const FACE: u8 = crate::px::FACE;

/// a canvas inside the pixel grid with its own coordinates
pub struct Sub<'a> {
    pub p: &'a mut Px,
    pub ox: i32,
    pub oy: i32,
    pub w: i32,
    pub h: i32,
}

impl<'a> Sub<'a> {
    pub fn new(p: &'a mut Px, ox: i32, oy: i32, w: i32, h: i32) -> Self {
        Sub { p, ox, oy, w, h }
    }
    #[inline]
    pub fn seti(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.p.set(self.ox + x, self.oy + y, c);
        }
    }
    #[inline]
    pub fn set(&mut self, x: f32, y: f32, c: u8) {
        self.seti(x.round() as i32, y.round() as i32, c);
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u8 {
        self.p.get(self.ox + x, self.oy + y)
    }
    #[inline]
    pub fn diff(&mut self, x: i32, y: i32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let c = self.get(x, y);
            self.seti(x, y, if c == RED { INK } else { RED });
        }
    }
    #[inline]
    pub fn shade(&mut self, x: i32, y: i32, lv: f32, c: u8) {
        if lv > bay(x, y) {
            self.seti(x, y, c);
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u8, dash: i32, off: i32) {
        let (mut x0, mut y0, x1, y1) = (x0.round() as i32, y0.round() as i32, x1.round() as i32, y1.round() as i32);
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut e = dx + dy;
        let mut i = 0;
        loop {
            if dash <= 0 || ((i + off).rem_euclid(dash) as f32) < dash as f32 / 2.0 {
                self.seti(x0, y0, c);
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * e;
            if e2 >= dy {
                e += dy;
                x0 += sx;
            }
            if e2 <= dx {
                e += dx;
                y0 += sy;
            }
            i += 1;
        }
    }
    pub fn l(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u8) {
        self.line(x0, y0, x1, y1, c, 0, 0);
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.seti(xx, yy, c);
            }
        }
    }
    pub fn boxo(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        let (x, y) = (x as f32, y as f32);
        let (w, h) = (w as f32, h as f32);
        self.l(x, y, x + w - 1.0, y, c);
        self.l(x, y + h - 1.0, x + w - 1.0, y + h - 1.0, c);
        self.l(x, y, x, y + h - 1.0, c);
        self.l(x + w - 1.0, y, x + w - 1.0, y + h - 1.0, c);
    }
    /// text at canvas coordinates given in mockup css px (2x), vertically centred
    pub fn tc(&mut self, x: f32, ymid: f32, s: impl Into<String>, f: F, c: u8, al: Al) {
        let gy = self.oy as f32 + ymid / 2.0 - f.size() * 0.32;
        self.p.t(self.ox as f32 + x / 2.0, gy, s, f, c, al);
    }
    /// text with its top at mockup css y
    pub fn tt(&mut self, x: f32, ytop: f32, s: impl Into<String>, f: F, c: u8, al: Al) {
        self.p.t(self.ox as f32 + x / 2.0, self.oy as f32 + ytop / 2.0, s, f, c, al);
    }
    /// a filled rect given in css px
    pub fn rc(&mut self, x: f32, y: f32, w: f32, h: f32, c: u8) {
        let (x0, y0, x1, y1) = ((x / 2.0).round() as i32, (y / 2.0).round() as i32, ((x + w) / 2.0).round() as i32, ((y + h) / 2.0).round() as i32);
        self.rect(x0, y0, x1 - x0, y1 - y0, c);
    }
}

pub fn lcol(t: LType) -> u8 {
    if t == LType::Grab {
        crate::px::GCOL
    } else {
        LCOL + t as u8
    }
}

fn cl(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// the mode name of a layer for an A/B set
pub fn mode_name(l: &Layer, ab: usize) -> &'static str {
    let ms = l.modes();
    ms[(l.mode[ab] as usize).min(ms.len() - 1)]
}

// ------------------------------------------------------------------ discs

/// what one spot of a layer's coating looks like: 0..1 = ink density, 2 = red
pub fn pat(l: &Layer, md: &str, rr: f32, a: f32, t: f32, p: &[f32; 6]) -> f32 {
    let aa = a.rem_euclid(TAU);
    let seed = l.seed as i64;
    match l.ty {
        LType::Disc => {
            let ring = (rr * 14.0).floor() as i64;
            let seg = (aa * (6.0 + ring as f32 * 3.0)).floor() as i64;
            let mut v = if ring % 2 != 0 { hash(ring, seg, seed) * 0.5 } else { 0.06 };
            let step = 0.45 + p[0] * 1.6;
            for k in 0..7 {
                let c = k as f32 * step;
                if c > TAU {
                    break;
                }
                if (aa - c).abs() < 0.06 + 0.02 * k as f32 {
                    if k == 0 {
                        return 2.0;
                    }
                    v = v.max(p[1].powi(k) * 1.05);
                }
            }
            if md == "DIRTY" || md == "DIGI" {
                v += (hash(seg, ring, (t * 12.0).floor() as i64) - 0.5) * (0.3 + p[3]);
            }
            if md == "SEEK" {
                v *= 0.6 + 0.4 * (rr * 40.0 - t * 6.0).sin();
            }
            v
        }
        LType::Pit => {
            let tracks = 8.0 + (p[1] * 14.0).floor();
            let ring = (rr * tracks).floor();
            let th = if md == "BP" { 0.6 } else { 0.2 };
            let dash = if (aa * (10.0 + p[0] * 50.0) + ring * 1.7 + hash(ring as i64, 1, seed) * 6.0).sin() > th { 0.75 } else { 0.04 };
            let moire = 0.5 + 0.5 * (rr * (30.0 + p[2] * 80.0) + (aa * 3.0 + t * (0.5 + p[3] * 4.0)).sin() * 2.0).cos();
            if moire > 0.985 && p[1] > 0.35 {
                return 2.0;
            }
            match md {
                "COMB" => dash * moire * 1.4,
                "HOLLOW" => {
                    if moire > 0.62 {
                        0.9
                    } else {
                        0.04
                    }
                }
                "LP" => dash * if rr < p[0] { 1.0 } else { 0.25 },
                _ => dash * (0.6 + 0.4 * moire),
            }
        }
        LType::Smear => {
            let bands = (rr * 16.0).floor();
            let lag = (rr - 0.5) * (p[0] - 0.5) * 14.0;
            let v = 0.5 + 0.5 * ((aa + lag) * (2.0 + (bands as i32 % 3) as f32) + t * (1.0 - p[2]) * p[1] * 3.0).sin();
            if bands == (p[0] * 15.0).floor() && v > 0.8 {
                return 2.0;
            }
            let odd = bands as i32 % 2 != 0;
            match md {
                "BLUR" => v * 0.8,
                "SHIFT" => (0.5 + 0.5 * (aa * 4.0 + bands * (p[0] * 2.0) + t).sin()) * if odd { 1.0 } else { 0.4 },
                _ => (if v > 0.55 { 0.85 } else { 0.05 }) * if odd { 1.0 } else { 0.55 },
            }
        }
        LType::Loop => {
            let arms = 1.0 + (p[0] * 6.0).floor();
            let dir = if md == "DOWN" || md == "OTP" { -1.0 } else { 1.0 };
            let sv = (arms * aa + dir * rr * (8.0 + p[1] * 30.0)).sin();
            if sv > 0.985 && (aa / TAU * arms).floor() == 0.0 {
                return 2.0;
            }
            let mut v = 0.5 + 0.5 * sv;
            if md == "STEP" {
                v = (v * 4.0).floor() / 4.0;
            }
            v += (hash((rr * 20.0).floor() as i64, (t * 10.0).floor() as i64, 3) - 0.5) * p[2];
            v * v
        }
        LType::Scramble => {
            let n = 4.0 + (p[0] * 20.0).floor();
            let s = (aa / TAU * n).floor();
            let tick = (t * (2.0 + p[2] * 10.0)).floor() as i64;
            let sw = if hash(s as i64, tick, seed) < p[1] + 0.15 { (hash(s as i64, tick, 7) * n).floor() } else { s };
            let ring = (rr * (4.0 + (p[3] * 8.0).floor())).floor() as i64;
            let mut v = if (ring + sw as i64) % 2 != 0 { 0.75 } else { 0.1 };
            if sw != s {
                if ring % 3 == 0 {
                    return 2.0;
                }
                v = match md {
                    "XOR" => 1.0 - v,
                    "HOLD" => 0.42,
                    _ => v * 0.4,
                };
            }
            v
        }
        LType::Burn => {
            let lv = 2.0 + ((1.0 - p[1]) * 10.0).floor();
            let q = (rr * lv).floor() / lv;
            let nz = hash((aa * 40.0).floor() as i64, (rr * 60.0).floor() as i64, (t * 15.0).floor() as i64);
            if nz < p[0] * 0.05 {
                return 2.0;
            }
            match md {
                "1-BIT" => {
                    if nz < p[0] {
                        1.0
                    } else {
                        0.0
                    }
                }
                "FOLD" => 0.5 + 0.5 * (q * (4.0 + p[0] * 20.0) + aa).sin(),
                _ => (q * p[0] * 1.5 + if nz < p[0] * 0.4 { 0.6 } else { 0.0 }).min(1.0),
            }
        }
        LType::Phase => {
            let st = 2.0 + (p[2] * 10.0).floor();
            let sp = if md == "BARBER" { t * (0.5 + p[0] * 4.0) } else { (t * (0.5 + p[0] * 4.0)).sin() * 3.0 };
            if md == "FLANGE" {
                return 0.5 + 0.5 * (rr * (20.0 + p[1] * 60.0) * (1.0 + 0.3 * (t * (0.3 + p[0] * 3.0)).sin())).cos();
            }
            0.5 + 0.5 * (rr * (20.0 + p[1] * 60.0) + 3.0 * (aa * st / 2.0 + sp).sin()).cos()
        }
        LType::Grab => {
            // 16 sectors = the 16 steps; a step's ratchets are rings of blocks.
            // the step under the laser (at the top) burns red
            let si = ((aa / TAU) * 16.0).floor() as usize % 16;
            let frac = (aa / TAU) * 16.0 - si as f32;
            let tick = (t * 4.0).floor() as i64;
            let (v, rnd) = crate::state::grab_step(&l.gp, si as i64 + tick * 16, p[2], seed);
            if v == 0 {
                return if (rr * 30.0).floor() as i32 % 6 == 0 && frac < 0.5 { 0.3 } else { 0.03 };
            }
            let n = v as f32;
            let band = (rr * n).floor();
            let inb = rr * n - band;
            let gap = 0.5 - p[0] * 0.42;
            if inb > 1.0 - gap * 0.5 || frac < 0.06 || frac > 0.94 {
                return 0.04;
            }
            if si == 0 && band == 0.0 {
                return 2.0;
            }
            let dec = (1.0 - p[4] * 0.85).powi(band as i32);
            if rnd {
                if hash((rr * 40.0).floor() as i64, (aa * 30.0).floor() as i64, tick) < 0.5 { 0.9 * dec } else { 0.15 }
            } else {
                (0.95 * dec).max(0.2)
            }
        }
    }
}

/// how fast a disc spins
pub fn spin(l: &Layer, md: &str, ep: &[f32; 6], t: f32) -> f32 {
    match l.ty {
        LType::Disc => 0.35 + (1.0 - ep[0]) * 0.9,
        LType::Loop => (if md == "DOWN" || md == "OTP" { -1.0 } else { 1.0 }) * (0.4 + ep[0] * 2.2),
        LType::Scramble => {
            if hash((t * 3.0).floor() as i64, 5, l.seed as i64) < 0.25 {
                9.0
            } else {
                0.0
            }
        }
        LType::Phase => 0.2 + ep[0],
        LType::Burn => 0.6,
        LType::Grab => 0.5 + ep[1] * 1.2,
        _ => 0.3,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn disc(b: &mut Sub, cx: i32, cy: i32, rx: i32, ry: i32, th: i32, l: &Layer, md: &str, rot: f32, ep: &[f32; 6], t: f32, rim: u8, focus: bool, big: bool) {
    let col = lcol(l.ty);
    let (w, h) = (b.w, b.h);
    let hub_r = if big { 0.12 } else { 0.24 };
    let lim: f32 = if big { 0.975 } else { 0.9 };
    // the edge (seen from the side)
    for x in -rx..=rx {
        let xx = cx + x;
        if xx < 0 || xx >= w {
            continue;
        }
        let u = x as f32 / rx as f32;
        let yb = ry as f32 * (1.0 - u * u).max(0.0).sqrt();
        for k in 0..=th {
            let yy = (cy as f32 + yb + k as f32).round() as i32;
            if yy < 0 || yy >= h {
                continue;
            }
            let c = if k == th || x.abs() >= rx - 1 || (big && k == 3) || (big && k > 3 && xx % 7 == 0) {
                INK
            } else if bay(xx, yy) < if big && k < 3 { 0.6 } else { 0.3 } {
                INK
            } else {
                col
            };
            b.seti(xx, yy, c);
        }
    }
    let (y0, y1) = ((-ry).max(-cy), ry.min(h - 1 - cy));
    let (x0, x1) = ((-rx).max(-cx), rx.min(w - 1 - cx));
    let edge = lim * lim + if big { 0.03 } else { 0.0 };
    for y in y0..=y1 {
        for x in x0..=x1 {
            let uu = x as f32 / rx as f32;
            let vv = y as f32 / ry as f32;
            let d = uu * uu + vv * vv;
            if d > 1.0 {
                continue;
            }
            let r = d.sqrt();
            let (xp, yp) = (cx + x, cy + y);
            let cc = if d > edge {
                rim
            } else if r < hub_r * 0.38 {
                WELL
            } else if r < hub_r * 0.5 {
                INK
            } else if r < hub_r {
                if big && (r - hub_r * 0.8).abs() < 0.004 {
                    INK
                } else if bay(xp, yp) < 0.12 {
                    GREY
                } else {
                    HUB
                }
            } else {
                let v = pat(l, md, (r - hub_r) / (lim - hub_r), vv.atan2(uu) - rot, t, ep);
                if v >= 2.0 {
                    RED
                } else if v > bay(xp, yp) {
                    INK
                } else {
                    FACE
                }
            };
            b.seti(xp, yp, cc);
        }
    }
    if l.ty == LType::Phase {
        let p = ep;
        let st = 2.0 + (p[2] * 10.0).floor();
        let fq = 20.0 + p[1] * 60.0;
        let sp = if md == "BARBER" { t * (0.5 + p[0] * 4.0) } else { (t * (0.5 + p[0] * 4.0)).sin() * 3.0 };
        let kk = (0.55 * fq / TAU).round().max(1.0);
        let n = if big { 2400 } else { 400 };
        let (mut mk, mut mk2) = (i64::MIN, i64::MIN);
        for j in 0..n {
            let a = j as f32 / n as f32 * TAU;
            let rrn = if md == "FLANGE" { TAU * kk / (fq * (1.0 + 0.3 * (t * (0.3 + p[0] * 3.0)).sin())) } else { (TAU * kk - 3.0 * (a * st / 2.0 + sp).sin()) / fq };
            let rad = hub_r + cl(rrn) * (lim - hub_r);
            let sa = a + rot;
            let px = (cx as f32 + sa.cos() * rx as f32 * rad).round() as i32;
            let py = (cy as f32 + sa.sin() * ry as f32 * rad).round() as i32;
            if px >= 0 && px < w && py >= 0 && py < h {
                let ky = py as i64 * w as i64 + px as i64;
                if mk != ky {
                    b.diff(px, py);
                    mk = ky;
                }
                if big && py + 1 < h && mk2 != ky {
                    b.diff(px, py + 1);
                    mk2 = ky;
                }
            }
        }
    }
    if focus {
        for y in -1..=1 {
            for x in -2..=2 {
                b.seti(cx + x, cy + y, RED);
            }
        }
    }
}

pub fn ghost(b: &mut Sub, cx: f32, cy: f32, rx: f32, ry: f32) {
    for i in 0..140 {
        if i % 4 > 1 {
            continue;
        }
        let a = i as f32 / 140.0 * TAU;
        b.set(cx + a.cos() * rx, cy + a.sin() * ry, GREY);
    }
    b.l(cx - 3.0, cy, cx + 3.0, cy, GREY);
    b.l(cx, cy - 2.0, cx, cy + 2.0, GREY);
}

/// the GRID background of the overview
pub fn grid_bg(b: &mut Sub) {
    for y in 0..b.h {
        for x in 0..b.w {
            let c = if (x % 16 == 0 || y % 16 == 0) && (x + y) % 2 == 1 { LGREY } else { WELL };
            b.seti(x, y, c);
        }
    }
    let mut x = 0;
    while x < b.w {
        let mut y = 0;
        while y < b.h {
            b.l(x as f32 - 3.0, y as f32, x as f32 + 3.0, y as f32, RED);
            b.l(x as f32, y as f32 - 3.0, x as f32, y as f32 + 3.0, RED);
            y += 32;
        }
        x += 64;
    }
}

// ------------------------------------------------------------------ the waveform model

/// What a layer does to a waveform envelope `ia` (x in bars). Used for the
/// red "what you are changing" band over the real signal.
pub fn out_amp(l: &Layer, md: &str, e: &[f32; 6], x: f32, t: f32, ia: &dyn Fn(f32) -> f32) -> f32 {
    let seed = l.seed as i64;
    match l.ty {
        LType::Disc => {
            let tt = if l.sync && l.dk.on { crate::state::SPINB[crate::state::spin_idx(e[0])] as f32 / 4.0 } else if l.sync { crate::state::DIVB[crate::state::div_idx(e[0])] as f32 / 4.0 } else { crate::state::free_ms(e[0]) / 2000.0 };
            let mut o = ia(x);
            for k in 1..7 {
                let sp = if k % 2 == 1 { e[4] * tt * 0.4 } else { 0.0 };
                o += e[1].powi(k) * (1.0 - e[5] * 0.14 * k as f32).max(0.0) * ia(x - k as f32 * tt - sp + (t * 2.0 + k as f32).sin() * e[2] * 0.015);
            }
            if md == "DIRTY" || md == "DIGI" {
                o *= 0.85 + 0.3 * hash((x * 200.0).floor() as i64, (t * 8.0).floor() as i64, 1);
            }
            if hash((x * 60.0).floor() as i64, (t * 3.0).floor() as i64, 5) < e[3] * 0.35 {
                o *= 0.15;
            }
            (o * 0.8).min(1.15)
        }
        LType::Pit => {
            let f = cl(e[0] + (t * 1.5).sin() * e[3] * 0.35);
            let wn = 1 + ((1.0 - f) * 6.0).round() as i32;
            let mut sm = 0.0;
            let mut n = 0.0;
            for i in -wn..=wn {
                sm += ia(x + i as f32 * 0.004);
                n += 1.0;
            }
            sm /= n;
            let mut wet = sm * (0.45 + 0.4 * f) + e[1] * 0.6 * sm * (x * TAU * (8.0 + e[2] * 30.0) + t).sin().abs();
            if md == "HOLLOW" {
                wet *= 0.3 + 0.7 * (x * TAU * 6.0 * (1.0 + e[2])).sin().abs();
            }
            wet = (wet * (1.0 + e[4] * 3.0)).tanh() / (1.0 + e[4] * 0.4);
            (ia(x) * (1.0 - e[5]) + wet * e[5]).min(1.15)
        }
        LType::Smear => {
            let bins = 4.0 + ((1.0 - e[4]) * 60.0).floor();
            let shf = (e[5] - 0.5) * 0.06;
            let kn = 6 + (e[3] * 10.0).floor() as i32;
            let mut o: f32 = 0.0;
            for k in 0..kn {
                let kf = k as f32;
                let mut v = ia(x - shf - kf * e[1] * 0.02 - (e[0] - 0.5) * 0.02 * kf);
                v = (v * bins).round() / bins;
                o = o.max(v * (1.0 - kf / (kn as f32 + 1.0) * (1.0 - e[3] * 0.5)));
            }
            if e[2] > 0.5 {
                o = o.max(0.25 + 0.5 * (e[2] - 0.5) * (0.8 + 0.2 * (x * 90.0).sin()));
            }
            o
        }
        LType::Loop => {
            let len = 0.03 + e[1] * 0.2;
            let seg = (x / len).floor();
            let st = seg * len;
            let jit = (hash(seg as i64, 3, seed) - 0.5) * e[2] * 0.1;
            let rev = (md == "OTP") != (hash(seg as i64, 4, seed) < e[3] * 0.8);
            let mut ph = ((x - st) * (0.5 + e[0] * 1.5)) % len;
            if rev {
                ph = len - ph;
            }
            let fade = 1.0 - e[4] * 0.7 * (ph / len);
            let gr = if e[5] < 0.08 || ((ph / len * (2.0 + e[5] * 14.0)).floor() as i32) % 2 == 0 { 1.0 } else { 0.15 };
            ia(st + ph + jit) * fade * gr
        }
        LType::Scramble => {
            let nb = 4.0 + (e[0] * 20.0).floor();
            let xm = x.rem_euclid(1.0);
            let bi = (xm * nb).floor();
            let tick = (t * 2.0).floor() as i64;
            let sw = if hash(bi as i64, tick, seed) < e[1] + 0.1 { (bi + ((hash(bi as i64, tick, 7) - 0.5) * nb * (0.2 + e[3])).round()).rem_euclid(nb) } else { bi };
            let fr = ((xm * nb - bi) * (1.0 + (e[2] * 3.0).floor()) * if sw != bi { 0.5 + e[4] * 1.5 } else { 1.0 }) % 1.0;
            let mut o = ia((sw + fr) / nb);
            if md == "XOR" && sw != bi {
                o = (o - 0.6).abs();
            }
            if md == "HOLD" && sw != bi {
                o = ia(sw / nb);
            }
            o * if hash(bi as i64, tick, 9) < e[5] * 0.5 { 0.08 } else { 1.0 }
        }
        LType::Burn => {
            let rate = 0.001 + (1.0 - e[2]) * 0.02;
            let xs = (x / rate).floor() * rate;
            let src = ia(xs) * (1.0 - e[4] * 0.5) + ia(xs - 0.012) * e[4] * 0.5;
            let vv = src * (1.0 + e[0] * 5.0);
            let mut o = match md {
                "CLIP" => vv.min(1.0),
                "1-BIT" => {
                    if vv > 0.3 {
                        1.0
                    } else {
                        0.0
                    }
                }
                _ => (vv * 1.6).sin().abs(),
            };
            let lv = 2.0 + (e[1] * 12.0).floor();
            o = (o * lv).round() / lv;
            o += e[3] * 0.25 * hash((x * 300.0).floor() as i64, (t * 12.0).floor() as i64, 2);
            (o * e[5] + ia(x) * (1.0 - e[5])).min(1.15)
        }
        LType::Phase => {
            let p1 = x * TAU * (2.0 + e[2] * 10.0) + t * (0.5 + e[0] * 4.0) + e[5] * TAU;
            let n1 = p1.cos().abs();
            let n2 = (p1 + e[4] * PI).cos().abs();
            let g = 0.2 + 0.8 * n1.min(if e[4] > 0.05 { n2 } else { 1.0 });
            (ia(x) * (1.0 - e[1] * (1.0 - g)) + ia(x - 0.02) * e[3] * 0.45).min(1.15)
        }
        LType::Grab => {
            // x in bars: 16 steps a bar at 1/16
            let div = crate::state::GRAB_DIVB[crate::state::grab_idx(e[1])] as f32 / 4.0;
            let st = (x / div).floor();
            let (v, _) = crate::state::grab_step(&l.gp, st as i64, e[2], seed);
            if v == 0 {
                return ia(x);
            }
            let sub = div / v as f32;
            let off = x - st * div;
            let n = (off / sub).floor();
            let o = off - n * sub;
            let len = sub * (0.08 + 0.92 * e[0]);
            let g = if o < len { (1.0 - e[4] * 0.85).powi(n as i32) * ia(x - off + o) * 1.1 } else { 0.0 };
            (ia(x) * (1.0 - e[5]) + g * e[5]).min(1.15)
        }
    }
}

// ------------------------------------------------------------------ parameter displays

/// one parameter cell: a 112 x 32 drawing space mapped into the cell
pub struct Cell<'a, 'b> {
    pub b: &'a mut Sub<'b>,
    pub px: i32,
    pub cvy: i32,
    pub cw: i32,
    pub cvh: i32,
}

impl Cell<'_, '_> {
    fn set(&mut self, x: f32, y: f32, c: u8) {
        let (xr, yr) = (x.round(), y.round());
        if !(1.0..=110.0).contains(&xr) || !(10.0..=41.0).contains(&yr) {
            return;
        }
        let sx = self.cw as f32 / 112.0;
        let mx = self.px + (xr * sx).round() as i32;
        let my = self.cvy + (yr as i32 - 10);
        if mx <= self.px || mx >= self.px + self.cw - 1 || my <= self.cvy || my >= self.cvy + self.cvh - 1 {
            return;
        }
        self.b.seti(mx, my, c);
    }
    fn k(&mut self, x: f32, y: f32) {
        self.set(x, y, INK);
    }
    fn shade(&mut self, x: f32, y: f32, lv: f32, c: u8) {
        let sx = self.cw as f32 / 112.0;
        let mx = self.px + (x * sx).round() as i32;
        let my = self.cvy + y.round() as i32 - 10;
        if lv > bay(mx, my) {
            self.set(x, y, c);
        }
    }
    fn sh(&mut self, x: f32, y: f32, lv: f32) {
        self.shade(x, y, lv, INK);
    }
    #[allow(clippy::too_many_arguments)]
    fn ln(&mut self, ax: f32, ay: f32, bx: f32, by: f32, c: u8, dash: i32) {
        let n = (bx - ax).abs().max((by - ay).abs()) as i32;
        for j in 0..=n {
            if dash > 0 && (j % dash) as f32 >= dash as f32 / 2.0 {
                continue;
            }
            let d = n.max(1) as f32;
            self.set(ax + (bx - ax) * j as f32 / d, ay + (by - ay) * j as f32 / d, c);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn circ(&mut self, cx: f32, cy: f32, r: f32, c: u8, dash: i32, ryk: f32) {
        let n = 12.max((r * 7.0).round() as i32);
        for j in 0..n {
            if dash > 0 && (j % dash) as f32 >= dash as f32 / 2.0 {
                continue;
            }
            let a = j as f32 / n as f32 * TAU;
            self.set(cx + a.cos() * r, cy + a.sin() * r * ryk, c);
        }
    }
    fn vfill(&mut self, x: f32, y0: f32, y1: f32, lv: f32) {
        let mut y = y0;
        while y <= y1 {
            self.sh(x, y, lv);
            y += 1.0;
        }
    }
}

/// draw the display of one parameter
pub fn kind(cell: &mut Cell, k: Kind, e: f32, t: f32, l: &Layer) {
    let (r, g, kk) = (RED, GREY, INK);
    let w = 112.0;
    let (top, bot) = (14.0, 40.0);
    let seed = l.seed as i64;
    match k {
        Kind::Radius => {
            let (cx, cy, rr) = (22.0, 27.0, 12.0);
            let span = 0.1 + e * 0.9;
            for y in -12..=12 {
                for x in -12..=12 {
                    let (xf, yf) = (x as f32, y as f32);
                    let d = (xf * xf + yf * yf).sqrt();
                    if d > rr {
                        continue;
                    }
                    let a = (yf.atan2(xf) + TAU * 1.25) % TAU;
                    if a / TAU < span && d > 4.0 {
                        cell.sh(cx + xf, cy + yf, 0.45);
                    }
                }
            }
            cell.circ(cx, cy, rr, kk, 0, 1.0);
            cell.circ(cx, cy, 4.0, g, 2, 1.0);
            let ea = -PI / 2.0 + span * TAU;
            cell.ln(cx, cy, cx + ea.cos() * (rr + 3.0), cy + ea.sin() * (rr + 3.0), r, 0);
            cell.ln(cx, cy, cx, cy - rr - 2.0, kk, 0);
            let (rx0, rx1) = (44.0, 106.0);
            cell.ln(rx0, 35.0, rx1, 35.0, kk, 0);
            let nd = DIVS.len() as f32 - 1.0;
            for (i, d) in DIVS.iter().enumerate() {
                let x = rx0 + i as f32 * (rx1 - rx0) / nd;
                let dotted = d.contains('D') || d.contains('T');
                cell.ln(x, if dotted { 32.0 } else { 29.0 }, x, 35.0, if dotted { g } else { kk }, 0);
            }
            let at = rx0 + (e * nd).round() * (rx1 - rx0) / nd;
            for i in 0..4 {
                let fi = i as f32;
                cell.ln(at - fi, 37.0 + fi, at + fi, 37.0 + fi, r, 0);
            }
            let sp = 5.0 + e * 18.0;
            for i in 0..6 {
                let ex = rx0 + i as f32 * sp;
                if ex > rx1 {
                    break;
                }
                cell.circ(ex, 21.0, (4.0 - i as f32 * 0.6).max(1.0), if i == 0 { r } else { kk }, if i > 2 { 2 } else { 0 }, 1.0);
            }
        }
        Kind::Echo => {
            cell.ln(2.0, bot, w - 3.0, bot, g, 2);
            let (mut prevx, mut prevy) = (0.0, 0.0);
            for i in 0..10 {
                let hh = (24.0 * e.powi(i)).round();
                let x1 = 6.0 + i as f32 * 10.0;
                let yt = bot - hh;
                let mut y = yt;
                while y < bot {
                    for x in (x1 as i32 + 1)..(x1 as i32 + 6) {
                        cell.sh(x as f32, y, 0.4);
                    }
                    y += 1.0;
                }
                let c = if i == 0 { r } else { kk };
                cell.ln(x1, yt, x1, bot, c, 0);
                cell.ln(x1, yt, x1 + 6.0, yt, c, 0);
                if i > 0 {
                    cell.ln(prevx, prevy, x1, yt, g, 2);
                }
                prevx = x1;
                prevy = yt;
            }
        }
        Kind::Wave => {
            let amp = 3.0 + e * 9.0;
            let cyw = 27.0;
            cell.ln(2.0, cyw, w - 3.0, cyw, g, 2);
            for x in 2..(w as i32 - 2) {
                let xf = x as f32;
                let env = amp * (0.6 + 0.4 * (xf * 0.05 + t).sin());
                cell.vfill(xf, (cyw - env).round(), cyw + env, 0.15);
                cell.k(xf, cyw + (xf * 0.16 * (0.6 + e * 1.6) - t * 3.0).sin() * env);
            }
            let ph = ((t * 30.0) % (w - 4.0)).round() + 2.0;
            let py = cyw + (ph * 0.16 * (0.6 + e * 1.6) - t * 3.0).sin() * amp * (0.6 + 0.4 * (ph * 0.05 + t).sin());
            for y in -1..=1 {
                for x in -1..=1 {
                    cell.set(ph + x as f32, py + y as f32, r);
                }
            }
            cell.ln(ph, top, ph, bot, r, 4);
        }
        Kind::Scratch => {
            for y in (top as i32)..=(bot as i32) {
                let yf = y as f32;
                if y % 5 == 0 {
                    cell.ln(2.0, yf, w - 3.0, yf, g, 2);
                }
                for x in 2..(w as i32 - 2) {
                    if hash(x as i64, y as i64, 77) < e * 0.35 {
                        cell.k(x as f32, yf);
                    }
                }
            }
            let n = 1 + (e * 6.0).round() as i32;
            let mut r2 = Rng::new(l.seed);
            for i in 0..n {
                let ax = 4.0 + r2.f() * 100.0;
                let ay = top + r2.f() * 20.0;
                let ll = 12.0 + r2.f() * 40.0;
                let an = (r2.f() - 0.5) * 0.8;
                cell.ln(ax, ay, ax + an.cos() * ll, ay + an.sin() * ll * 0.4, if i == 0 { r } else { kk }, 0);
            }
        }
        Kind::Curve => {
            let mut x = 16.0;
            while x < w {
                cell.ln(x, top, x, bot, g, 2);
                x += 16.0;
            }
            let fc = e.max(0.05);
            let mut py0: Option<f32> = None;
            for x in 2..(w as i32 - 2) {
                let xf = x as f32;
                let rel = (xf / (w - 2.0)) / fc;
                let mag = 1.0 / ((1.0 - rel * rel).powi(2) + (rel * 0.7).powi(2)).sqrt();
                let yv = (bot - mag.min(1.4) * 15.0).round();
                cell.vfill(xf, yv + 1.0, bot, 0.28);
                if let Some(p) = py0 {
                    cell.ln(xf - 1.0, p, xf, yv, kk, 0);
                }
                py0 = Some(yv);
            }
            let cxp = 2.0 + fc * (w - 4.0);
            cell.ln(cxp, top, cxp, bot, r, 3);
            for i in 0..4 {
                let fi = i as f32;
                cell.ln(cxp - fi, top - 3.0 + fi, cxp + fi, top - 3.0 + fi, r, 0);
            }
        }
        Kind::Peak => {
            let q = e;
            let mut py1: Option<f32> = None;
            let (mut peakx, mut peaky) = (0.0, 99.0);
            cell.ln(2.0, 30.0, w - 3.0, 30.0, g, 3);
            for x in 2..(w as i32 - 2) {
                let xf = x as f32;
                let rel2 = (xf / (w - 2.0)) / 0.5;
                let mg = 1.0 / ((1.0 - rel2 * rel2).powi(2) + (rel2 * (1.05 - q)).powi(2)).sqrt();
                let yv2 = (bot - mg.min(2.4) * 9.0).round();
                if mg > 1.0 {
                    cell.vfill(xf, yv2 + 1.0, bot, 0.6);
                }
                if let Some(p) = py1 {
                    cell.ln(xf - 1.0, p, xf, yv2, kk, 0);
                }
                py1 = Some(yv2);
                if yv2 < peaky {
                    peaky = yv2;
                    peakx = xf;
                }
            }
            cell.circ(peakx, peaky, 3.0, r, 0, 1.0);
            cell.set(peakx, peaky, r);
        }
        Kind::Comb => {
            let teeth = 3.0 + (e * 12.0).round();
            let mut py2: Option<f32> = None;
            for x in 2..(w as i32 - 2) {
                let xf = x as f32;
                let c = 0.5 + 0.5 * (xf / (w - 4.0) * teeth * TAU + t).cos();
                let yv3 = (bot - c * 20.0).round();
                cell.vfill(xf, yv3 + 1.0, bot, 0.2);
                if let Some(p) = py2 {
                    cell.ln(xf - 1.0, p, xf, yv3, kk, 0);
                }
                py2 = Some(yv3);
                if c < 0.02 {
                    cell.ln(xf, top, xf, bot, g, 2);
                    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (0.0, -2.0), (-1.0, -3.0), (1.0, -3.0)] {
                        cell.set(xf + dx, bot + dy, r);
                    }
                }
            }
        }
        Kind::Orbit => {
            let (ocx, ocy, orr) = (56.0, 27.0, 9.0);
            cell.circ(ocx, ocy, orr, kk, 0, 1.0);
            cell.circ(ocx, ocy, orr + 5.0, g, 2, 0.8);
            let fq = 1.0 + (e * 4.0).round();
            for i in 0..300 {
                if i % 3 != 0 {
                    continue;
                }
                let s = i as f32 / 300.0 * TAU;
                cell.set(ocx + (s * fq + 1.0).sin() * 40.0, ocy + (s * 2.0).sin() * 9.0, g);
            }
            for i in 0..14 {
                let tt = t * (0.6 + e * 3.0) - i as f32 * 0.06;
                let x2 = ocx + (tt * fq + 1.0).sin() * 40.0;
                let y2 = ocy + (tt * 2.0).sin() * 9.0;
                if i == 0 {
                    for y in -1..=1 {
                        for x in -1..=1 {
                            cell.set(x2 + x as f32, y2 + y as f32, r);
                        }
                    }
                } else if bay(i, i * 3) < 1.0 - i as f32 / 14.0 {
                    cell.k(x2, y2);
                }
            }
            let tk = 3 + (e * 9.0).round() as i32;
            for i in 0..tk {
                let a2 = i as f32 / tk as f32 * TAU;
                cell.ln(ocx + a2.cos() * (orr - 3.0), ocy + a2.sin() * (orr - 3.0), ocx + a2.cos() * orr, ocy + a2.sin() * orr, kk, 0);
            }
        }
        Kind::Tilt => {
            cell.ln(56.0, top, 56.0, bot, g, 2);
            let max_row = if e > 0.5 { 0 } else { 7 };
            for y in 0..8 {
                let off = ((y as f32 - 3.5) * (e - 0.5) * 10.0 + (t + y as f32).sin() * 1.5).round();
                let yr = top + 1.0 + y as f32 * 3.0;
                for x in 0..30 {
                    cell.sh(41.0 + off + x as f32 + 2.0, yr + 1.0, 0.5);
                }
                cell.ln(41.0 + off, yr, 71.0 + off, yr, if y == max_row { r } else { kk }, 0);
            }
        }
        Kind::Spectrum => {
            let mut hs = [0.0f32; 13];
            let (mut tallest, mut thh) = (0, 0.0);
            for (i, hv) in hs.iter_mut().enumerate() {
                *hv = 6.0 + hash(i as i64, 3, seed) * 14.0 * (0.5 + 0.5 * (t * 0.7 + i as f32 * 0.6).sin());
                if *hv > thh {
                    thh = *hv;
                    tallest = i;
                }
            }
            for (i, hv) in hs.iter().enumerate() {
                let xb = 4.0 + i as f32 * 8.0;
                let yb = (bot - hv).round();
                let shf = (e * 10.0 * (i as f32 / 12.0)).round();
                cell.ln(xb + shf + 2.0, yb - 2.0, xb + shf + 7.0, yb - 2.0, g, 2);
                cell.ln(xb + shf + 7.0, yb - 2.0, xb + shf + 7.0, bot, g, 2);
                for x in 0..6 {
                    cell.vfill(xb + x as f32, yb, bot, 0.5);
                }
                cell.ln(xb, yb, xb, bot, kk, 0);
                cell.ln(xb, yb, xb + 5.0, yb, if i == tallest { r } else { kk }, 0);
            }
        }
        Kind::Freeze => {
            let (cols, rows) = (9, 3);
            let frozen = (e * (cols * rows) as f32).round() as i32;
            let mut idx = 0;
            for y in 0..rows {
                for x in 0..cols {
                    let x3 = 4.0 + x as f32 * 12.0;
                    let y3 = top + 1.0 + y as f32 * 8.0;
                    if idx < frozen {
                        for yy in 0..6 {
                            for xx in 0..9 {
                                cell.sh(x3 + xx as f32, y3 + yy as f32, 0.55);
                            }
                        }
                        cell.ln(x3, y3, x3 + 9.0, y3, kk, 0);
                        cell.ln(x3, y3 + 6.0, x3 + 9.0, y3 + 6.0, kk, 0);
                        cell.ln(x3, y3, x3, y3 + 6.0, kk, 0);
                        cell.ln(x3 + 9.0, y3, x3 + 9.0, y3 + 6.0, kk, 0);
                    } else if hash(idx as i64, (t * 8.0).floor() as i64, 4) < 0.6 {
                        cell.set(x3 + 4.0, y3 + 3.0, g);
                    }
                    if idx == frozen - 1 {
                        cell.ln(x3 - 1.0, y3 - 1.0, x3 + 10.0, y3 - 1.0, r, 0);
                        cell.ln(x3 - 1.0, y3 + 7.0, x3 + 10.0, y3 + 7.0, r, 0);
                        cell.ln(x3 - 1.0, y3 - 1.0, x3 - 1.0, y3 + 7.0, r, 0);
                        cell.ln(x3 + 10.0, y3 - 1.0, x3 + 10.0, y3 + 7.0, r, 0);
                    }
                    idx += 1;
                }
            }
        }
        Kind::Stair => {
            let steps = 2.0 + (e * 12.0).round();
            let mut pys: Option<f32> = None;
            let ph2 = ((t * 25.0) % (w - 4.0)).round() + 2.0;
            for x in 2..(w as i32 - 2) {
                let xf = x as f32;
                let s2 = (xf / (w - 4.0) * TAU * 1.5 + t * 0.5).sin();
                let qv = (s2 * steps / 2.0).round() / (steps / 2.0);
                let yq = (27.0 - qv * 10.0).round();
                if x % 2 == 0 {
                    cell.set(xf, 27.0 - s2 * 10.0, g);
                }
                cell.vfill(xf, yq + 1.0, bot, 0.22);
                let cur = (xf - ph2).abs() < w / steps / 2.0;
                match pys {
                    Some(p) => cell.ln(xf - 1.0, p, xf, yq, if cur { r } else { kk }, 0),
                    None => cell.k(xf, yq),
                }
                pys = Some(yq);
            }
        }
        Kind::Blocks => {
            let n2 = 2 + (e * 12.0).floor() as i32;
            let w2 = (w - 6.0) / n2 as f32;
            let cur_b = ((t * 4.0).floor() as i32) % n2;
            let mut x = 2;
            while x < w as i32 - 2 {
                cell.set(x as f32, 30.0 + (x as f32 * 0.2).sin() * 6.0, g);
                x += 2;
            }
            for i in 0..n2 {
                let xa = (3.0 + i as f32 * w2).round();
                let xb = (3.0 + (i + 1) as f32 * w2).round() - 1.0;
                if i % 2 == 1 {
                    for xx in (xa as i32)..=(xb as i32) {
                        cell.vfill(xx as f32, 22.0, bot, 0.35);
                    }
                }
                cell.ln(xa, 20.0, xa, bot, kk, 0);
                if i == cur_b {
                    cell.ln(xa, top + 1.0, xb, top + 1.0, r, 0);
                    cell.ln(xa, top + 1.0, xa, top + 4.0, r, 0);
                    cell.ln(xb, top + 1.0, xb, top + 4.0, r, 0);
                    for xx in (xa as i32)..=(xb as i32) {
                        for y in 22..=(bot as i32) {
                            cell.shade(xx as f32, y as f32, 0.5, r);
                        }
                    }
                }
            }
            cell.ln(w - 3.0, 20.0, w - 3.0, bot, kk, 0);
            cell.ln(2.0, bot, w - 3.0, bot, kk, 0);
        }
        Kind::Jitter => {
            for i in 0..12 {
                let nx = 6.0 + i as f32 * 9.0;
                let jx = nx + ((hash(i, (t * 3.0).floor() as i64, seed) - 0.5) * e * 14.0).round();
                cell.ln(nx, top, nx, bot, g, 2);
                let big = (jx - nx).abs() > e * 5.0;
                for y in 26..=(bot as i32) {
                    for x in (nx.min(jx) as i32)..=(nx.max(jx) as i32) {
                        cell.sh(x as f32, y as f32, 0.4);
                    }
                }
                let c = if big { r } else { kk };
                cell.ln(jx, 22.0, jx, bot, c, 0);
                cell.set(jx - 1.0, 22.0, c);
                cell.set(jx + 1.0, 22.0, c);
            }
        }
        Kind::Dir => {
            for i in 0..8 {
                let rev = hash(i, (t * 2.0).floor() as i64, seed) < e;
                let xd = 4.0 + i as f32 * 13.0;
                if rev {
                    for y in (top as i32)..=(bot as i32) {
                        for x in 0..11 {
                            cell.sh(xd + x as f32, y as f32, 0.25);
                        }
                    }
                    cell.ln(xd, top + 2.0, xd + 10.0, bot - 2.0, r, 0);
                    cell.ln(xd + 10.0, bot - 2.0, xd + 6.0, bot - 2.0, r, 0);
                    cell.ln(xd + 10.0, bot - 2.0, xd + 10.0, bot - 6.0, r, 0);
                } else {
                    cell.ln(xd, bot - 2.0, xd + 10.0, top + 2.0, kk, 0);
                    cell.ln(xd + 10.0, top + 2.0, xd + 6.0, top + 2.0, kk, 0);
                    cell.ln(xd + 10.0, top + 2.0, xd + 10.0, top + 6.0, kk, 0);
                }
            }
        }
        Kind::Dice => {
            let tick = (t * 4.0).floor() as i64;
            let col_h = tick % 15;
            for y in (top as i32)..=(bot as i32) {
                let x0 = 3 + col_h as i32 * 7 - 2;
                for x in x0..(x0 + 6) {
                    cell.sh(x as f32, y as f32, 0.2);
                }
            }
            for y in 0..4 {
                for x in 0..15 {
                    let on = hash(x + y * 15, tick / 15, seed) < e;
                    let xc = 3.0 + x as f32 * 7.0;
                    let yc = top + 2.0 + y as f32 * 6.0;
                    if on {
                        let c = if x == col_h { r } else { kk };
                        for a3 in 0..3 {
                            for b3 in 0..3 {
                                cell.set(xc + a3 as f32, yc + b3 as f32, c);
                            }
                        }
                    } else {
                        cell.set(xc + 1.0, yc + 1.0, g);
                    }
                }
            }
        }
        Kind::Repeat => {
            let nr = 1 + (e * 7.0).round() as i32;
            let (mut xx, mut wd) = (4.0f32, 40.0f32);
            let cur_r = ((t * 5.0).floor() as i32) % nr;
            let mut i = 0;
            while i < nr && xx < w - 4.0 {
                let hr = (22.0 - i as f32 * 2.0).max(4.0);
                let yr2 = bot - hr;
                let xe = (w - 3.0).min(xx + wd);
                if i % 2 == 0 {
                    for x in (xx as i32)..=(xe as i32) {
                        cell.vfill(x as f32, yr2, bot, 0.4);
                    }
                }
                let c = if i == cur_r { r } else { kk };
                cell.ln(xx, yr2, xe, yr2, c, 0);
                cell.ln(xx, yr2, xx, bot, c, 0);
                cell.ln(xe, yr2, xe, bot, c, 0);
                xx = xe + 2.0;
                wd = (wd * 0.62).max(3.0);
                i += 1;
            }
            cell.ln(2.0, bot, w - 3.0, bot, kk, 0);
        }
        Kind::Fold => {
            let amt = 1.0 + e * 6.0;
            let mut pyf: Option<f32> = None;
            cell.ln(2.0, bot, w - 3.0, top, g, 3);
            for x in 2..(w as i32 - 2) {
                let xf = x as f32;
                let inp = (xf / (w - 2.0)) * 2.0 - 1.0;
                let o = (inp * amt * 1.4).sin() * 0.95;
                let yf = (27.0 - o * 11.0).round();
                cell.vfill(xf, 27.0f32.min(yf), 27.0f32.max(yf), 0.35);
                if let Some(p) = pyf {
                    cell.ln(xf - 1.0, p, xf, yf, if o.abs() > 0.92 { r } else { kk }, 0);
                }
                pyf = Some(yf);
            }
        }
        Kind::Sample => {
            let srate = 3 + ((1.0 - e) * 14.0).round() as i32;
            let mut last = 0.0;
            for x in 2..(w as i32 - 2) {
                let xf = x as f32;
                let sv = (xf * 0.09 + t * 2.0).sin() * 10.0 + 27.0;
                if x % 2 == 0 {
                    cell.set(xf, sv, g);
                }
                if (x - 2) % srate == 0 {
                    last = sv;
                    cell.ln(xf, sv, xf, bot, kk, 0);
                    for y in -1..=1 {
                        for q2 in -1..=1 {
                            cell.set(xf + q2 as f32, sv + y as f32, r);
                        }
                    }
                }
                cell.k(xf, last);
                cell.vfill(xf, last.round() + 2.0, bot, 0.18);
            }
        }
        Kind::Mix => {
            let (c1x, c2x, cym, rw) = (40.0, 56.0 + e * 18.0, 27.0, 4.0 + e * 9.0);
            for y in (top as i32)..=(bot as i32) {
                for x in 2..(w as i32 - 2) {
                    let (xf, yf) = (x as f32, y as f32);
                    let d1 = (xf - c1x).hypot(yf - cym);
                    let d2 = (xf - c2x).hypot(yf - cym);
                    if d2 < rw {
                        cell.sh(xf, yf, if d1 < 10.0 { 0.8 } else { 0.4 });
                    }
                }
            }
            cell.circ(c1x, cym, 10.0, g, 2, 1.0);
            cell.circ(c2x, cym, rw, kk, 0, 1.0);
            for y in -1..=1 {
                for x in -1..=1 {
                    cell.set(c2x + x as f32, cym + y as f32, r);
                }
            }
            cell.ln(c1x, cym, c2x, cym, g, 2);
        }
        Kind::Notch => {
            let mut pyn: Option<f32> = None;
            let nn = 2 + (e * 4.0).round() as i32;
            for x in 2..(w as i32 - 2) {
                let xf = x as f32;
                let f2 = xf / (w - 4.0);
                let mut g2: f32 = 1.0;
                for i in 0..nn {
                    let pos = ((i as f32 + 0.5) / nn as f32 + 0.08 * (t * 1.3 + i as f32).sin()) % 1.0;
                    g2 *= ((f2 - pos).abs() * 18.0).min(1.0);
                }
                let yn = (bot - 4.0 - g2 * 16.0).round();
                cell.vfill(xf, yn + 1.0, bot, 0.3);
                if let Some(p) = pyn {
                    cell.ln(xf - 1.0, p, xf, yn, kk, 0);
                }
                pyn = Some(yn);
                if g2 < 0.05 {
                    cell.set(xf, yn - 2.0, r);
                    cell.set(xf - 1.0, yn - 3.0, r);
                    cell.set(xf + 1.0, yn - 3.0, r);
                    cell.ln(xf, top, xf, yn - 5.0, g, 2);
                }
            }
        }
        Kind::Pan => {
            let spr = e;
            for (a, b) in [(3.0f32, 12.0f32), (99.0, 108.0)] {
                for y in 18..=36 {
                    for x in (a as i32)..=(b as i32) {
                        cell.sh(x as f32, y as f32, 0.45);
                    }
                }
                cell.ln(a, 18.0, b, 18.0, kk, 0);
                cell.ln(a, 36.0, b, 36.0, kk, 0);
                cell.ln(a, 18.0, a, 36.0, kk, 0);
                cell.ln(b, 18.0, b, 36.0, kk, 0);
            }
            cell.ln(56.0, top, 56.0, bot, g, 2);
            let (mut px, mut py) = (56.0, top + 1.0);
            for i in 0..8 {
                let dir = if i % 2 == 1 { 1.0 } else { -1.0 };
                let nx = 56.0 + dir * spr * 38.0 * (1.0 - i as f32 * 0.08);
                let ny = top + 2.0 + i as f32 * 3.4;
                let c = if i == 0 { r } else { kk };
                cell.ln(px, py, nx, ny, c, 0);
                cell.circ(nx, ny, if i == 0 { 2.0 } else { 1.0 }, c, 0, 1.0);
                px = nx;
                py = ny;
            }
        }
        Kind::Fade => {
            let rise = 4.0 + e * 40.0;
            let (x1, x4) = (6.0, w - 6.0);
            let (x2, x3) = (x1 + rise, x4 - rise);
            let yt = top + 2.0;
            cell.ln(2.0, bot, w - 3.0, bot, g, 2);
            for x in (x1 as i32)..=(x4 as i32) {
                let xf = x as f32;
                let hy = if xf < x2 {
                    bot - (bot - yt) * (xf - x1) / rise
                } else if xf > x3 {
                    bot - (bot - yt) * (x4 - xf) / rise
                } else {
                    yt
                };
                cell.vfill(xf, hy.round(), bot, 0.3);
            }
            cell.ln(x1, bot, x2, yt, kk, 0);
            cell.ln(x2, yt, x3, yt, kk, 0);
            cell.ln(x3, yt, x4, bot, kk, 0);
            for y in -1..=1 {
                for x in -1..=1 {
                    cell.set(x2 + x as f32, yt + y as f32, r);
                    cell.set(x3 + x as f32, yt + y as f32, r);
                }
            }
            let phf = x1 + ((t * 30.0) % (x4 - x1));
            cell.ln(phf, top, phf, bot, r, 3);
        }
        Kind::Gate => {
            let pw = 2.0 + e * 10.0;
            let cur_g = ((t * 4.0).floor() as i32) % 8;
            cell.ln(2.0, bot, w - 3.0, bot, g, 2);
            for i in 0..8 {
                let gx = 4.0 + i as f32 * 13.0;
                let cg = if i == cur_g { r } else { kk };
                for y in ((top + 4.0) as i32)..=(bot as i32) {
                    for x in (gx as i32)..((gx + pw) as i32) {
                        cell.shade(x as f32, y as f32, if i == cur_g { 0.6 } else { 0.3 }, cg);
                    }
                }
                cell.ln(gx, bot, gx, top + 4.0, cg, 0);
                cell.ln(gx, top + 4.0, gx + pw, top + 4.0, cg, 0);
                cell.ln(gx + pw, top + 4.0, gx + pw, bot, cg, 0);
            }
        }
    }
}

// ------------------------------------------------------------------ mod sources

/// a mod source over time: `hist` oldest first, values -1..1
#[allow(clippy::too_many_arguments)]
pub fn mod_disp(b: &mut Sub, src: usize, x0: i32, y0: i32, w: i32, h: i32, hist: &[f32], steps: &[f32; 16], cur_step: usize) {
    let (top, bot) = (y0, y0 + h - 1);
    let mid = ((top + bot) as f32 / 2.0).round();
    let amp = (bot - top) as f32 / 2.0;
    if src == 2 {
        let bw = w as f32 / 16.0;
        for (i, v2) in steps.iter().enumerate() {
            let bx = (x0 as f32 + i as f32 * bw).round() as i32;
            let yt = (mid - v2 * amp).round();
            let c = if i == cur_step { RED } else { INK };
            for y in (yt.min(mid) as i32)..=(yt.max(mid) as i32) {
                for x in bx..(bx + bw as i32 - 1) {
                    b.shade(x, y, if i == cur_step { 1.0 } else { 0.45 }, c);
                }
            }
            b.l(bx as f32, yt, bx as f32 + bw - 2.0, yt, c);
        }
        return;
    }
    let n = hist.len();
    let mut prev: Option<f32> = None;
    for x in 0..w {
        let k = (n as i32 - w + x).max(0) as usize;
        let v = hist.get(k).copied().unwrap_or(0.0);
        let y = (mid - v * amp).round();
        if src == 3 {
            for yy in (y as i32)..=bot {
                b.shade(x0 + x, yy, 0.35, INK);
            }
        } else {
            for yy in (y.min(mid) as i32)..=(y.max(mid) as i32) {
                b.shade(x0 + x, yy, 0.22, INK);
            }
        }
        if let Some(p) = prev {
            b.l((x0 + x - 1) as f32, p, (x0 + x) as f32, y, INK);
        }
        prev = Some(y);
    }
    if let Some(p) = prev {
        b.rect(x0 + w - 3, p as i32 - 1, 3, 3, RED);
    }
}

// ------------------------------------------------------------------ icons

/// SVG path (M L H V Q A Z, upper and lower case) to polylines
pub fn icon_paths(d: &str) -> Vec<Vec<[f32; 2]>> {
    let mut out: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut toks: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            if !cur.is_empty() {
                toks.push(std::mem::take(&mut cur));
            }
            toks.push(ch.to_string());
        } else if ch == ' ' || ch == ',' {
            if !cur.is_empty() {
                toks.push(std::mem::take(&mut cur));
            }
        } else if ch == '-' && !cur.is_empty() {
            toks.push(std::mem::take(&mut cur));
            cur.push(ch);
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        toks.push(cur);
    }
    let mut i = 0;
    let (mut x, mut y, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut cmd = 'M';
    fn num(toks: &[String], i: &mut usize) -> f32 {
        let v = toks.get(*i).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
        *i += 1;
        v
    }
    while i < toks.len() {
        if toks[i].chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false) {
            cmd = toks[i].chars().next().unwrap();
            i += 1;
            if cmd == 'z' || cmd == 'Z' {
                if let Some(p) = out.last_mut() {
                    p.push([sx, sy]);
                }
                x = sx;
                y = sy;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        match cmd.to_ascii_uppercase() {
            'M' => {
                let (nx, ny) = (num(&toks, &mut i), num(&toks, &mut i));
                x = if rel { x + nx } else { nx };
                y = if rel { y + ny } else { ny };
                sx = x;
                sy = y;
                out.push(vec![[x, y]]);
                cmd = if rel { 'l' } else { 'L' };
            }
            'L' => {
                let (nx, ny) = (num(&toks, &mut i), num(&toks, &mut i));
                x = if rel { x + nx } else { nx };
                y = if rel { y + ny } else { ny };
                if let Some(p) = out.last_mut() {
                    p.push([x, y]);
                }
            }
            'H' => {
                let nx = num(&toks, &mut i);
                x = if rel { x + nx } else { nx };
                if let Some(p) = out.last_mut() {
                    p.push([x, y]);
                }
            }
            'V' => {
                let ny = num(&toks, &mut i);
                y = if rel { y + ny } else { ny };
                if let Some(p) = out.last_mut() {
                    p.push([x, y]);
                }
            }
            'Q' => {
                let (cx, cy, mut ex, mut ey) = (num(&toks, &mut i), num(&toks, &mut i), num(&toks, &mut i), num(&toks, &mut i));
                let (cx, cy) = if rel { (x + cx, y + cy) } else { (cx, cy) };
                if rel {
                    ex += x;
                    ey += y;
                }
                if let Some(p) = out.last_mut() {
                    for k in 1..=8 {
                        let s = k as f32 / 8.0;
                        let u = 1.0 - s;
                        p.push([u * u * x + 2.0 * u * s * cx + s * s * ex, u * u * y + 2.0 * u * s * cy + s * s * ey]);
                    }
                }
                x = ex;
                y = ey;
            }
            'A' => {
                let (rx, ry, _rot, large, sweep) = (num(&toks, &mut i), num(&toks, &mut i), num(&toks, &mut i), num(&toks, &mut i), num(&toks, &mut i));
                let (mut ex, mut ey) = (num(&toks, &mut i), num(&toks, &mut i));
                if rel {
                    ex += x;
                    ey += y;
                }
                let pts = arc(x, y, rx, ry, large != 0.0, sweep != 0.0, ex, ey);
                if let Some(p) = out.last_mut() {
                    p.extend(pts);
                }
                x = ex;
                y = ey;
            }
            _ => i += 1,
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn arc(x1: f32, y1: f32, rx: f32, ry: f32, large: bool, sweep: bool, x2: f32, y2: f32) -> Vec<[f32; 2]> {
    let (mut rx, mut ry) = (rx.abs().max(0.01), ry.abs().max(0.01));
    let dx = (x1 - x2) / 2.0;
    let dy = (y1 - y2) / 2.0;
    let lam = (dx * dx) / (rx * rx) + (dy * dy) / (ry * ry);
    if lam > 1.0 {
        rx *= lam.sqrt();
        ry *= lam.sqrt();
    }
    let num = (rx * rx * ry * ry - rx * rx * dy * dy - ry * ry * dx * dx).max(0.0);
    let den = rx * rx * dy * dy + ry * ry * dx * dx;
    let mut co = if den > 0.0 { (num / den).sqrt() } else { 0.0 };
    if large == sweep {
        co = -co;
    }
    let cx = co * rx * dy / ry + (x1 + x2) / 2.0;
    let cy = -co * ry * dx / rx + (y1 + y2) / 2.0;
    let a1 = ((y1 - cy) / ry).atan2((x1 - cx) / rx);
    let a2 = ((y2 - cy) / ry).atan2((x2 - cx) / rx);
    let mut da = a2 - a1;
    if sweep && da < 0.0 {
        da += TAU;
    }
    if !sweep && da > 0.0 {
        da -= TAU;
    }
    let n = 16;
    (1..=n)
        .map(|k| {
            let a = a1 + da * k as f32 / n as f32;
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}

/// put an icon (24x16 view box) into the overlay at grid position x,y, size w x h
#[allow(clippy::too_many_arguments)]
pub fn icon(p: &mut Px, d: &str, x: f32, y: f32, w: f32, h: f32, c: u8) {
    icon_w(p, d, x, y, w, h, c, 1.5);
}

pub fn icon_w(p: &mut Px, d: &str, x: f32, y: f32, w: f32, h: f32, c: u8, lw: f32) {
    let sx = w / 24.0;
    let sy = h / 16.0;
    for pl in icon_paths(d) {
        for s in pl.windows(2) {
            p.ln([x + s[0][0] * sx, y + s[0][1] * sy], [x + s[1][0] * sx, y + s[1][1] * sy], c, lw);
        }
    }
}

/// A cracked disc: past 70 DEPTH jagged cracks run from the hub to the rim,
/// near full DEPTH pieces of the rim are missing. `hurt` (a crack event just
/// happened) turns the cracks red and throws a few splinters.
#[allow(clippy::too_many_arguments)]
pub fn cracks(b: &mut Sub, cx: i32, cy: i32, rx: i32, ry: i32, seed: u32, crack: f32, hurt: f32, rot: f32, t: f32, bg: u8) {
    if crack <= 0.0 {
        return;
    }
    let s = seed as i64;
    let at = |r: f32, a: f32| (cx as f32 + r * rx as f32 * a.cos(), cy as f32 + r * ry as f32 * a.sin());
    // missing pieces of the rim
    let bites = ((crack - 0.3) * 5.0).max(0.0).ceil() as i64;
    for k in 0..bites {
        let a0 = hash(s, k, 41) * std::f32::consts::TAU + rot;
        // the first bite is a whole wedge out of the disc
        let wedge = k == 0 && crack > 0.55;
        let span = if wedge { 0.45 + crack * 0.3 } else { 0.25 + hash(s, k, 42) * 0.35 };
        let deep = if wedge { 0.2 } else { 0.6 + hash(s, k, 43) * 0.15 };
        let steps = (span * rx.max(ry) as f32 * 2.0) as i32 + 4;
        for i in 0..=steps {
            let a = a0 + span * i as f32 / steps as f32;
            // a jagged inner edge
            let r0 = deep + (hash(s, k * 97 + (i / 2) as i64, 44) - 0.5) * 0.12;
            let mut r = r0;
            while r <= 1.04 {
                let (x, y) = at(r, a);
                b.set(x, y, bg);
                r += 0.5 / rx.max(ry) as f32;
            }
            let (x, y) = at(r0, a);
            b.set(x, y, INK);
        }
    }
    // the cracks
    let n = 1 + (crack * 5.0) as i64;
    let red = hurt > 0.35;
    for k in 0..n {
        let mut a = hash(s, k, 45) * std::f32::consts::TAU + rot;
        let mut r = 0.28 + hash(s, k, 46) * 0.2;
        let (mut px, mut py) = at(r, a);
        let mut j = 0;
        while r < 1.0 {
            r += 0.08 + hash(s, k * 31 + j, 47) * 0.06;
            a += (hash(s, k * 31 + j, 48) - 0.5) * 0.35;
            let (x, y) = at(r.min(1.0), a);
            // a gap with dark edges: you see through the disc
            b.l(px, py, x, y, if red { RED } else { bg });
            b.l(px + 1.0, py, x + 1.0, y, if red { RED } else { bg });
            b.l(px - 1.0, py, x - 1.0, y, INK);
            b.l(px + 2.0, py + 1.0, x + 2.0, y + 1.0, INK);
            if rx > 100 {
                // seen big: a wide split with a dark shadow
                for o in [-1.0, 0.0, 1.0, 2.0] {
                    b.l(px + o, py + 1.0, x + o, y + 1.0, if red { RED } else { bg });
                }
                b.l(px - 2.0, py + 1.0, x - 2.0, y + 1.0, INK);
                b.l(px + 3.0, py + 2.0, x + 3.0, y + 2.0, INK);
                b.l(px + 3.0, py + 3.0, x + 3.0, y + 3.0, INK);
            }
            px = x;
            py = y;
            j += 1;
            // a branch now and then
            if hash(s, k * 31 + j, 49) < 0.25 {
                let a2 = a + (hash(s, k, j + 50) - 0.5) * 1.4;
                let (x2, y2) = at((r + 0.15).min(1.0), a2);
                b.l(x, y, x2, y2, if red { RED } else { INK });
            }
        }
        if red {
            // splinters flying off the rim
            for q in 0..3 {
                let d = 1.05 + hurt * 0.2 + q as f32 * 0.06 + (t * 7.0 + q as f32).sin().abs() * 0.05;
                let (x, y) = at(d, a + (q as f32 - 1.0) * 0.08);
                b.set(x, y, RED);
                b.set(x + 1.0, y, RED);
            }
        }
    }
}
