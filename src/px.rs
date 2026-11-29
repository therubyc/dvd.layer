//! A small pixel canvas: everything graphic is drawn on a 640x410 grid with a
//! fixed palette and shown at 2x without smoothing. Text and the little
//! vector icons are drawn on top at full resolution by the editor.

pub const LW: usize = 640;
pub const LH: usize = 410;

pub const DESK: u8 = 0;
pub const WIN: u8 = 1;
pub const INK: u8 = 2;
pub const RED: u8 = 3;
pub const WHITE: u8 = 4;
pub const WELL: u8 = 5;
pub const DOT: u8 = 6;
pub const FACE: u8 = 7;
pub const HUB: u8 = 8;
pub const GREY: u8 = 9;
pub const LGREY: u8 = 10;
pub const PANEL: u8 = 11;
pub const CHIP: u8 = 12;
pub const DESKDOT: u8 = 13;
pub const LINE: u8 = 14;
pub const SOFT: u8 = 15;
pub const DGREY: u8 = 16;
pub const TXT2: u8 = 17;
/// first of the seven layer colours (in type order)
pub const LCOL: u8 = 18;
pub const HOVER: u8 = 25;
pub const REDH: u8 = 26;
pub const MGREY: u8 = 27;
/// the eighth layer colour (GRAB, 0.4)
pub const GCOL: u8 = 28;

pub const PAL: [[u8; 3]; 29] = [
    [0x00, 0x00, 0xaa],
    [0xc0, 0xc0, 0xc0],
    [0x00, 0x00, 0x00],
    [0xaa, 0x00, 0x00],
    [0xff, 0xff, 0xff],
    [0xd0, 0xd0, 0xd0],
    [0xa0, 0xa0, 0xa0],
    [0xf4, 0xf4, 0xf4],
    [0xe2, 0xe2, 0xe2],
    [0x88, 0x88, 0x88],
    [0xb4, 0xb4, 0xb4],
    [0xec, 0xec, 0xec],
    [0xe6, 0xe6, 0xe6],
    [0x33, 0x33, 0xcc],
    [0x55, 0x55, 0xff],
    [0xaa, 0xaa, 0xff],
    [0x55, 0x55, 0x55],
    [0x33, 0x33, 0x33],
    [0x55, 0x55, 0x55],
    [0x00, 0xaa, 0xaa],
    [0xaa, 0x00, 0xaa],
    [0x00, 0xaa, 0x00],
    [0xaa, 0x55, 0x00],
    [0xff, 0x55, 0x55],
    [0x55, 0x55, 0xff],
    [0xd8, 0xd8, 0xd8],
    [0xcc, 0x11, 0x11],
    [0x77, 0x77, 0x77],
    [0xcc, 0xaa, 0x00],
];

