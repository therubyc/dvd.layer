//! HOST PARAMETERS (0.4.2): every value you can turn in the window is also a
//! host parameter, so Ableton (or any host) can MIDI map and automate it.
//!
//! The layers come and go, so the parameters are fixed SLOTS: stack 1..3,
//! position 1..4 (bottom to top), and whatever layer sits there. "1-2 Knob 4"
//! is the fourth value of the second layer in stack 1: FEEDBACK on a DISC,
//! FEEDBACK on a SMEAR, DIR on a LOOP, ... A knob always edits the side that
//! plays right now (A or B), like the window does.
//!
//! The State stays the truth (old projects load exactly as before). A host
//! parameter only acts when it MOVES: the audio thread sees the new value
//! and writes it into the engine and the State. The other way round the
//! window tells the host whenever you turn something, so Ableton's
//! "Configure" and MIDI learn pick up the value you touched.

use crate::state::{FiltP, Layer, Link, Mods, Snap, State, FILLS, LASER_KINDS, LFO_DIVS, LRS, MAX_LINKS, PER_STACK, ROUTES, SHAPES, STACKS, STEP_DIVS, DICE_DIVS};
use crate::filter::{FILT_MODES, FILT_POS};
use nih_plug::prelude::*;
use std::sync::Arc;

pub const NSLOT: usize = STACKS * PER_STACK;
const FILT_P: [&str; 6] = ["Freq", "Res", "Depth", "Drift", "Drive", "Mix"];

