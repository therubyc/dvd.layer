//! Runs the stacks. Each stack is a column of layers played bottom to top;
//! how the three stacks connect is the ROUTE (parallel, serial, a ring with
//! feedback, one frequency band each, or switching on the beat). A DISC is
//! special: whatever sits above it in its stack is inside its echo loop.
//! Interference works on the audio: one layer's output rings, ANDs, XORs or
//! bends the read position of another; FOLLOW still bends a value by
//! loudness. Control values (mods, morph, A/B, fill) are worked out every 32
//! samples.

use crate::fx::{Ctx, Proc};
use crate::head::Head;
use crate::link::LinkSt;
use crate::filter::Filt;
use crate::spiral::Spiral;
use crate::state::{free_ms, hash, is_val, spin_idx, LType, SPINB, Snap, DICE_DIVB, LFO_DIVB, MAX_LAYERS, MAX_LINKS, MPN, PER_STACK, STACKS, STEP_DIVB, dice_idx, lfo_idx, step_idx};
use std::f64::consts::TAU;

pub const BLOCK: usize = 32;
/// columns of the process view (one bar)
pub const WAVE: usize = 432;

pub struct Engine {
    pub sr: f32,
    pub procs: Vec<Proc>,
    /// which proc each snap layer uses
    map: [usize; MAX_LAYERS],
    pub snap: Snap,
    stacks: [[usize; PER_STACK]; STACKS],
    slen: [usize; STACKS],
    es: [[f32; 6]; MAX_LAYERS],
    ed: [[f32; 6]; MAX_LAYERS],
    pub eff: [[f32; 6]; MAX_LAYERS],
    pub lvl: [f32; MAX_LAYERS],
    pub modv: [f32; 5],
    follow: f32,
    pub ab: usize,
    abx: f32,
    bar: i64,
    fill_from: f64,
    fill_to: f64,
    last_tick: u32,
    pub filling: bool,
    pub step_i: usize,
    cnt: usize,
    pub t: f64,
    // process view of the selected layer
    sel: usize,
    pub wave_in: [f32; WAVE],
    pub wave_out: [f32; WAVE],
    pk: [f32; 2],
    col: usize,
    rec_in: [f32; 2],
    rec_out: [f32; 2],
    dc: [f32; 2],
    /// one laser head per proc
    heads: Vec<Head>,
    /// the last output of every layer (what links read)
    last: [[f32; 2]; MAX_LAYERS],
    /// audio links into each layer: (source layer, op, link)
    inl: [[(usize, u8, usize); MAX_LINKS]; MAX_LAYERS],
    nin: [usize; MAX_LAYERS],
    la: [f32; MAX_LINKS],
    las: [f32; MAX_LINKS],
    pub crack: f32,
    /// morph position (pad or loop) and how CRAZY it is
    pub mpos: [f32; 2],
    crazy: f32,
    // routing
    ring: Vec<[f32; 2]>,
    rw: usize,
    ring_lp: [f32; 2],
    ring_guard: crate::guard::Guard,
    band: [[f32; 2]; 2],
    swg: [f32; STACKS],
    pub sw_on: usize,
    lst: Vec<LinkSt>,
    spb: f32,
    /// THE DISC (0.2): the delay after the layers
    pub disc: Box<Spiral>,
    /// the spirals of DISC layers, per proc (made when first needed)
    pub spirals: Vec<Option<Box<Spiral>>>,
    /// THE FILTER (0.3): PRE, POST and one per disc for LOOP
    pub filt_pre: Box<Filt>,
    pub filt_post: Box<Filt>,
    pub filt_loop: Vec<Box<Filt>>,
    /// the filter's six values this sample (FREQ from the host)
    fe: [f32; 6],
    /// is there a disc for LOOP to sit in
    has_disc: bool,
    /// LAYER MIX (0.5.1), smoothed, per proc
    mixs: [f32; MAX_LAYERS],
}

pub struct Frame {
    pub beat: f64,
    pub spb: f64,
    pub depth: f32,
    pub resp_b: bool,
    pub fill_hold: bool,
    pub mx: f32,
    pub my: f32,
    /// FILTER FREQ (host parameter)
    pub ff: f32,
}