const BAYER4: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// ordered dither threshold of a pixel, 0..1
#[inline]
pub fn bay(x: i32, y: i32) -> f32 {
    (BAYER4[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0
}

#[derive(Clone, Copy, PartialEq)]
pub enum F {
    /// Inter 17 (window name)
    Title,
    /// Inter 26 (the big type name)
    Big,
    /// Inter 12 (window title bands)
    Label,
    /// mono 11
    Mono,
    /// mono 10
    Small,
    /// mono 9
    Tiny,
    /// mono 8 (under icons)
    Micro,
}

impl F {
    /// screen px size
    pub fn size(self) -> f32 {
        match self {
            F::Title => 17.0,
            F::Big => 26.0,
            F::Label => 12.0,
            F::Mono => 11.0,
            F::Small => 10.0,
            F::Tiny => 9.0,
            F::Micro => 8.0,
        }
    }
    pub fn mono(self) -> bool {
        !matches!(self, F::Title | F::Big | F::Label)
    }
}

/// width of a mono text in grid pixels
pub fn tw(s: &str, f: F) -> i32 {
    let cw = if f.mono() { 0.6 } else { 0.7 } * f.size() * 0.5;
    (s.chars().count() as f32 * cw).ceil() as i32
}

#[derive(Clone, Copy, PartialEq)]
pub enum Al {
    L,
    R,
    C,
}

pub struct Txt {
    pub x: f32,
    pub y: f32,
    pub s: String,
    pub f: F,
    pub c: u8,
    pub al: Al,
}

/// a crisp line on top (icons), grid coordinates
pub struct Ln {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub c: u8,
    pub w: f32,
}

pub struct Px {
    pub b: Vec<u8>,
    pub texts: Vec<Txt>,
    pub lines: Vec<Ln>,
    /// clip rectangle for set()
    pub clip: [i32; 4],
}

impl Default for Px {
    fn default() -> Self {
        Self::new()
    }
}

impl Px {
    pub fn new() -> Self {
        Px { b: vec![0; LW * LH], texts: Vec::new(), lines: Vec::new(), clip: [0, 0, LW as i32, LH as i32] }
    }
    pub fn clear(&mut self, c: u8) {
        self.b.iter_mut().for_each(|p| *p = c);
        self.texts.clear();
        self.lines.clear();
        self.noclip();
    }
    pub fn clip_to(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.clip = [x.max(0), y.max(0), (x + w).min(LW as i32), (y + h).min(LH as i32)];
    }
    pub fn noclip(&mut self) {
        self.clip = [0, 0, LW as i32, LH as i32];
    }
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: u8) {
        if x >= self.clip[0] && y >= self.clip[1] && x < self.clip[2] && y < self.clip[3] {
            self.b[y as usize * LW + x as usize] = c;
        }
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && (x as usize) < LW && (y as usize) < LH {
            self.b[y as usize * LW + x as usize]
        } else {
            0
        }
    }
    /// red over red turns black (the difference rule)
    #[inline]
    pub fn diff(&mut self, x: i32, y: i32) {
        let c = self.get(x, y);
        self.set(x, y, if c == RED { INK } else { RED });
    }
    #[inline]
    pub fn shade(&mut self, x: i32, y: i32, lv: f32, c: u8) {
        if lv > bay(x, y) {
            self.set(x, y, c);
        }
    }
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }
    pub fn tone(&mut self, x: i32, y: i32, w: i32, h: i32, lv: f32, c: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.shade(xx, yy, lv, c);
            }
        }
    }
    pub fn hline(&mut self, x0: i32, x1: i32, y: i32, c: u8) {
        for x in x0.min(x1)..=x0.max(x1) {
            self.set(x, y, c);
        }
    }
    pub fn vline(&mut self, x: i32, y0: i32, y1: i32, c: u8) {
        for y in y0.min(y1)..=y0.max(y1) {
            self.set(x, y, c);
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.hline(x, x + w - 1, y, c);
        self.hline(x, x + w - 1, y + h - 1, c);
        self.vline(x, y, y + h - 1, c);
        self.vline(x + w - 1, y, y + h - 1, c);
    }
    /// Bresenham; `dash` > 0 draws dash/2 on, dash/2 off
    pub fn line_d(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u8, dash: i32, off: i32) {
        let (mut x0, mut y0, x1, y1) = (x0.round() as i32, y0.round() as i32, x1.round() as i32, y1.round() as i32);
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut i = 0;
        loop {
            if dash <= 0 || ((i + off).rem_euclid(dash)) * 2 < dash {
                self.set(x0, y0, c);
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
            i += 1;
        }
    }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u8) {
        self.line_d(x0, y0, x1, y1, c, 0, 0);
    }
    pub fn t(&mut self, x: f32, y: f32, s: impl Into<String>, f: F, c: u8, al: Al) {
        self.texts.push(Txt { x, y, s: s.into(), f, c, al });
    }
    /// drop texts and lines under a rectangle (something is drawn over them)
    pub fn cover(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (x0, y0, x1, y1) = (x as f32, y as f32 - 6.0, (x + w) as f32, (y + h) as f32);
        self.texts.retain(|t| {
            let tw = tw(&t.s, t.f) as f32;
            let (a, b) = match t.al {
                Al::L => (t.x, t.x + tw),
                Al::C => (t.x - tw / 2.0, t.x + tw / 2.0),
                Al::R => (t.x - tw, t.x),
            };
            !(b >= x0 && a <= x1 && t.y >= y0 && t.y <= y1)
        });
        self.lines.retain(|l| !(l.a[0] >= x0 && l.a[0] <= x1 && l.a[1] >= y0 && l.a[1] <= y1));
    }
    pub fn ln(&mut self, a: [f32; 2], b: [f32; 2], c: u8, w: f32) {
        self.lines.push(Ln { a, b, c, w });
    }
}