/// what one host parameter moves
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum T {
    // per slot
    Knob(u8),
    Mode,
    ModDepth(u8),
    Swing,
    Feel,
    Stereo,
    LaserPos(u8),
    LaserKind(u8),
    LaserLevel(u8),
    LaserAmount(u8),
    /// 0.5: the ADVANCED extras (PATTERN, NOTES, OWN CURVE, SHAPE, ...)
    Extra(u8),
    Mix,
    // global
    FiltOn,
    FiltPos,
    FiltMode,
    FiltP(u8),
    Route,
    FillEvery,
    PatOn,
    LfoRate(u8),
    LfoShape(u8),
    LfoPhase(u8),
    StepRate,
    StepLen,
    Follow,
    FollowRel,
    DiceRate,
    DiceGlide,
    LinkAmt(u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Desc {
    /// 0..NSLOT, or GLOBAL
    pub slot: u8,
    pub t: T,
}
pub const GLOBAL: u8 = 255;

pub enum Hp {
    F(FloatParam),
    I(IntParam),
    B(BoolParam),
}

impl Hp {
    pub fn plain(&self) -> f32 {
        match self {
            Hp::F(p) => p.value(),
            Hp::I(p) => p.value() as f32,
            Hp::B(p) => p.value() as u8 as f32,
        }
    }
    fn ptr(&self) -> ParamPtr {
        match self {
            Hp::F(p) => p.as_ptr(),
            Hp::I(p) => p.as_ptr(),
            Hp::B(p) => p.as_ptr(),
        }
    }
    pub fn begin(&self, s: &ParamSetter) {
        match self {
            Hp::F(p) => s.begin_set_parameter(p),
            Hp::I(p) => s.begin_set_parameter(p),
            Hp::B(p) => s.begin_set_parameter(p),
        }
    }
    pub fn set(&self, s: &ParamSetter, v: f32) {
        match self {
            Hp::F(p) => s.set_parameter(p, v),
            Hp::I(p) => s.set_parameter(p, v.round() as i32),
            Hp::B(p) => s.set_parameter(p, v >= 0.5),
        }
    }
    pub fn end(&self, s: &ParamSetter) {
        match self {
            Hp::F(p) => s.end_set_parameter(p),
            Hp::I(p) => s.end_set_parameter(p),
            Hp::B(p) => s.end_set_parameter(p),
        }
    }
}

pub struct HostParams {
    pub ps: Vec<Hp>,
    pub ds: Vec<Desc>,
    ids: Vec<String>,
    groups: Vec<String>,
}

fn unit(name: String, def: f32) -> FloatParam {
    FloatParam::new(name, def, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
        .with_unit("%")
}

fn list(name: String, def: i32, names: &'static [&'static str]) -> IntParam {
    IntParam::new(name, def, IntRange::Linear { min: 0, max: names.len() as i32 - 1 })
        .with_value_to_string(Arc::new(move |v| names.get(v.max(0) as usize).copied().unwrap_or("?").to_string()))
        .with_string_to_value(Arc::new(move |t| {
            let t = t.trim();
            names.iter().position(|n| n.eq_ignore_ascii_case(t)).map(|i| i as i32)
        }))
}

fn num(t: &str) -> Option<f32> {
    t.trim().trim_end_matches('%').trim().parse::<f32>().ok()
}

impl Default for HostParams {
    fn default() -> Self {
        let mut h = HostParams { ps: Vec::new(), ds: Vec::new(), ids: Vec::new(), groups: Vec::new() };
        let mut add = |slot: u8, t: T, id: String, group: String, p: Hp| {
            h.ds.push(Desc { slot, t });
            h.ids.push(id);
            h.groups.push(group);
            h.ps.push(p);
        };
        for slot in 0..NSLOT as u8 {
            let (st, k) = (slot / PER_STACK as u8 + 1, slot % PER_STACK as u8 + 1);
            let n = format!("{st}-{k}");
            let id = format!("s{st}{k}");
            let g = format!("Stack {st} Layer {k}");
            for j in 0..6u8 {
                add(slot, T::Knob(j), format!("{id}k{j}"), g.clone(), Hp::F(unit(format!("{n} Knob {}", j + 1), 0.5)));
            }
            add(slot, T::Mode, format!("{id}mode"), g.clone(), Hp::I(IntParam::new(format!("{n} Mode"), 0, IntRange::Linear { min: 0, max: 7 }).with_value_to_string(Arc::new(|v| format!("{}", v + 1))).with_string_to_value(Arc::new(|t| num(t).map(|v| v.round() as i32 - 1)))));
            for j in 0..6u8 {
                add(
                    slot,
                    T::ModDepth(j),
                    format!("{id}m{j}"),
                    g.clone(),
                    Hp::F(FloatParam::new(format!("{n} Mod {}", j + 1), 0.0, FloatRange::Linear { min: -1.0, max: 1.0 }).with_value_to_string(Arc::new(|v| format!("{:+.0}", (v * 100.0).round() + 0.0))).with_string_to_value(Arc::new(|t| num(t).map(|v| v / 100.0)))),
                );
            }
            add(slot, T::Swing, format!("{id}swing"), g.clone(), Hp::F(unit(format!("{n} Disc Swing"), 0.0)));
            add(slot, T::Feel, format!("{id}feel"), g.clone(), Hp::F(FloatParam::new(format!("{n} Disc Feel"), 0.5, FloatRange::Linear { min: 0.0, max: 1.0 }).with_value_to_string(Arc::new(|v| format!("{:+.0}", ((v - 0.5) * 200.0).round() + 0.0))).with_string_to_value(Arc::new(|t| num(t).map(|v| v / 200.0 + 0.5)))));
            add(slot, T::Stereo, format!("{id}lr"), g.clone(), Hp::I(list(format!("{n} Disc Stereo"), 0, &LRS)));
            for l in 0..3u8 {
                let ln = format!("{n} Laser {}", l + 1);
                add(slot, T::LaserPos(l), format!("{id}l{l}pos"), g.clone(), Hp::I(IntParam::new(format!("{ln} Pos"), 16, IntRange::Linear { min: 1, max: 16 }).with_unit("/16")));
                add(slot, T::LaserKind(l), format!("{id}l{l}kind"), g.clone(), Hp::I(list(format!("{ln} Kind"), 0, &LASER_KINDS)));
                add(slot, T::LaserLevel(l), format!("{id}l{l}lvl"), g.clone(), Hp::F(unit(format!("{ln} Level"), 0.5)));
                add(slot, T::LaserAmount(l), format!("{id}l{l}amt"), g.clone(), Hp::F(unit(format!("{ln} Amount"), 0.5)));
            }
        }
        let g = || "Global".to_string();
        add(GLOBAL, T::FiltOn, "gfon".into(), g(), Hp::B(BoolParam::new("Filter On", false)));
        add(GLOBAL, T::FiltPos, "gfpos".into(), g(), Hp::I(list("Filter Position".into(), 1, &FILT_POS)));
        add(GLOBAL, T::FiltMode, "gfmode".into(), g(), Hp::I(list("Filter Mode".into(), 5, &FILT_MODES)));
        // FREQ is the old "Filter Freq" parameter
        for j in 1..6u8 {
            add(GLOBAL, T::FiltP(j), format!("gfp{j}"), g(), Hp::F(unit(format!("Filter {}", FILT_P[j as usize]), 0.5)));
        }
        add(GLOBAL, T::Route, "groute".into(), g(), Hp::I(list("Route".into(), 0, &ROUTES)));
        add(GLOBAL, T::FillEvery, "gfille".into(), g(), Hp::I(IntParam::new("Fill Every", 0, IntRange::Linear { min: 0, max: FILLS.len() as i32 - 1 }).with_value_to_string(Arc::new(|v| match FILLS.get(v.max(0) as usize) { Some(0) | None => "OFF".into(), Some(b) => format!("{b} BAR") })).with_string_to_value(Arc::new(|t| {
            let t = t.trim().to_ascii_uppercase();
            if t == "OFF" { return Some(0); }
            let b: u8 = t.trim_end_matches("BAR").trim().parse().ok()?;
            FILLS.iter().position(|&f| f == b).map(|i| i as i32)
        }))));
        add(GLOBAL, T::PatOn, "gpat".into(), g(), Hp::B(BoolParam::new("A/B Pattern", false)));
        for k in 0..2u8 {
            let n = format!("LFO{}", k + 1);
            add(GLOBAL, T::LfoRate(k), format!("glfo{k}r"), g(), Hp::I(list(format!("{n} Rate"), 4, &LFO_DIVS)));
            add(GLOBAL, T::LfoShape(k), format!("glfo{k}s"), g(), Hp::I(list(format!("{n} Shape"), 0, &SHAPES)));
            add(GLOBAL, T::LfoPhase(k), format!("glfo{k}p"), g(), Hp::F(unit(format!("{n} Phase"), 0.0)));
        }
        add(GLOBAL, T::StepRate, "gstepr".into(), g(), Hp::I(list("Step Rate".into(), 2, &STEP_DIVS)));
        add(GLOBAL, T::StepLen, "gstepl".into(), g(), Hp::I(IntParam::new("Step Length", 16, IntRange::Linear { min: 1, max: 16 })));
        add(GLOBAL, T::Follow, "gfol".into(), g(), Hp::F(unit("Follow Gain".into(), 0.5)));
        add(GLOBAL, T::FollowRel, "gfolr".into(), g(), Hp::F(unit("Follow Release".into(), 0.5)));
        add(GLOBAL, T::DiceRate, "gdicer".into(), g(), Hp::I(list("Dice Rate".into(), 3, &DICE_DIVS)));
        add(GLOBAL, T::DiceGlide, "gdiceg".into(), g(), Hp::F(unit("Dice Glide".into(), 0.0)));
        for k in 0..MAX_LINKS as u8 {
            add(GLOBAL, T::LinkAmt(k), format!("glink{k}"), g(), Hp::F(FloatParam::new(format!("Interference {} Amount", k + 1), 0.5, FloatRange::Linear { min: 0.05, max: 1.0 }).with_value_to_string(formatters::v2s_f32_percentage(0)).with_string_to_value(formatters::s2v_f32_percentage()).with_unit("%")));
        }
        // 0.5: the ADVANCED extras, after everything older so nothing moves
        for slot in 0..NSLOT as u8 {
            let (st, k) = (slot / PER_STACK as u8 + 1, slot % PER_STACK as u8 + 1);
            for j in 0..4u8 {
                add(slot, T::Extra(j), format!("s{st}{k}x{j}"), format!("Stack {st} Layer {k}"), Hp::F(unit(format!("{st}-{k} Extra {}", j + 1), 0.0)));
            }
        }
        // 0.5.1: LAYER MIX per slot
        for slot in 0..NSLOT as u8 {
            let (st, k) = (slot / PER_STACK as u8 + 1, slot % PER_STACK as u8 + 1);
            add(slot, T::Mix, format!("s{st}{k}mix"), format!("Stack {st} Layer {k}"), Hp::F(unit(format!("{st}-{k} Mix"), 1.0)));
        }
        h
    }
}

unsafe impl Params for HostParams {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        self.ps.iter().zip(&self.ids).zip(&self.groups).map(|((p, id), g)| (id.clone(), p.ptr(), g.clone())).collect()
    }
}

/// the parts of the State (or the audio thread's copy) host parameters reach
pub trait Doc {
    fn parts(&mut self) -> (&mut [Layer], &mut [Link], &mut FiltP, &mut Mods, &mut u8, &mut u8, &mut bool);
}

impl Doc for State {
    fn parts(&mut self) -> (&mut [Layer], &mut [Link], &mut FiltP, &mut Mods, &mut u8, &mut u8, &mut bool) {
        (&mut self.layers, &mut self.links, &mut self.filt, &mut self.ms, &mut self.route, &mut self.fill_every, &mut self.pat_on)
    }
}

impl Doc for Snap {
    fn parts(&mut self) -> (&mut [Layer], &mut [Link], &mut FiltP, &mut Mods, &mut u8, &mut u8, &mut bool) {
        let (n, nl) = (self.n, self.nl);
        (&mut self.layers[..n], &mut self.links[..nl], &mut self.filt, &mut self.ms, &mut self.route, &mut self.fill_every, &mut self.pat_on)
    }
}

/// which layer sits in a slot: the k-th layer of a stack, as the engine stacks them
pub fn slot_idx(layers: &[Layer], slot: u8) -> Option<usize> {
    let (st, k) = (slot as usize / PER_STACK, slot as usize % PER_STACK);
    layers.iter().enumerate().filter(|(_, l)| (l.stack as usize).min(STACKS - 1) == st).map(|(i, _)| i).nth(k)
}

pub fn slot_id(d: &mut impl Doc, slot: u8) -> Option<u32> {
    let (ls, ..) = d.parts();
    slot_idx(ls, slot).map(|i| ls[i].id)
}

fn idx(v: f32, n: usize) -> f32 {
    (v.clamp(0.0, 1.0) * (n - 1) as f32).round()
}

/// the value a host parameter shows for the State (None: nothing in that slot)
pub fn get(doc: &mut impl Doc, d: &Desc, ab: usize) -> Option<f32> {
    let (ls, links, filt, ms, route, fe, pat) = doc.parts();
    if d.slot != GLOBAL {
        let l = &ls[slot_idx(ls, d.slot)?];
        return Some(match d.t {
            T::Knob(j) => l.p[ab][j as usize],
            T::Mode => l.mode[ab] as f32,
            T::ModDepth(j) => l.mods[j as usize].d,
            T::Swing => l.dk.swing,
            T::Feel => l.dk.feel,
            T::Stereo => l.dk.lr as f32,
            T::LaserPos(k) => l.dk.las[k as usize].pos as f32,
            T::LaserKind(k) => l.dk.las[k as usize].kind as f32,
            T::LaserLevel(k) => l.dk.las[k as usize].lvl,
            T::LaserAmount(k) => l.dk.las[k as usize].amt,
            T::Extra(j) => l.xa[j as usize],
            T::Mix => l.mix,
            _ => return None,
        });
    }
    Some(match d.t {
        T::FiltOn => filt.on as u8 as f32,
        T::FiltPos => filt.pos as f32,
        T::FiltMode => filt.mode as f32,
        T::FiltP(j) => filt.p[j as usize],
        T::Route => *route as f32,
        T::FillEvery => FILLS.iter().position(|&f| f == *fe).unwrap_or(0) as f32,
        T::PatOn => *pat as u8 as f32,
        T::LfoRate(k) => idx(ms.lfo[k as usize].rate, LFO_DIVS.len()),
        T::LfoShape(k) => ms.lfo[k as usize].shape as f32,
        T::LfoPhase(k) => ms.lfo[k as usize].phase,
        T::StepRate => idx(ms.step_rate, STEP_DIVS.len()),
        T::StepLen => ms.step_len as f32,
        T::Follow => ms.follow,
        T::FollowRel => ms.follow_rel,
        T::DiceRate => idx(ms.dice_rate, DICE_DIVS.len()),
        T::DiceGlide => ms.dice_glide,
        T::LinkAmt(k) => links.get(k as usize)?.amt,
        _ => return None,
    })
}

/// a host parameter moved: write it into the State (or the audio copy).
/// Never allocates (the audio thread calls this).
pub fn set(doc: &mut impl Doc, d: &Desc, ab: usize, v: f32) {
    let (ls, links, filt, ms, route, fe, pat) = doc.parts();
    let u = v.clamp(0.0, 1.0);
    let n = v.round().max(0.0) as usize;
    if d.slot != GLOBAL {
        let Some(i) = slot_idx(ls, d.slot) else { return };
        let l = &mut ls[i];
        match d.t {
            T::Knob(j) => l.p[ab][j as usize] = u,
            T::Mode => l.mode[ab] = n.min(l.modes().len() - 1) as u8,
            T::ModDepth(j) => l.mods[j as usize].d = v.clamp(-1.0, 1.0),
            T::Swing => l.dk.swing = u,
            T::Feel => l.dk.feel = u,
            T::Stereo => l.dk.lr = n.min(LRS.len() - 1) as u8,
            T::LaserPos(k) => l.dk.las[k as usize].pos = n.clamp(1, 16) as u8,
            T::LaserKind(k) => l.dk.las[k as usize].kind = n.min(LASER_KINDS.len() - 1) as u8,
            T::LaserLevel(k) => l.dk.las[k as usize].lvl = u,
            T::LaserAmount(k) => l.dk.las[k as usize].amt = u,
            T::Extra(j) => l.xa[j as usize] = u,
            T::Mix => l.mix = u,
            _ => {}
        }
        return;
    }
    match d.t {
        T::FiltOn => filt.on = v >= 0.5,
        T::FiltPos => filt.pos = n.min(2) as u8,
        T::FiltMode => filt.mode = n.min(7) as u8,
        T::FiltP(j) => filt.p[j as usize] = u,
        T::Route => *route = n.min(ROUTES.len() - 1) as u8,
        T::FillEvery => *fe = FILLS[n.min(FILLS.len() - 1)],
        T::PatOn => *pat = v >= 0.5,
        T::LfoRate(k) => ms.lfo[k as usize].rate = n.min(LFO_DIVS.len() - 1) as f32 / (LFO_DIVS.len() - 1) as f32,
        T::LfoShape(k) => ms.lfo[k as usize].shape = n.min(SHAPES.len() - 1) as u8,
        T::LfoPhase(k) => ms.lfo[k as usize].phase = u,
        T::StepRate => ms.step_rate = n.min(STEP_DIVS.len() - 1) as f32 / (STEP_DIVS.len() - 1) as f32,
        T::StepLen => ms.step_len = n.clamp(1, 16) as u8,
        T::Follow => ms.follow = u,
        T::FollowRel => ms.follow_rel = u,
        T::DiceRate => ms.dice_rate = n.min(DICE_DIVS.len() - 1) as f32 / (DICE_DIVS.len() - 1) as f32,
        T::DiceGlide => ms.dice_glide = u,
        T::LinkAmt(k) => {
            if let Some(c) = links.get_mut(k as usize) {
                c.amt = v.clamp(0.05, 1.0);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::LType;

    #[test]
    fn ids_unique_and_round_trip() {
        let h = HostParams::default();
        let map = h.param_map();
        let mut ids: Vec<&String> = map.iter().map(|m| &m.0).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
        let mut names: Vec<String> = h.ps.iter().map(|p| unsafe { p.ptr().name().to_string() }).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n, "names unique");
        println!("{n} host parameters");

        // a SMEAR in stack 1 position 2: its FEEDBACK is "1-2 Knob 4"
        let mut s = State::default();
        let smear = s.layers.iter().filter(|l| l.stack == 0).count();
        let mut l = s.layers[0];
        l.ty = LType::Smear;
        l.stack = 0;
        l.id = 999;
        s.layers.push(l);
        let slot = smear as u8;
        let i = h.ds.iter().position(|d| d.slot == slot && d.t == T::Knob(3)).unwrap();
        assert!(map[i].0 == format!("s1{}k3", smear + 1));
        set(&mut s, &h.ds[i], 1, 0.77);
        assert_eq!(s.find(999).unwrap().p[1][3], 0.77);
        assert_eq!(get(&mut s, &h.ds[i], 1), Some(0.77));
        // every target reads back what it was given
        for (k, d) in h.ds.iter().enumerate() {
            let Some(v0) = get(&mut s, d, 0) else { continue };
            let p = &h.ps[k];
            let _ = p;
            set(&mut s, d, 0, v0);
            assert_eq!(get(&mut s, d, 0), Some(v0), "{:?}", d);
        }
    }

    #[test]
    fn engine_follows_a_host_move() {
        use crate::engine::{Engine, Frame};
        let h = HostParams::default();
        let mut s = State::default();
        for l in s.layers.iter_mut() {
            l.mods = Default::default();
        }
        s.links.clear();
        let mut snap = Snap::default();
        snap.copy_from(&s);
        let mut e = Engine::new(48000.0);
        e.load(&snap);
        let f = Frame { beat: 0.0, spb: 24000.0, depth: 0.0, resp_b: false, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.6 };
        let i = h.ds.iter().position(|d| d.slot == 0 && d.t == T::Knob(1)).unwrap();
        set(&mut e.snap, &h.ds[i], e.ab, 0.123);
        let mut b = 0.0;
        for _ in 0..4800 {
            e.tick([0.0; 2], &f, b);
            b += 1.0 / 24000.0;
        }
        let li = slot_idx(&e.snap.layers[..e.snap.n], 0).unwrap();
        assert!((e.eff[li][1] - 0.123).abs() < 1e-4, "{}", e.eff[li][1]);
    }
}