impl Engine {
    pub fn new(sr: f32) -> Self {
        Engine {
            sr,
            procs: (0..MAX_LAYERS).map(|_| Proc::new(sr)).collect(),
            map: [usize::MAX; MAX_LAYERS],
            snap: Snap::default(),
            stacks: [[0; PER_STACK]; STACKS],
            slen: [0; STACKS],
            es: [[0.5; 6]; MAX_LAYERS],
            ed: [[0.0; 6]; MAX_LAYERS],
            eff: [[0.5; 6]; MAX_LAYERS],
            lvl: [0.0; MAX_LAYERS],
            modv: [0.0; 5],
            follow: 0.0,
            ab: 0,
            abx: 0.0,
            bar: i64::MIN,
            fill_from: -1.0,
            fill_to: -1.0,
            last_tick: 0,
            filling: false,
            step_i: 0,
            cnt: 0,
            t: 0.0,
            sel: usize::MAX,
            wave_in: [0.0; WAVE],
            wave_out: [0.0; WAVE],
            pk: [0.0; 2],
            col: 0,
            rec_in: [0.0; 2],
            rec_out: [0.0; 2],
            dc: [0.0; 2],
            heads: (0..MAX_LAYERS).map(|_| Head::new()).collect(),
            last: [[0.0; 2]; MAX_LAYERS],
            inl: [[(0, 0, 0); MAX_LINKS]; MAX_LAYERS],
            nin: [0; MAX_LAYERS],
            la: [0.0; MAX_LINKS],
            las: [0.0; MAX_LINKS],
            crack: 0.0,
            mpos: [0.5; 2],
            crazy: 0.0,
            ring: vec![[0.0; 2]; 1 << 17],
            rw: 0,
            ring_lp: [0.0; 2],
            ring_guard: crate::guard::Guard::new(sr),
            band: [[0.0; 2]; 2],
            swg: [1.0; STACKS],
            sw_on: 0,
            lst: (0..MAX_LINKS).map(|_| LinkSt::new(sr)).collect(),
            spb: sr * 0.5,
            disc: Box::new(Spiral::new(sr)),
            spirals: (0..MAX_LAYERS).map(|_| None).collect(),
            filt_pre: Box::new(Filt::new(sr, 101)),
            filt_post: Box::new(Filt::new(sr, 102)),
            filt_loop: (0..MAX_LAYERS).map(|p| Box::new(Filt::new(sr, 200 + p as i64))).collect(),
            fe: [0.5; 6],
            has_disc: false,
            mixs: [1.0; MAX_LAYERS],
        }
    }

    /// take a new copy of the disc (called when the editor changed something)
    pub fn load(&mut self, s: &Snap) {
        let first = self.snap.ver == 0;
        self.snap = *s;
        self.last_tick = if first { s.fill_tick } else { self.last_tick };
        if s.fill_tick != self.last_tick {
            self.last_tick = s.fill_tick;
            self.fill_from = f64::NAN; // start on the next control tick
        }
        // keep each layer on the proc it had; new layers get a free one
        let mut used = [false; MAX_LAYERS];
        let mut map = [usize::MAX; MAX_LAYERS];
        let old_map = self.map;
        let (old_es, old_lvl) = (self.es, self.lvl);
        let mut es = [[0.5f32; 6]; MAX_LAYERS];
        let mut lvl = [0.0f32; MAX_LAYERS];
        for i in 0..s.n {
            let l = &s.layers[i];
            if let Some(p) = self.procs.iter().position(|p| p.id == l.id && p.ty == l.ty) {
                if !used[p] {
                    map[i] = p;
                    used[p] = true;
                    if let Some(old) = old_map.iter().position(|&q| q == p) {
                        es[i] = old_es[old];
                        lvl[i] = old_lvl[old];
                    } else {
                        es[i] = l.p[self.ab];
                    }
                }
            }
        }
        for i in 0..s.n {
            if map[i] != usize::MAX {
                continue;
            }
            let l = &s.layers[i];
            // a proc that still holds this id (type changed) or one nobody uses
            let p = self
                .procs
                .iter()
                .enumerate()
                .position(|(k, p)| !used[k] && p.id == l.id)
                .or_else(|| (0..MAX_LAYERS).find(|&k| !used[k] && !(0..s.n).any(|j| s.layers[j].id == self.procs[k].id)))
                .or_else(|| (0..MAX_LAYERS).find(|&k| !used[k]))
                .unwrap_or(0);
            self.procs[p].reset(l.ty, l.id, l.seed);
            self.mixs[p] = l.mix;
            self.heads[p].reset();
            if let Some(sp) = self.spirals[p].as_mut() {
                sp.reset();
            }
            used[p] = true;
            map[i] = p;
            es[i] = l.p[self.ab];
        }
        self.es = es;
        self.lvl = lvl;
        self.map = map;
        self.slen = [0; STACKS];
        for i in 0..s.n {
            let st = (s.layers[i].stack as usize).min(STACKS - 1);
            if self.slen[st] < PER_STACK {
                self.stacks[st][self.slen[st]] = i;
                self.slen[st] += 1;
            }
        }
        self.has_disc = s.layers[..s.n].iter().any(|l| l.ty == LType::Disc);
        for i in 0..s.n {
            let l = &s.layers[i];
            let p = self.map[i];
            if l.ty == LType::Disc && l.dk.on && p < MAX_LAYERS && self.spirals[p].is_none() {
                self.spirals[p] = Some(Box::new(Spiral::new(self.sr)));
            }
        }
        self.sel = s.idx(s.sel).unwrap_or(usize::MAX);
        // audio links, per target layer
        self.nin = [0; MAX_LAYERS];
        for (k, c) in s.links[..s.nl].iter().enumerate() {
            if is_val(c.op) {
                continue;
            }
            let (Some(si), Some(di)) = (s.idx(c.src), s.idx(c.dst)) else { continue };
            if self.nin[di] < MAX_LINKS {
                self.inl[di][self.nin[di]] = (si, c.op, k);
                self.nin[di] += 1;
            }
        }
        self.ed = [[0.0; 6]; MAX_LAYERS];
        self.cnt = 0;
    }

    pub fn lfo_v(shape: u8, ph: f64) -> f32 {
        let ph = ph.rem_euclid(1.0) as f32;
        match shape {
            0 => (ph * std::f32::consts::TAU).sin(),
            1 => 4.0 * (ph - 0.5).abs() - 1.0,
            2 => 2.0 * ph - 1.0,
            3 => {
                if ph < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            _ => 1.0 - 2.0 * ph,
        }
    }

    fn control(&mut self, f: &Frame, beat: f64) {
        let s = &self.snap;
        let ms = &s.ms;
        self.modv[0] = Self::lfo_v(ms.lfo[0].shape, beat / LFO_DIVB[lfo_idx(ms.lfo[0].rate)] + ms.lfo[0].phase as f64);
        self.modv[1] = Self::lfo_v(ms.lfo[1].shape, beat / LFO_DIVB[lfo_idx(ms.lfo[1].rate)] + ms.lfo[1].phase as f64);
        self.step_i = ((beat / STEP_DIVB[step_idx(ms.step_rate)]).floor() as i64).rem_euclid(ms.step_len.clamp(1, 16) as i64) as usize;
        self.modv[2] = ms.steps[self.step_i];
        self.modv[3] = ((self.follow * (1.0 + ms.follow * 8.0)).min(1.0)) * 2.0 - 1.0;
        let dn = (beat / DICE_DIVB[dice_idx(ms.dice_rate)]).floor() as i64;
        let dt = hash(dn, 3, ms.dice_seed as i64) * 2.0 - 1.0;
        let k = (1.0 - ms.dice_glide.clamp(0.0, 1.0)).powi(3).max(0.003);
        self.modv[4] += (dt - self.modv[4]) * k;

        // bars: call / response and fills
        let bar = (beat / 4.0).floor() as i64;
        if bar != self.bar {
            self.bar = bar;
            if s.fill_every > 0 {
                let fe = s.fill_every as i64;
                if bar.rem_euclid(fe) == fe - 1 {
                    self.fill_from = bar as f64 * 4.0 + 2.0;
                    self.fill_to = bar as f64 * 4.0 + 4.0;
                }
            }
        }
        if self.fill_from.is_nan() {
            self.fill_from = beat;
            self.fill_to = beat + 2.0;
        }
        self.filling = f.fill_hold || (beat >= self.fill_from && beat < self.fill_to);
        self.ab = if s.pat_on {
            let mut cells = [0u8; 8];
            let mut n = 0;
            for &c in s.pat.iter() {
                if c != 0 {
                    cells[n] = c;
                    n += 1;
                }
            }
            if n == 0 {
                0
            } else {
                (cells[bar.rem_euclid(n as i64) as usize] == 2) as usize
            }
        } else {
            f.resp_b as usize
        };
        let target = self.ab as f32;
        self.abx += (target - self.abx) * (BLOCK as f32 / (0.03 * self.sr)).min(1.0);
        if (self.abx - target).abs() < 0.002 {
            self.abx = target;
        }

        // morph: the pad (or its loop) pulls every value towards four corners
        let (mx, my) = if s.mbars > 0 {
            // the path is stored per 1/32 of a 4 bar cycle (a 2 bar loop twice)
            let pos = beat * 8.0;
            let fr = pos.rem_euclid(1.0) as f32;
            let c0 = (pos.floor() as i64).rem_euclid(MPN as i64) as usize;
            let (p0, p1) = (s.mpath[c0], s.mpath[(c0 + 1) % MPN]);
            (p0[0] + (p1[0] - p0[0]) * fr, p0[1] + (p1[1] - p0[1]) * fr)
        } else {
            (f.mx, f.my)
        };
        self.mpos = [mx, my];
        let (ux, uy) = (2.0 * mx - 1.0, 2.0 * my - 1.0);
        let pres = (ux * ux + uy * uy).sqrt().min(1.0);
        // corners: 0 top left, 1 top right, 2 bottom left, 3 bottom right (CRAZY)
        let wk = [(1.0 - mx) * (1.0 - my), mx * (1.0 - my), (1.0 - mx) * my, mx * my];
        self.crazy = pres * wk[3];

        let fill = self.filling;
        let d = if fill { 1.3 } else { f.depth * 1.3 } * (1.0 + self.crazy);
        let modk = if fill { 1.6 } else { 1.0 } * (f.depth * 1.8) * (1.0 + self.crazy);
        // the audio links: how hard each one hits
        for (k, c) in s.links[..s.nl].iter().enumerate() {
            self.la[k] = (c.amt * (0.3 + f.depth * 0.9) * if fill { 1.4 } else { 1.0 } * (1.0 + self.crazy)).min(1.0);
        }
        self.crack = if s.nocrack { 0.0 } else { ((f.depth - 0.7) / 0.3).clamp(0.0, 1.0) };
        self.spb = f.spb as f32;
        let bps = self.sr / BLOCK as f32;
        for i in 0..s.n {
            let p = self.map[i];
            if p < MAX_LAYERS {
                self.heads[p].control(self.crack, f.spb as f32, s.layers[i].seed as i64 + i as i64 * 13, bps);
            }
        }
        for i in 0..s.n {
            let l = &s.layers[i];
            for j in 0..6 {
                let mut v = l.p[0][j] + (l.p[1][j] - l.p[0][j]) * self.abx;
                if pres > 0.001 {
                    let m = wk[0] * l.mc[0][j] + wk[1] * l.mc[1][j] + wk[2] * l.mc[2][j] + wk[3] * l.mc[3][j];
                    v += (m - v) * pres;
                }
                for c in &s.links[..s.nl] {
                    if c.dst != l.id || c.pi as usize != j || !is_val(c.op) {
                        continue;
                    }
                    let Some(si) = s.idx(c.src) else { continue };
                    let sv = self.lvl[si];
                    let a = c.amt * d;
                    match c.op {
                        // MULT, AND, XOR exactly as 0.1.3 did them
                        7 => v *= 1.0 + a * (2.0 * sv - 1.0),
                        8 | 9 => {
                            let (x, y) = ((v.clamp(0.0, 1.0) * 15.0).round() as u32, (sv * 15.0).round() as u32);
                            let q = if c.op == 8 { x & y } else { x ^ y } as f32 / 15.0;
                            v += (q - v) * a.min(1.0);
                        }
                        _ => v += a * (sv - 0.5),
                    }
                }
                let m = l.mods[j];
                if m.src > 0 {
                    v += m.d * self.modv[(m.src - 1) as usize] * 0.5 * modk;
                }
                if fill && l.ty == LType::Scramble && j == 1 {
                    v = 0.9;
                }
                let v = v.clamp(0.0, 1.0);
                self.eff[i][j] = v;
                // glide a quarter of the way each block (about 3 ms): steps from STEP,
                // DICE, square LFOs and interference no longer click
                self.ed[i][j] = (v - self.es[i][j]) * 0.25 / BLOCK as f32;
            }
            self.lvl[i] = self.procs[self.map[i]].level();
        }
    }

    fn mode_of(&self, i: usize) -> u8 {
        let l = &self.snap.layers[i];
        l.mode[(self.abx >= 0.5) as usize]
    }

    /// after a layer: the audio links into it, then its laser head
    #[inline]
    fn post(&mut self, i: usize, y: [f32; 2]) -> [f32; 2] {
        let mut y = y;
        let mut rt = 0.0f32;
        let mut catch = None;
        for n in 0..self.nin[i] {
            let (si, op, k) = self.inl[i][n];
            let a = self.las[k];
            if a < 0.001 {
                continue;
            }
            let sv = self.last[si];
            let ls = &mut self.lst[k];
            y = ls.run(op, y, sv, a, self.spb, &mut rt);
            if let Some(c) = ls.catch.take() {
                catch = Some(c);
            }
        }
        let p = self.map[i];
        let y = if p < MAX_LAYERS {
            let h = &mut self.heads[p];
            if let Some((len, reps)) = catch {
                h.catch(len, reps);
            }
            h.rt = rt;
            h.process(y)
        } else {
            y
        };
        self.last[i] = y;
        y
    }

    /// FILTER in LOOP: every echo of a disc goes through it again each turn
    fn loop_filter(&mut self, p: usize, x: [f32; 2], c: &Ctx) -> [f32; 2] {
        let fp = self.snap.filt;
        if fp.on && fp.pos == 1 && p < MAX_LAYERS {
            let e = self.fe;
            let y = self.filt_loop[p].process(x, &e, fp.mode, c.t);
            // in the loop the resonance would add up turn after turn: take back
            // what the peak adds, so the echoes still die away
            let g = match fp.mode {
                0 | 5 | 6 | 7 => 1.0 - 0.65 * e[1] * e[5],
                1 => 1.0 - 0.4 * e[1] * e[5],
                _ => 1.0,
            };
            [y[0] * g, y[1] * g]
        } else {
            x
        }
    }

    /// a stack from layer `k` up, `x` going in
    fn chain(&mut self, st: usize, k: usize, x: [f32; 2], c: &Ctx) -> [f32; 2] {
        let mut y = x;
        let mut k = k;
        while k < self.slen[st] {
            let i = self.stacks[st][k];
            let p = self.map[i];
            let e = self.es[i];
            let mode = self.mode_of(i);
            let input = y;
            self.procs[p].xa = self.snap.layers[i].xa;
            self.procs[p].tame = !self.snap.nocrack;
            self.procs[p].xp = self.snap.layers[i].xp;
            let mt = self.snap.layers[i].mix;
            let m = if self.mixs[p] == mt { mt } else {
                let d = mt - self.mixs[p];
                self.mixs[p] = if d.abs() < 1e-4 { mt } else { self.mixs[p] + d * 0.003 };
                self.mixs[p]
            };
            if self.snap.layers[i].ty == LType::Disc && self.snap.layers[i].dk.on && self.spirals[p].is_some() {
                // THE DISC (0.2): the spiral; everything above is inside its loop
                let l = self.snap.layers[i];
                let mut dp = l.dk;
                dp.turns = e[1];
                dp.wow = e[2];
                dp.age = e[3];
                dp.tone = e[5];
                dp.kind = mode.min(4);
                let spb = c.spb as f32;
                let turn_s = if l.sync { (SPINB[spin_idx(e[0])] * c.spb) as f32 } else { free_ms(e[0]) * 0.001 * self.sr };
                let back = self.spirals[p].as_mut().map(|sp| sp.begin(y, &dp, c.beat, spb, turn_s)).unwrap_or([0.0; 2]);
                let back = self.loop_filter(p, back, c);
                let w = self.chain(st, k + 1, back, c);
                // the layers in the loop colour the echo, they do not make it louder
                let k = 0.7f32;
                let lim = (k / crate::state::DiscP::fb(dp.turns).max(0.01)).max(1.0);
                let w = self.procs[p].guard.run(back, w, lim);
                let wet = self.spirals[p].as_mut().map(|sp| sp.end(y, w, &dp, c.beat, spb, e[4] * 2.0)).unwrap_or([0.0; 2]);
                self.procs[p].follow_out(wet);
                let wet = self.post(i, wet);
                let wet = if m == 1.0 { wet } else { [wet[0] * m, wet[1] * m] };
                let out = [y[0] + wet[0] * 0.75, y[1] + wet[1] * 0.75];
                if i == self.sel {
                    self.rec_in = input;
                    self.rec_out = out;
                }
                return out;
            }
            if self.snap.layers[i].ty == LType::Disc {
                let sync = self.snap.layers[i].sync;
                let r = self.procs[p].disc_read(&e, mode, sync, c);
                let r = self.loop_filter(p, r, c);
                let w = self.chain(st, k + 1, r, c);
                // (a project from 0.1.3 keeps its exact sound: no guard there)
                let w = if self.snap.nocrack { w } else { self.procs[p].guard.run(r, w, (0.85 / (e[1] * 1.05).max(0.01)).max(1.0)) };
                self.procs[p].disc_write(y, w, &e, mode);
                self.procs[p].follow_out(w);
                let w = self.post(i, w);
                let w = if m == 1.0 { w } else { [w[0] * m, w[1] * m] };
                let out = [y[0] + w[0] * 0.85, y[1] + w[1] * 0.85];
                if i == self.sel {
                    self.rec_in = input;
                    self.rec_out = out;
                }
                return out;
            }
            if self.snap.layers[i].ty == LType::Grab {
                self.procs[p].gp = self.snap.layers[i].gp;
            }
            y = self.procs[p].process(y, &e, mode, c);
            y = self.post(i, y);
            if m != 1.0 {
                y = [input[0] + (y[0] - input[0]) * m, input[1] + (y[1] - input[1]) * m];
            }
            if i == self.sel {
                self.rec_in = input;
                self.rec_out = y;
            }
            k += 1;
        }
        y
    }

    /// one sample through all stacks
    pub fn tick(&mut self, x: [f32; 2], f: &Frame, beat: f64) -> [f32; 2] {
        if self.cnt == 0 {
            self.control(f, beat);
        }
        self.cnt = (self.cnt + 1) % BLOCK;
        for i in 0..self.snap.n {
            for j in 0..6 {
                self.es[i][j] += self.ed[i][j];
            }
        }
        let a = x[0].abs().max(x[1].abs());
        let rel = 0.002 * 0.02f32.powf(self.snap.ms.follow_rel);
        self.follow += (a - self.follow) * if a > self.follow { 0.01 } else { rel };
        let c = Ctx { sr: self.sr, beat, spb: f.spb, t: self.t };
        self.t += 1.0 / self.sr as f64;
        for k in 0..self.snap.nl {
            self.las[k] += (self.la[k] - self.las[k]) * 0.002;
        }
        let fp = self.snap.filt;
        let tame = !self.snap.nocrack;
        self.filt_pre.tame = tame;
        self.filt_post.tame = tame;
        for f in self.filt_loop.iter_mut() { f.tame = tame; }
        self.fe = fp.p;
        self.fe[0] = f.ff;
        let x = if fp.on && fp.pos == 0 { let e = self.fe; self.filt_pre.process(x, &e, fp.mode, c.t) } else { x };
        let mut out = self.route(x, &c, f);
        let dp = self.snap.disc;
        out = self.disc.tick(out, &dp, beat, f.spb as f32);
        if fp.on && (fp.pos == 2 || (fp.pos == 1 && !self.has_disc)) {
            let e = self.fe;
            out = self.filt_post.process(out, &e, fp.mode, c.t);
        }
        // no DC leaves the disc, and nothing much above full scale
        for ch in 0..2 {
            self.dc[ch] += (out[ch] - self.dc[ch]) * (60.0 / self.sr);
            let v = out[ch] - self.dc[ch];
            out[ch] = if v.abs() < 0.9 { v } else { v.signum() * (0.9 + ((v.abs() - 0.9) / 0.5).tanh() * 0.5) };
        }
        // the process view: peaks of the selected layer's input and output over one bar
        if self.sel < MAX_LAYERS {
            let col = (((beat / 4.0).rem_euclid(1.0)) * WAVE as f64) as usize % WAVE;
            if col != self.col {
                self.wave_in[self.col] = self.pk[0];
                self.wave_out[self.col] = self.pk[1];
                self.pk = [0.0; 2];
                self.col = col;
            }
            self.pk[0] = self.pk[0].max(self.rec_in[0].abs().max(self.rec_in[1].abs()));
            self.pk[1] = self.pk[1].max(self.rec_out[0].abs().max(self.rec_out[1].abs()));
        }
        out
    }

    /// the three stacks, wired by the ROUTE
    fn route(&mut self, x: [f32; 2], c: &Ctx, f: &Frame) -> [f32; 2] {
        let mut on = [0usize; STACKS];
        let mut n = 0;
        for st in 0..STACKS {
            if self.slen[st] > 0 {
                on[n] = st;
                n += 1;
            }
        }
        if n == 0 {
            return x;
        }
        match self.snap.route {
            // SERIAL: 1 → 2 → 3. RING: the same, and the end feeds the start an 1/8 later
            1 | 2 => {
                let ring = self.snap.route == 2;
                let mut y = x;
                if ring {
                    let back = ((f.spb * 0.5) as usize).clamp(64, self.ring.len() - 2);
                    let r = self.ring[(self.rw + self.ring.len() - back) % self.ring.len()];
                    for ch in 0..2 {
                        self.ring_lp[ch] += (r[ch] - self.ring_lp[ch]) * 0.35;
                        y[ch] += (self.ring_lp[ch] * 0.6).tanh();
                    }
                }
                let yin = y;
                for &st in &on[..n] {
                    y = self.chain(st, 0, y, c);
                }
                if ring {
                    // what goes round again may not be louder than what went in
                    // (the discs in the stacks used to stack up their echoes here)
                    let g = self.ring_guard.run(yin, y, 0.8);
                    self.rw = (self.rw + 1) % self.ring.len();
                    self.ring[self.rw] = g;
                }
                y
            }
            // BANDS: stack 1 gets the lows, 2 the mids, 3 the highs
            3 => {
                let mut bands = [[0.0f32; 2]; 3];
                for ch in 0..2 {
                    self.band[0][ch] += (x[ch] - self.band[0][ch]) * (std::f32::consts::TAU * 250.0 / self.sr).min(1.0);
                    self.band[1][ch] += (x[ch] - self.band[1][ch]) * (std::f32::consts::TAU * 2500.0 / self.sr).min(1.0);
                    let lo = self.band[0][ch];
                    let hi = x[ch] - self.band[1][ch];
                    bands[0][ch] = lo;
                    bands[1][ch] = x[ch] - lo - hi;
                    bands[2][ch] = hi;
                }
                let mut acc = [0.0; 2];
                for (st, b) in bands.iter().enumerate() {
                    let y = if self.slen[st] > 0 { self.chain(st, 0, *b, c) } else { *b };
                    acc[0] += y[0];
                    acc[1] += y[1];
                }
                acc
            }
            // SWITCH: the input goes to one stack per beat, the tails ring on
            4 => {
                let k = on[((c.beat.floor() as i64).rem_euclid(n as i64)) as usize];
                self.sw_on = k;
                let step = 1.0 / (0.006 * self.sr);
                let mut acc = [0.0; 2];
                for &st in &on[..n] {
                    let tg = if st == k { 1.0 } else { 0.0 };
                    self.swg[st] += (tg - self.swg[st]).clamp(-step, step);
                    let g = self.swg[st];
                    let y = self.chain(st, 0, [x[0] * g, x[1] * g], c);
                    acc[0] += y[0];
                    acc[1] += y[1];
                }
                acc
            }
            // PARALLEL: every stack gets the input, the outputs are averaged
            _ => {
                let mut acc = [0.0; 2];
                for &st in &on[..n] {
                    let y = self.chain(st, 0, x, c);
                    acc[0] += y[0];
                    acc[1] += y[1];
                }
                [acc[0] / n as f32, acc[1] / n as f32]
            }
        }
    }

    /// how much each layer's disc is hurt right now (crack events)
    pub fn hurt(&self, i: usize) -> f32 {
        self.map.get(i).and_then(|&p| self.heads.get(p)).map(|h| h.hurt).unwrap_or(0.0)
    }

    pub fn phase_of(&self, beat: f64) -> f64 {
        (beat / 4.0).rem_euclid(1.0) * TAU
    }

    /// the spiral the window shows: the selected layer's, or the first one
    pub fn vis_spiral(&self) -> Option<&Spiral> {
        let pick = |i: usize| {
            let l = &self.snap.layers[i];
            if l.ty == LType::Disc && l.dk.on {
                self.map.get(i).and_then(|&p| self.spirals.get(p)).and_then(|o| o.as_deref())
            } else {
                None
            }
        };
        if self.sel < self.snap.n {
            if let Some(s) = pick(self.sel) {
                return Some(s);
            }
        }
        (0..self.snap.n).find_map(pick)
    }

    /// the proc a snap layer plays on
    pub fn proc_of(&self, i: usize) -> Option<&Proc> {
        self.map.get(i).and_then(|&p| self.procs.get(p))
    }
}
