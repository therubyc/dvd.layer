//! The window: a top bar (presets, call / response, re-burn, fill, depth),
//! the OVERVIEW with the three stacks of discs, and the selected disc opened
//! big underneath: its type and mode, the interference links, the disc
//! itself and one Fors-like panel with the process view, the six parameter
//! displays and the mod matrix.

use crate::engine::WAVE;
use crate::px::*;
use crate::state::*;
use crate::filter::{Filt, FILT_MODES, FILT_POS};
use crate::view::{self, disc, ghost, grid_bg, kind, lcol, mode_name, mod_disp, out_amp, spin, Cell, Sub};
use crate::{LayerParams, Vis};
use nih_plug::prelude::*;
use nih_plug_egui::create_egui_editor;
use nih_plug_egui::egui::{self, Align2, Color32, ColorImage, FontFamily, FontId, Pos2, Rect, Response, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[path = "adv.rs"]
mod adv;

pub const WIDTH: u32 = (LW * 2) as u32;
pub const HEIGHT: u32 = (LH * 2) as u32;

// the three canvases (grid coordinates)
const ST_X: i32 = 12;
const ST_Y: i32 = 40;
const SW: i32 = 616;
const SH: i32 = 84;
const ROW_Y: i32 = 142;
const ROW_H: i32 = 36;
const BG_Y: i32 = 182;
const TH: i32 = 75;
const SE_Y: i32 = 260;
const GH: i32 = 131;
// inside the settings panel (from the mockup)
const CX0: i32 = 4;
const CSTEP: i32 = 72;
const CW: i32 = 70;
const CNY: i32 = 64;
const CVY: i32 = 75;
const CVH: i32 = 32;
const MVX: i32 = 4;
const MVY: i32 = 13;
const MVW: i32 = 432;
const MVH: i32 = 50;
const RX: i32 = 446;
const RVX: i32 = 476;
const RVW: i32 = 36;
const ROWY: i32 = 14;
const ROWH: i32 = 18;
const CXS: [i32; 3] = [58, 208, 358];
/// BANDS: the band each stack gets (crossovers 250 Hz and 2.5 kHz)
const BAND_LAB: [&str; 3] = ["LOW  < 250 Hz", "MID  250-2.5k", "HIGH  > 2.5k"];
/// the overview canvas is narrower than the big disc: MORPH, MIX and BYPASS sit right of it
const OW: i32 = 476;
const MPX: i32 = ST_X + OW + 4;
const MPS: i32 = 72;
const VIEWS: [&str; 3] = ["SIDE", "CLOSE", "TOP"];
const HIST: usize = 90;
/// the handle column and the first destination chip
const HDX: i32 = 514;
const CHX: i32 = 524;
/// columns of the link history (one bar)
const LHN: usize = 128;
const MOD_TAGS: [&str; 5] = ["LFO1", "LFO2", "STEP", "FOLW", "DICE"];

#[derive(Clone, Copy, PartialEq)]
enum Menu {
    None,
    Preset,
    Ab,
    Disc,
}

struct Ui {
    /// host parameters in a gesture (begun, not yet ended)
    hgest: Vec<usize>,
    tex: Option<TextureHandle>,
    img: ColorImage,
    px: Px,
    rot: HashMap<u32, f32>,
    last_t: f64,
    hist: [Vec<f32>; 5],
    hot: Option<(usize, f64)>,
    menu: Menu,
    help: String,
    /// layer id, A/B set and param while dragging a parameter
    drag: Option<(u32, usize, usize)>,
    seen: Vec<u32>,
    seen_gen: u32,
    norm: f32,
    /// DEPTH, for the interference read-out
    depth: f32,
    /// what the pointer is on this frame / was on last frame (things light up
    /// together: a link, its value, a mod row and the values it moves)
    peek: Peek,
    peek_last: Peek,
    /// the mod source being dragged onto a value, and where the pointer is (grid)
    mdrag: Option<usize>,
    mdrag_at: Option<(f32, f32)>,
    /// the interference detail view is open
    inter_open: bool,
    /// per link, over one bar: source level, base value, result
    lhist: Vec<[[f32; 3]; LHN]>,
    /// mode discs: how far each one is lifted
    lift: [f32; 5],
    /// the morph pad, recorded all the time: one point per 1/32 over 4 bars
    mrec: [[f32; 2]; MPN],
    mlast: Option<usize>,
    /// the trail of the dot (pad coordinates)
    mtrail: Vec<[f32; 2]>,
    /// crack event on the selected disc
    hurt_sel: f32,
    /// the big mod view is open
    mod_open: bool,
    /// ADVANCED: the selected disc opened full size
    adv: bool,
    /// ADVANCED of the global FILTER
    fadv: bool,
    /// GRAB page: the value a drag paints
    gpaint: u8,
    /// ADVANCED pages: HOW IT WORKS (numbered steps, one hit traced through them)
    how: bool,
    /// the filter curve in the filter page, and what it was made for
    fcurve: Vec<f32>,
    fcurve_key: Vec<f32>,
    /// where the filter was the last frames (DRIFT trail)
    ftrail: Vec<f32>,
    /// what the pointer is on in the disc page (lights up on the disc), this frame / last frame
    dpeek: u8,
    dpeek_last: u8,
    drag_acc: f32,

    #[cfg(feature = "demo")]
    shot_done: bool,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Peek {
    param: Option<usize>,
    src: Option<usize>,
    link: Option<usize>,
}

pub fn create(params: Arc<LayerParams>, vis: Arc<Vis>) -> Option<Box<dyn Editor>> {
    let st = Ui {
        hgest: Vec::new(),
        tex: None,
        img: ColorImage::new([LW, LH], Color32::BLACK),
        px: Px::new(),
        rot: HashMap::new(),
        last_t: 0.0,
        hist: Default::default(),
        hot: None,
        menu: Menu::None,
        help: String::new(),
        drag: None,
        seen: vec![0; (SW * TH) as usize],
        seen_gen: 1,
        norm: 0.3,
        depth: 0.55,
        peek: Peek::default(),
        peek_last: Peek::default(),
        mdrag: None,
        mdrag_at: None,
        inter_open: false,
        lhist: Vec::new(),
        lift: [0.0; 5],
        mrec: [[0.5; 2]; MPN],
        mlast: None,
        mtrail: Vec::new(),
        hurt_sel: 0.0,
        mod_open: false,
        adv: false,
        fadv: false,
        gpaint: 1,
        how: false,
        fcurve: Vec::new(),
        fcurve_key: Vec::new(),
        ftrail: Vec::new(),
        dpeek: 0,
        dpeek_last: 0,
        drag_acc: 0.0,

        #[cfg(feature = "demo")]
        shot_done: false,
    };
    create_egui_editor(
        params.editor_state.clone(),
        st,
        |ctx, st| {
            // a new window gets a new egui context: the old texture would stay invisible
            st.tex = None;
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("inter".to_owned(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/Inter-Medium.ttf"))));
            fonts.font_data.insert("mono".to_owned(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/JetBrainsMono-Regular.ttf"))));
            fonts.families.insert(FontFamily::Name("inter".into()), vec!["inter".to_owned(), "mono".to_owned()]);
            fonts.families.insert(FontFamily::Name("mono".into()), vec!["mono".to_owned(), "inter".to_owned()]);
            fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".to_owned());
            fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".to_owned());
            ctx.set_fonts(fonts);
        },
        move |ctx, setter, st| {
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::from_rgb(0, 0, 170))).show(ctx, |ui| draw(ui, setter, &params, &vis, st));
            ctx.request_repaint();
        },
    )
}

// ------------------------------------------------------------------ helpers

fn col(c: u8) -> Color32 {
    let p = PAL[c as usize];
    Color32::from_rgb(p[0], p[1], p[2])
}

fn font(f: F) -> FontId {
    let fam = if f.mono() { "mono" } else { "inter" };
    FontId::new(f.size(), FontFamily::Name(fam.into()))
}

fn lr(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x * 2.0, y * 2.0), Vec2::new(w * 2.0, h * 2.0))
}

fn hit(ui: &egui::Ui, id: impl std::hash::Hash, x: i32, y: i32, w: i32, h: i32) -> Response {
    ui.interact(lr(x as f32, y as f32, w as f32, h as f32), ui.id().with(id), Sense::click_and_drag())
}

fn set_bool(setter: &ParamSetter, p: &BoolParam, v: bool) {
    setter.begin_set_parameter(p);
    setter.set_parameter(p, v);
    setter.end_set_parameter(p);
}

/// text centred vertically on grid row `ymid`
fn tm(px: &mut Px, x: f32, ymid: f32, s: impl Into<String>, f: F, c: u8, al: Al) {
    px.t(x, ymid - f.size() * 0.32, s, f, c, al);
}

#[derive(Clone, Copy, PartialEq)]
enum Sty {
    /// top bar button (.b)
    B,
    BOn,
    BRed,
    /// chip in the window (.chip)
    Chip,
    ChipOn,
    ChipRed,
    /// chip in a red title band (.tchip)
    T,
    TOn,
}

#[allow(clippy::too_many_arguments)]
fn btn(px: &mut Px, ui: &egui::Ui, st: &mut Ui, id: &str, x: i32, y: i32, w: i32, h: i32, label: &str, sty: Sty, help: &str) -> Response {
    let r = hit(ui, id, x, y, w, h);
    let hov = r.hovered();
    let (bg, fg, border, shadow) = match sty {
        Sty::B => (if hov { HOVER } else { WIN }, INK, INK, true),
        Sty::BOn => (RED, WHITE, INK, true),
        Sty::BRed => (if hov { REDH } else { RED }, WHITE, INK, true),
        Sty::Chip => (CHIP, INK, if hov { RED } else { INK }, false),
        Sty::ChipOn => (INK, WHITE, INK, false),
        Sty::ChipRed => (RED, WHITE, INK, false),
        Sty::T => (255, WHITE, WHITE, false),
        Sty::TOn => (WHITE, RED, WHITE, false),
    };
    if shadow {
        px.fill(x + 1, y + 1, w, h, INK);
    }
    if bg != 255 {
        px.fill(x, y, w, h, bg);
    }
    px.rect(x, y, w, h, border);
    let f = match sty {
        Sty::B | Sty::BOn | Sty::BRed => F::Mono,
        _ => F::Small,
    };
    if let Some(rest) = label.strip_prefix("⚄ ") {
        // the die (no font has it)
        let tx = x as f32 + w as f32 / 2.0 + 3.5;
        let dx = (tx - tw(rest, f) as f32 / 2.0 - 8.0).round() as i32;
        let dy = y + h / 2 - 3;
        px.rect(dx, dy, 6, 6, fg);
        for (a, b) in [(1, 1), (4, 1), (1, 4), (4, 4)] {
            px.set(dx + a, dy + b, fg);
        }
        px.set(dx + 2, dy + 2, fg);
        px.set(dx + 3, dy + 3, fg);
        tm(px, tx, y as f32 + h as f32 / 2.0, rest, f, fg, Al::C);
    } else {
        tm(px, x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0, label, f, fg, Al::C);
    }
    if hov && !help.is_empty() {
        st.help = help.to_string();
    }
    r
}

/// four bits as four cells, high bit left
/// what a link does, in one sentence
fn op_sentence(op: u8, src: &str, p: &str) -> String {
    match op {
        0 => format!("FOLLOW: the louder {src} gets, the higher {p} goes"),
        1 => format!("RING: {src} becomes the carrier. {p} gets a metal, bell-like ring where {src} plays"),
        2 => format!("DUCK: when {src} plays, {p} gets pushed down and breathes back up (sidechain pump)"),
        3 => format!("BITS: while {src} is loud, {p} loses bits. a crush that breathes with {src}"),
        4 => format!("BEND: the swells of {src} bend the pitch of {p} like a slow tape"),
        5 => format!("VOCODE: the sound colour of {src} is printed onto {p} (8 band vocoder)"),
        6 => format!("CATCH: on every hit of {src}, {p} sticks and stutters in time"),
        7 => format!("MULT (from 0.1.3): {src} scales {p} up and down"),
        8 => format!("AND (from 0.1.3): the bits of {src} and {p} are combined, only shared bits stay"),
        _ => format!("XOR (from 0.1.3): the bits of {src} flip the bits of {p}"),
    }
}

fn mode_help(m: &str) -> &'static str {
    match m {
        "CD-R" => "the spiral disc: warm, soft knee every turn. ADVANCED opens the lasers",
    "DVD" => "the spiral disc: clear and wide",
    "MINIDISC" => "the spiral disc: mid-focused, it pumps",
    "SCRATCHED" => "the spiral disc: wobbles and drops out on the grid",
    "BURNT" => "the spiral disc: clipped and crushed, the loud one",
    "CLEAN" => "a clear echo, small time changes glide, big ones jump",
        "DIGI" => "a digital delay: 16 kHz, 10 bit, time changes jump",
        "DIRTY" => "tape: drags, wobbles, darker and hissy repeats",
        "SEEK" => "the laser slides to a new time: pitch sweeps",
        "LP" => "lowpass: the top gets cut",
        "BP" => "bandpass: only a band stays",
        "COMB" => "comb: a metallic tone at FREQ",
        "HOLLOW" => "phase notches: hollow, like a tube",
        "HP" => "highpass: the bottom gets cut. thin, floating echoes",
        "LADDER" => "the old synth ladder: fat and resonant, RES past 90 whistles by itself",
        "VOWEL" => "a mouth: FREQ walks A E I O U, the echoes talk",
        "MORPH" => "LP > BP > HP in one: DEPTH and DRIFT move the shape, not the frequency",
        "BINS" => "each band arrives at its own time",
        "BLUR" => "bands smeared with random phase: a wash",
        "SHIFT" => "the repeats climb or fall in frequency",
        "UP" => "the slice is read faster: higher",
        "DOWN" => "the slice is read slower: lower",
        "OTP" => "the slice is read backwards",
        "STEP" => "the pitch steps around per slice",
        "STUTTER" => "the slice repeats in fast chunks",
        "SWAP" => "slices from earlier take the place of new ones",
        "XOR" => "the bits of old and new slices mix: digital noise",
        "HOLD" => "tiny pieces freeze and buzz",
        "FOLD" => "wavefolding: loud parts fold back over",
        "1-BIT" => "everything becomes on or off",
        "SP" => "sampler grit: 12 bit, low rate",
        "CLIP" => "hard clipping",
        "PHASER" => "allpass sweeps: the classic swoosh",
        "FLANGE" => "a short echo sweeps: jet sound",
        "BARBER" => "a sweep that rises forever",
        "WOBBLE" => "two drifting voices: seasick chorus",
        "HIT" => "grabs every new hit (a transient) and plays it in the pattern",
        "BEAT" => "grabs the beat before, on the grid: works on pads and drones too",
        "LOUD" => "keeps the loudest hit of the last bars: one sound, repeated",
        _ => "",
    }
}

fn route_help(i: usize) -> &'static str {
    [
        "PARALLEL: every stack hears the input, the three outputs are mixed",
        "SERIAL: stack 1 → stack 2 → stack 3, one long chain",
        "RING: serial, and the end feeds back into the start an 1/8 later. it can run away",
        "BANDS: stack 1 gets the lows, 2 the mids, 3 the highs (an empty stack passes its band dry)",
        "SWITCH: the input jumps to the next stack on every beat, the tails ring on",
    ][i.min(4)]
}

fn bw(label: &str, f: F, pad: i32) -> i32 {
    tw(label, f) + pad * 2
}

fn short(id: u32) -> String {
    format!("L{id}")
}

// ------------------------------------------------------------------ draw

fn draw(ui: &mut egui::Ui, setter: &ParamSetter, params: &LayerParams, vis: &Vis, st: &mut Ui) {
    let now = ui.input(|i| i.time);
    let dt = if st.last_t > 0.0 { (now - st.last_t).min(0.05) as f32 } else { 0.016 };
    st.last_t = now;
    let t = now as f32;
    let mut px = std::mem::take(&mut st.px);
    px.clear(DESK);
    st.help.clear();
    st.peek_last = st.peek;
    st.peek = Peek::default();

    let mut s = match params.state.read() {
        Ok(g) => g.clone(),
        Err(_) => return,
    };
    let ver0 = s.ver;
    // to tell the host what changed this frame
    let s0 = s.clone();
    let hgen0: Vec<u32> = vis.hgen.iter().map(|g| g.load(Ordering::Acquire)).collect();
    #[cfg(feature = "demo")]
    demo_setup(&mut s, setter, params, st, t);

    let ab = vis.ab.load(Ordering::Relaxed).min(1);
    let filling = vis.filling.load(Ordering::Relaxed);
    let beat = vis.beat();
    let depth = params.depth.value();
    st.depth = depth;
    // what each layer really does right now
    let mut eps: HashMap<u32, [f32; 6]> = HashMap::new();
    for l in &s.layers {
        let e = vis.eff_of(l.id).unwrap_or(l.p[ab]);
        eps.insert(l.id, e);
        let md = mode_name(l, ab);
        let r = st.rot.entry(l.id).or_insert(hash(l.id as i64, 1, 1) * 6.0);
        *r += spin(l, md, &e, t) * dt * if filling { 3.0 } else { 1.0 };
    }
    for k in 0..5 {
        let h = &mut st.hist[k];
        h.push(vis.modv[k].load(Ordering::Relaxed));
        if h.len() > HIST {
            h.remove(0);
        }
    }

    // the desk
    for y in (2..LH as i32).step_by(4) {
        for x in (2..LW as i32).step_by(4) {
            px.set(x, y, DESKDOT);
        }
    }
    let Some(sel) = s.sel_layer() else { return };

    top_bar(&mut px, ui, setter, params, vis, st, &mut s, ab, filling, beat, depth);
    let adv = st.adv && sel.ty == LType::Disc && sel.dk.on;
    let padv = st.adv && sel.ty == LType::Pit;
    let gadv = st.adv && sel.ty == LType::Grab;
    let xadv = st.adv && adv::here(&sel);
    if gadv && !st.fadv {
        grab_page(&mut px, ui, st, &mut s, beat, t, sel.id, ab, &eps);
    } else if st.fadv {
        filter_page(&mut px, ui, st, &mut s, setter, params, t, FTarget::Global, ab, &eps);
    } else if padv {
        filter_page(&mut px, ui, st, &mut s, setter, params, t, FTarget::Layer(sel.id), ab, &eps);
    } else if adv {
        disc_page(&mut px, ui, st, &mut s, vis, beat, t, sel.id, ab, &eps);
    } else if xadv {
        adv::page(&mut px, ui, st, &mut s, vis, beat, t, sel.id, ab, &eps);
    } else {
    overview(&mut px, ui, st, &mut s, &eps, ab, filling, t, vis);
    side(&mut px, ui, setter, params, vis, st, &mut s, beat, t);
    // link history over one bar (for the interference view)
    {
        let col = ((beat / 4.0).rem_euclid(1.0) * LHN as f64) as usize % LHN;
        st.lhist.resize(s.links.len(), [[0.0; 3]; LHN]);
        for (i, c) in s.links.iter().enumerate() {
            let lv = vis.lvl_of(c.src).clamp(0.0, 1.0);
            st.lhist[i][col] = if is_val(c.op) {
                let base = s.find(c.dst).map(|o| o.p[ab][c.pi as usize % 6]).unwrap_or(0.0);
                let res = eps.get(&c.dst).map(|e| e[c.pi as usize % 6]).unwrap_or(base);
                [lv, base, res]
            } else {
                // audio: the target's level, and how hard the source hits it now
                let a = (c.amt * (0.3 + depth * 0.9)).min(1.0);
                [lv, vis.lvl_of(c.dst).clamp(0.0, 1.0), (a * (lv * 2.5).min(1.0)).min(1.0)]
            };
        }
    }
    if st.mod_open {
        mod_view(&mut px, ui, st, &mut s, vis, t, beat);
    } else if st.inter_open {
        inter_view(&mut px, ui, st, &mut s, vis, ab, t, beat);
    } else {
        selected(&mut px, ui, st, &mut s, &eps, ab, t, vis, sel);
    }
    }

    // footer
    px.hline(0, LW as i32 - 1, 398, LINE);
    let help = if st.help.is_empty() {
        let h = sel.ty.info().help;
        if h.len() < 100 {
            format!("{h}   ·   MOD: drag a grip onto a value, drag the red range for amount")
        } else {
            h.to_string()
        }
    } else {
        st.help.clone()
    };
    tm(&mut px, 8.0, 404.0, format!("> {help}"), F::Mono, WHITE, Al::L);

    match st.menu {
        Menu::Preset => preset_menu(&mut px, ui, st, &mut s),
        Menu::Ab => ab_menu(&mut px, ui, st, &mut s, beat, ab),
        Menu::Disc => disc_menu(&mut px, ui, st, &mut s),
        Menu::None => {}
    }

    if s.ver != ver0 {
        host_sync(&mut s, s0, &hgen0, setter, params, vis, st, ab);
        if let Ok(mut g) = params.state.write() {
            let tick = g.fill_tick.max(s.fill_tick);
            *g = s;
            g.fill_tick = tick;
        }
    }

    // a gesture ends when the mouse lets go
    if !st.hgest.is_empty() && !ui.input(|i| i.pointer.any_down()) {
        for i in st.hgest.drain(..) {
            params.host.ps[i].end(setter);
        }
    }

    // to the screen
    for (d, c) in st.img.pixels.iter_mut().zip(px.b.iter()) {
        *d = col(*c);
    }
    let tex = st.tex.get_or_insert_with(|| ui.ctx().load_texture("px", st.img.clone(), TextureOptions::NEAREST));
    tex.set(st.img.clone(), TextureOptions::NEAREST);
    let painter = ui.painter();
    painter.image(tex.id(), Rect::from_min_size(Pos2::ZERO, Vec2::new(WIDTH as f32, HEIGHT as f32)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    for l in px.lines.iter() {
        painter.line_segment([Pos2::new(l.a[0] * 2.0, l.a[1] * 2.0), Pos2::new(l.b[0] * 2.0, l.b[1] * 2.0)], Stroke::new(l.w, col(l.c)));
    }
    for tx in px.texts.iter() {
        let al = match tx.al {
            Al::L => Align2::LEFT_TOP,
            Al::R => Align2::RIGHT_TOP,
            Al::C => Align2::CENTER_TOP,
        };
        painter.text(Pos2::new(tx.x * 2.0, tx.y * 2.0), al, &tx.s, font(tx.f), col(tx.c));
    }
    st.px = px;
}

/// The window changed the State: host parameters the audio thread took over
/// during this frame win over the window's older copy, then every value the
/// window changed goes to the host (so MIDI learn and automation see it).
#[allow(clippy::too_many_arguments)]
fn host_sync(s: &mut State, mut s0: State, hgen0: &[u32], setter: &ParamSetter, params: &LayerParams, vis: &Vis, st: &mut Ui, ab: usize) {
    use crate::host::{get, set, slot_id, GLOBAL};
    let h = &params.host;
    for i in 0..h.ps.len() {
        let d = &h.ds[i];
        let same = d.slot == GLOBAL || slot_id(&mut s0, d.slot) == slot_id(s, d.slot);
        let changed = same && matches!((get(&mut s0, d, ab), get(s, d, ab)), (Some(a), Some(b)) if (a - b).abs() > 1e-6);
        if changed {
            // you turned it: the host hears about it
            let Some(b) = get(s, d, ab) else { continue };
            if !st.hgest.contains(&i) {
                h.ps[i].begin(setter);
                st.hgest.push(i);
            }
            h.ps[i].set(setter, b);
        } else if let (Some(g), Some(&g0)) = (vis.hgen.get(i), hgen0.get(i)) {
            // the host moved it while this frame was drawn: keep the host's value
            if g.load(Ordering::Acquire) != g0 {
                set(s, d, ab, vis.hv[i].load(Ordering::Relaxed));
            }
        }
    }
}

// ------------------------------------------------------------------ top bar

#[allow(clippy::too_many_arguments)]
fn top_bar(px: &mut Px, ui: &egui::Ui, setter: &ParamSetter, params: &LayerParams, vis: &Vis, st: &mut Ui, s: &mut State, ab: usize, filling: bool, beat: f64, depth: f32) {
    px.fill(0, 0, LW as i32, 22, DESK);
    px.hline(0, LW as i32 - 1, 22, LINE);
    tm(px, 8.0, 11.0, "dvd.layer", F::Title, WHITE, Al::L);
    tm(px, 50.0, 11.5, env!("CARGO_PKG_VERSION"), F::Small, SOFT, Al::L);
    let y = 5;
    let h = 12;
    let mut x = 66;
    let np = PRESETS.len();
    if btn(px, ui, st, "pprev", x, y, 12, h, "◄", Sty::B, "previous preset").clicked() {
        let i = (s.preset + np - 1) % np;
        s.build_preset(i);
        st.menu = Menu::None;
    }
    x += 14;
    // the preset name: category in red, name in black
    let r = hit(ui, "pname", x, y, 95, h);
    px.fill(x + 1, y + 1, 95, h, INK);
    px.fill(x, y, 95, h, WHITE);
    px.rect(x, y, 95, h, INK);
    let pr = &PRESETS[s.preset.min(np - 1)];
    tm(px, x as f32 + 4.0, y as f32 + 6.0, CATS[pr.cat].name, F::Mono, RED, Al::L);
    tm(px, x as f32 + 91.0, y as f32 + 6.0, format!("{} ▾", pr.name), F::Mono, INK, Al::R);
    if r.hovered() {
        st.help = "presets: DELAY, MOTION, SPACE, GLITCH, DESTROY".into();
    }
    if r.clicked() {
        st.menu = if st.menu == Menu::Preset { Menu::None } else { Menu::Preset };
    }
    x += 97;
    if btn(px, ui, st, "pnext", x, y, 12, h, "►", Sty::B, "next preset").clicked() {
        let i = (s.preset + 1) % np;
        s.build_preset(i);
        st.menu = Menu::None;
    }
    x += 20;
    // call / response
    if btn(px, ui, st, "a", x, y, 12, h, "A", if ab == 0 { Sty::BOn } else { Sty::B }, "A = the call: edit and hear the A settings").clicked() {
        s.pat_on = false;
        s.touch();
        set_bool(setter, &params.resp_b, false);
    }
    x += 14;
    if btn(px, ui, st, "b", x, y, 12, h, "B", if ab == 1 { Sty::BOn } else { Sty::B }, "B = the response: a mutation of A. automate 'Response B' in the DAW").clicked() {
        s.pat_on = false;
        s.touch();
        set_bool(setter, &params.resp_b, true);
    }
    x += 14;
    // ARRANGE: eight bars, A or B per bar, the fills as red tails
    let pw = 8 * 8 + 12;
    let r = btn(px, ui, st, "pat", x, y, pw, h, "", if st.menu == Menu::Ab { Sty::BOn } else { Sty::B }, "ARRANGE: eight bars ahead. A / B per bar and where the fills come. click to change");
    arrange_cells(px, s, beat, ab, x + 3, y + 2, 8, 8);
    tm(px, (x + pw - 5) as f32, y as f32 + 6.0, "▾", F::Small, if st.menu == Menu::Ab { WHITE } else { INK }, Al::C);
    if r.clicked() {
        st.menu = if st.menu == Menu::Ab { Menu::None } else { Menu::Ab };
    }
    x += pw + 4;
    if btn(px, ui, st, "fill", x, y, 22, h, "FILL", if filling { Sty::BOn } else { Sty::B }, "FILL now: two beats of everything at once").clicked() {
        s.fill_tick = s.fill_tick.wrapping_add(1);
        s.touch();
    }
    x += 30;
    let ra = btn(px, ui, st, "rba", x, y, 62, h, "", Sty::BRed, "RE-BURN A: a completely new call (and a response to it)");
    burn_icon(px, x + 3, y + 1, false, ra.hovered(), st.last_t as f32);
    tm(px, (x + 38) as f32, y as f32 + h as f32 / 2.0, "RE-BURN A", F::Mono, WHITE, Al::C);
    if ra.clicked() {
        s.burn_a();
        set_bool(setter, &params.resp_b, false);
    }
    x += 64;
    let rb = btn(px, ui, st, "rbb", x, y, 62, h, "", Sty::BRed, "RE-BURN B: a new response to the same call");
    burn_icon(px, x + 3, y + 1, true, rb.hovered(), st.last_t as f32);
    tm(px, (x + 38) as f32, y as f32 + h as f32 / 2.0, "RE-BURN B", F::Mono, WHITE, Al::C);
    if rb.clicked() {
        s.burn_b();
        if !s.pat_on {
            set_bool(setter, &params.resp_b, true);
        }
    }
    x += 72;
    // DEPTH: how far everything moves
    tm(px, x as f32, 11.0, "DEPTH", F::Small, WHITE, Al::L);
    x += 20;
    let sw = 46;
    let r = hit(ui, "depth", x, 7, sw, 8);
    px.hline(x, x + sw - 1, 11, SOFT);
    // past 70 the discs break: a jagged red zone
    let zx = x + (0.7 * (sw - 4) as f32).round() as i32 + 2;
    for xx in zx..x + sw {
        px.set(xx, if (xx / 2) % 2 == 0 { 9 } else { 13 }, RED);
    }
    if depth > 0.7 {
        tm(px, (x + sw + 16) as f32, 11.0, "BREAKS", F::Micro, RED, Al::L);
    }
    let kx = x + (depth * (sw - 4) as f32).round() as i32;
    px.hline(x, kx, 11, RED);
    px.hline(x, kx, 10, RED);
    px.fill(kx, 8, 4, 7, RED);
    px.rect(kx, 8, 4, 7, WHITE);
    if r.hovered() {
        st.help = "DEPTH: how far the mods and the interference push everything. past 70 the discs crack: they stick, skip and drop out (double click: 55)".into();
    }
    if r.drag_started() {
        setter.begin_set_parameter(&params.depth);
    }
    if r.dragged() || r.clicked() {
        if let Some(p) = r.interact_pointer_pos() {
            let v = ((p.x / 2.0 - x as f32 - 2.0) / (sw - 4) as f32).clamp(0.0, 1.0);
            if r.clicked() {
                setter.begin_set_parameter(&params.depth);
            }
            setter.set_parameter(&params.depth, v);
            if r.clicked() {
                setter.end_set_parameter(&params.depth);
            }
        }
    }
    if r.drag_stopped() {
        setter.end_set_parameter(&params.depth);
    }
    if r.double_clicked() {
        setter.begin_set_parameter(&params.depth);
        setter.set_parameter(&params.depth, 0.55);
        setter.end_set_parameter(&params.depth);
    }
    tm(px, (x + sw + 4) as f32, 11.0, format!("{}", (depth * 100.0).round()), F::Mono, WHITE, Al::L);
    let b = beat.max(0.0);
    let bt = format!("BAR {}.{} · {}{}", ((b / 4.0).floor() as i64) % 4 + 1, (b.floor() as i64) % 4 + 1, if ab == 0 { "A" } else { "B" }, if vis.playing.load(Ordering::Relaxed) { "" } else { " · FREE" });
    tm(px, 632.0, 11.0, bt, F::Small, SOFT, Al::R);
}

// ------------------------------------------------------------------ overview

fn window(px: &mut Px, x: i32, y: i32, w: i32, h: i32) {
    px.fill(x + 3, y + 3, w, h, INK);
    px.fill(x, y, w, h, WIN);
    px.rect(x, y, w, h, INK);
    px.fill(x + 1, y + 1, w - 2, 10, RED);
    px.hline(x, x + w - 1, y + 11, INK);
}

#[allow(clippy::too_many_arguments)]
fn overview(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, eps: &HashMap<u32, [f32; 6]>, ab: usize, filling: bool, t: f32, vis: &Vis) {
    let _ = vis;
    let (wx, wy) = (8, 26);
    window(px, wx, wy, 624, 100);
    px.fill(wx + 4, wy + 3, 5, 5, WHITE);
    tm(px, (wx + 12) as f32, (wy + 6) as f32, "OVERVIEW", F::Label, WHITE, Al::L);
    // the wiring of the stacks
    tm(px, (wx + 56) as f32, (wy + 6) as f32, "ROUTE", F::Small, WHITE, Al::L);
    let mut rx0 = wx + 80;
    for (i, r) in ROUTES.iter().enumerate() {
        let w = bw(r, F::Small, 3);
        if btn(px, ui, st, &format!("route{i}"), rx0, wy + 2, w, 8, r, if s.route as usize == i { Sty::TOn } else { Sty::T }, route_help(i)).clicked() {
            s.route = i as u8;
            s.touch();
        }
        rx0 += w + 2;
    }
    // THE FILTER: on/off, where it sits, its character, FREQ, and its page
    rx0 += 10;
    let fp = s.filt;
    let lab = if fp.on { "■ FILTER" } else { "□ FILTER" };
    let w = bw(lab, F::Small, 3);
    if btn(px, ui, st, "fon", rx0, wy + 2, w, 8, lab, if fp.on { Sty::TOn } else { Sty::T }, "FILTER: one filter for the whole sound. PRE before everything, LOOP inside every disc's echo loop, POST after everything").clicked() {
        s.filt.on = !fp.on;
        s.touch();
    }
    rx0 += w + 2;
    for (i, nm) in FILT_POS.iter().enumerate() {
        let w = bw(nm, F::Small, 3);
        let help = ["PRE: before everything. it shapes what gets onto the discs", "LOOP: inside every disc's echo loop. every repeat goes through it again: it sings, thins out or talks more each turn", "POST: after everything. the classic sweep over all of it"][i];
        if btn(px, ui, st, &format!("fpos{i}"), rx0, wy + 2, w, 8, nm, if fp.pos as usize == i && fp.on { Sty::TOn } else { Sty::T }, help).clicked() {
            s.filt.pos = i as u8;
            s.filt.on = true;
            s.touch();
        }
        rx0 += w + 2;
    }
    let mlab = format!("{} ▾", FILT_MODES[(fp.mode as usize).min(7)]);
    let w = bw("LADDER ▾", F::Small, 3);
    if btn(px, ui, st, "fmode", rx0, wy + 2, w, 8, &mlab, Sty::T, "the filter's character (click: next). EDIT opens all of them").clicked() {
        s.filt.mode = (fp.mode + 1) % 8;
        s.touch();
    }
    rx0 += w + 2;
    let lab = "EDIT ▸";
    let w = bw(lab, F::Small, 3);
    if btn(px, ui, st, "fedit", rx0, wy + 2, w, 8, lab, Sty::TOn, "EDIT: the filter big, with its curve to drag").clicked() {
        st.fadv = true;
        st.adv = false;
    }
    let lab = "⚄ RANDOMIZE ALL";
    let w = bw(lab, F::Small, 3);
    if btn(px, ui, st, "randall", wx + 624 - 4 - w, wy + 2, w, 8, lab, Sty::TOn, "RANDOMIZE ALL: every disc and the links get new values").clicked() {
        s.rand_all(ab);
    }

    let stacks = s.stacks();
    let mut anchors: HashMap<u32, (f32, f32, f32, f32)> = HashMap::new();
    let mut labels: Vec<(i32, i32, Layer)> = Vec::new();
    let mut adds: Vec<(usize, i32, i32, i32, i32)> = Vec::new();
    let mut mids: Vec<(f32, f32, u8, &str, usize)> = Vec::new();
    {
        let mut b = Sub::new(px, ST_X, ST_Y, OW, SH);
        grid_bg(&mut b);
        let used: Vec<usize> = (0..3).filter(|&i| !stacks[i].is_empty()).collect();
        let last_col = used.last().copied().unwrap_or(0);
        let first_col = used.first().copied().unwrap_or(0);
        let route = s.route;
        let serial = route == 1 || route == 2;
        let sw_on = vis.sw_on.load(Ordering::Relaxed);
        let crack = ((st.depth - 0.7) / 0.3).clamp(0.0, 1.0);
        let flow = (-t * 20.0).floor() as i32;
        // the input lane along the bottom
        b.l(2.0, 80.0, CXS[if serial { first_col } else { last_col }] as f32, 80.0, INK);
        for (i, sk) in stacks.iter().enumerate() {
            let cx = CXS[i];
            if sk.is_empty() {
                ghost(&mut b, cx as f32, 68.0, 40.0, 8.0);
                adds.push((i, cx - 40, 58, 80, 22));
                if route == 3 {
                    // the band on top, where it can be seen (it was under the discs)
                    b.rc((cx * 2 - 64) as f32, 10.0, 128.0, 22.0, INK);
                    b.tc((cx * 2) as f32, 21.0, format!("{} DRY", ["LOW", "MID", "HIGH"][i]), F::Small, WHITE, Al::C);
                }
                continue;
            }
            let top_y = 68 - (sk.len() as i32 - 1) * 17;
            let live = route != 4 || sw_on == i;
            b.line(cx as f32, 80.0, cx as f32, (top_y - 10) as f32, if live { RED } else { LGREY }, 3, flow);
            b.line(cx as f32, (top_y - 10) as f32, cx as f32, 3.0, INK, 4, 0);
            let pos = used.iter().position(|&u| u == i).unwrap_or(0);
            if serial && i != last_col {
                // the top of this stack feeds the bottom of the next one
                let nx = CXS[used[pos + 1]];
                let dx = nx - 47;
                b.l(cx as f32, 3.0, dx as f32, 3.0, INK);
                b.line(dx as f32, 3.0, dx as f32, 80.0, RED, 3, flow);
                b.l(dx as f32, 80.0, nx as f32, 80.0, RED);
                b.l((dx - 2) as f32, 76.0, dx as f32, 80.0, RED);
                b.l((dx + 2) as f32, 76.0, dx as f32, 80.0, RED);
            } else {
                b.l(cx as f32, 3.0, (OW - 3) as f32, 3.0, INK);
            }
            if route == 3 {
                // BANDS: which band this stack gets, big and on top of the stack
                b.rc((cx * 2 - 64) as f32, 10.0, 128.0, 22.0, RED);
                b.tc((cx * 2) as f32, 21.0, BAND_LAB[i], F::Small, WHITE, Al::C);
            }
            if route == 4 && sw_on == i {
                b.rc((cx * 2 - 40) as f32, 10.0, 80.0, 22.0, RED);
                b.tc((cx * 2) as f32, 21.0, "▶ NOW", F::Small, WHITE, Al::C);
            }
            let focus = ((t * 2.5).floor() as usize) % sk.len();
            for (k, id) in sk.iter().enumerate() {
                let l = *s.find(*id).unwrap();
                let cy = 68 - k as i32 * 17;
                let e = eps.get(id).copied().unwrap_or(l.p[ab]);
                let rot = st.rot.get(id).copied().unwrap_or(0.0);
                let hurt = vis.hurt_of(*id);
                let jx = if hurt > 0.6 { ((t * 60.0) as i32 % 3) - 1 } else { 0 };
                disc(&mut b, cx + jx, cy, 40, 8, 3, &l, mode_name(&l, ab), rot, &e, t, if *id == s.sel { RED } else { INK }, k == focus, false);
                view::cracks(&mut b, cx + jx, cy, 40, 8, l.seed, crack, hurt, rot, t, WELL);
                anchors.insert(*id, ((cx - 42) as f32, cy as f32, cx as f32, cy as f32));
                labels.push((cx, cy, l));
            }
            if sk.len() < PER_STACK {
                ghost(&mut b, cx as f32, (top_y - 17) as f32, 40.0, 8.0);
                adds.push((i, cx - 40, top_y - 25, 80, 15));
            }
        }
        for (j, c) in s.links.iter().enumerate() {
            let (Some(a), Some(bq)) = (anchors.get(&c.src), anchors.get(&c.dst)) else { continue };
            let (mut ax, mut ay, mut bx, mut by) = (a.0, a.1, bq.0, bq.1);
            let (mut mx, mut my) = (ax.min(bx) - 16.0 - j as f32 * 5.0, (ay + by) / 2.0 - 4.0);
            if a.2 != bq.2 {
                mx = (a.2 + bq.2) / 2.0;
                my = (a.3.min(bq.3) - 16.0).max(2.0);
                ax = a.2;
                ay = a.3 - 8.0;
                bx = bq.2;
                by = bq.3 - 8.0;
            }
            let mut ss = 0.0f32;
            while ss <= 1.0 {
                let x = (1.0 - ss) * (1.0 - ss) * ax + 2.0 * (1.0 - ss) * ss * mx + ss * ss * bx;
                let y = (1.0 - ss) * (1.0 - ss) * ay + 2.0 * (1.0 - ss) * ss * my + ss * ss * by;
                if (ss * 160.0 - t * 14.0).rem_euclid(4.0) < 1.4 || st.peek_last.link == Some(j) {
                    b.set(x, y, RED);
                }
                ss += 0.006;
            }
            let pname = "";
            mids.push(((0.25 * ax + 0.5 * mx + 0.25 * bx).round(), (0.25 * ay + 0.5 * my + 0.25 * by).round(), c.op, pname, j));
        }
        if route == 2 && !used.is_empty() {
            // RING: the end goes round to the start, an 1/8 later
            let fx = CXS[first_col];
            b.l((OW - 3) as f32, 3.0, (OW - 3) as f32, 82.0, RED);
            b.line((OW - 3) as f32, 82.0, (fx - 10) as f32, 82.0, RED, 3, -flow);
            b.l((fx - 10) as f32, 82.0, (fx - 10) as f32, 80.0, RED);
            b.rc(((OW - 3) * 2 - 130) as f32, 146.0, 118.0, 22.0, RED);
            b.tc(((OW - 3) * 2 - 71) as f32, 157.0, "↺ RING · 1/8", F::Small, WHITE, Al::C);
        }
        if filling && ((t * 12.0).floor() as i32) % 2 == 1 {
            for x in 0..OW {
                for y in [0, 1, SH - 1, SH - 2] {
                    b.seti(x, y, RED);
                }
            }
        }
        b.tc(8.0, 152.0, "IN", F::Small, INK, Al::L);
        b.tc(((OW - 30) * 2) as f32, 18.0, "OUT", F::Small, INK, Al::L);
        if filling {
            b.rc(((OW - 36) * 2) as f32, 120.0, 50.0, 18.0, RED);
            b.tc(((OW - 31) * 2) as f32, 129.0, "FILL", F::Small, WHITE, Al::L);
        }
    }
    px.rect(ST_X - 1, ST_Y - 1, OW + 2, SH + 2, INK);
    // labels and remove buttons next to every disc
    for (cx, cy, l) in labels.iter() {
        let (gx, gy) = (ST_X + cx + 42, ST_Y + cy);
        let sel = l.id == s.sel;
        let rr = hit(ui, ("rm", l.id), gx, gy - 5, 7, 8);
        px.fill(gx, gy - 4, 7, 7, if rr.hovered() { RED } else { INK });
        tm(px, gx as f32 + 3.5, gy as f32 - 0.5, "×", F::Mono, WHITE, Al::C);
        if rr.hovered() {
            st.help = format!("remove {} {}", short(l.id), l.ty.info().name);
        }
        if rr.clicked() {
            s.remove(l.id);
            continue;
        }
        let t1 = format!("{} {}", short(l.id), l.ty.info().name);
        let t2 = mode_name(l, ab);
        let w = tw(&t1, F::Small) + tw(t2, F::Small) + 9;
        let lx = gx + 9;
        px.fill(lx, gy - 4, w, 8, if sel { RED } else { WELL });
        px.fill(lx, gy - 4, 2, 8, lcol(l.ty));
        tm(px, lx as f32 + 4.0, gy as f32 - 0.5, &t1, F::Small, if sel { WHITE } else { INK }, Al::L);
        tm(px, lx as f32 + 6.0 + tw(&t1, F::Small) as f32, gy as f32 - 0.5, t2, F::Small, if sel { WHITE } else { TXT2 }, Al::L);
        let r1 = hit(ui, ("ld", l.id), ST_X + cx - 40, gy - 8, 80, 19);
        let r2 = hit(ui, ("ll", l.id), lx, gy - 4, w, 8);
        if r1.hovered() || r2.hovered() {
            st.help = format!("{} {}: {} · click to open", short(l.id), l.ty.info().name, l.ty.info().kind);
        }
        if (r1.clicked() || r2.clicked()) && s.sel != l.id {
            s.sel = l.id;
            s.touch();
        }
    }
    let mut placed: Vec<(i32, i32, i32)> = Vec::new();
    for (q0, q1, op, _pname, j) in mids {
        let o = OPS[op as usize % OPS.len()];
        let w = tw(o, F::Small) + 3;
        let (x, mut y) = (ST_X + q0 as i32, ST_Y + q1 as i32);
        // tags never sit on top of each other
        while placed.iter().any(|&(px0, py0, pw)| (y - py0).abs() < 8 && (x - px0).abs() < (w + pw) / 2 + 1) {
            y += 8;
        }
        placed.push((x, y, w));
        px.fill(x - w / 2, y - 3, w, 7, RED);
        tm(px, x as f32, y as f32, o, F::Small, WHITE, Al::C);
        let r = hit(ui, ("lktag", j), x - w / 2, y - 3, w, 7);
        if r.hovered() {
            st.peek.link = Some(j);
            st.help = "a link: click to see all links in detail".into();
        }
        if r.clicked() {
            st.inter_open = true;
        }
    }
    for (i, x, y, w, h) in adds {
        if stacks[i].is_empty() {
            tm(px, (ST_X + CXS[i]) as f32, (ST_Y + 68) as f32, "+ STACK", F::Mono, TXT2, Al::C);
        }
        let r = hit(ui, ("add", i), ST_X + x, ST_Y + y, w, h);
        if r.hovered() {
            st.help = format!("add a layer on top of stack {}", i + 1);
        }
        if r.clicked() {
            s.add(i as u8);
        }
    }
}

// ------------------------------------------------------------------ morph, mix, bypass

/// how far the MORPH pad pulls each value of a layer right now
fn morph_shift(l: &Layer, ab: usize, pos: [f32; 2]) -> [f32; 6] {
    let (mx, my) = (pos[0], pos[1]);
    let (ux, uy) = (2.0 * mx - 1.0, 2.0 * my - 1.0);
    let pres = (ux * ux + uy * uy).sqrt().min(1.0);
    let wk = [(1.0 - mx) * (1.0 - my), mx * (1.0 - my), (1.0 - mx) * my, mx * my];
    std::array::from_fn(|j| {
        let base = l.p[ab][j];
        let m = wk[0] * l.mc[0][j] + wk[1] * l.mc[1][j] + wk[2] * l.mc[2][j] + wk[3] * l.mc[3][j];
        if pres > 0.001 {
            (m - base) * pres
        } else {
            0.0
        }
    })
}

/// a set_parameter wrapped in begin / end
fn set_f(setter: &ParamSetter, p: &FloatParam, v: f32) {
    setter.begin_set_parameter(p);
    setter.set_parameter(p, v);
    setter.end_set_parameter(p);
}

#[allow(clippy::too_many_arguments)]
fn side(px: &mut Px, ui: &egui::Ui, setter: &ParamSetter, params: &LayerParams, vis: &Vis, st: &mut Ui, s: &mut State, beat: f64, t: f32) {
    let (x0, y0) = (MPX, ST_Y);
    let looping = s.morph.bars > 0;
    let user = [params.morph_x.value(), params.morph_y.value()];
    let pos = if looping { [vis.mpos[0].load(Ordering::Relaxed), vis.mpos[1].load(Ordering::Relaxed)] } else { user };

    // record the hand all the time (one point per 1/32, a 4 bar ring)
    let cell = ((beat * 8.0).floor() as i64).rem_euclid(MPN as i64) as usize;
    if !looping {
        let from = st.mlast.unwrap_or(cell);
        let mut k = (from + 1) % MPN;
        let mut guard = 0;
        while k != (cell + 1) % MPN && guard < MPN {
            st.mrec[k] = user;
            k = (k + 1) % MPN;
            guard += 1;
        }
        st.mrec[cell] = user;
    }
    st.mlast = Some(cell);
    st.mtrail.push(pos);
    if st.mtrail.len() > 48 {
        st.mtrail.remove(0);
    }

    // ---- the pad
    let (px0, py0, ps) = (x0, y0, MPS);
    let r = hit(ui, "mpad", px0, py0, ps, ps);
    px.fill(px0 + 2, py0 + 2, ps, ps, INK);
    px.fill(px0, py0, ps, ps, WHITE);
    for yy in 0..ps {
        for xx in 0..ps {
            let (u, v) = (xx as f32 / ps as f32, yy as f32 / ps as f32);
            // a soft dither towards the corners, the centre is calm
            let d = ((2.0 * u - 1.0).powi(2) + (2.0 * v - 1.0).powi(2)).sqrt() / 1.41;
            if d * 0.35 > bay(px0 + xx, py0 + yy) {
                px.set(px0 + xx, py0 + yy, if u > 0.5 && v > 0.5 { REDH } else { LGREY });
            }
            if (xx == ps / 2 || yy == ps / 2) && (xx + yy) % 2 == 0 {
                px.set(px0 + xx, py0 + yy, LGREY);
            }
        }
    }
    px.rect(px0, py0, ps, ps, if r.hovered() || r.dragged() { RED } else { INK });
    // the loop path
    if looping {
        let n = s.morph.bars as usize * 32;
        for i in 0..MPN {
            let p = s.morph.path[i];
            if i < n || s.morph.bars == 4 {
                px.set(px0 + (p[0] * (ps - 1) as f32) as i32, py0 + (p[1] * (ps - 1) as f32) as i32, INK);
            }
        }
    }
    // the trail and the dot
    for (i, p) in st.mtrail.iter().enumerate() {
        if i % 2 == 0 {
            px.set(px0 + (p[0] * (ps - 1) as f32) as i32, py0 + (p[1] * (ps - 1) as f32) as i32, RED);
        }
    }
    let (dx, dy) = (px0 + (pos[0] * (ps - 1) as f32).round() as i32, py0 + (pos[1] * (ps - 1) as f32).round() as i32);
    for k in 1..ps {
        if k % 3 == 0 {
            px.set(px0 + k, dy, RED);
            px.set(dx, py0 + k, RED);
        }
    }
    px.fill(dx - 2, dy - 2, 5, 5, RED);
    px.rect(dx - 3, dy - 3, 7, 7, INK);
    // the corners
    let corner = |px: &mut Px, x: i32, y: i32, lab: &str, crazy: bool| {
        let w = tw(lab, F::Tiny) + 4;
        let x = if x > px0 + ps / 2 { x - w } else { x };
        px.fill(x, y, w, 7, if crazy { RED } else { INK });
        tm(px, (x + w / 2) as f32, (y + 4) as f32, lab, F::Tiny, WHITE, Al::C);
    };
    corner(px, px0 + 1, py0 + 1, "1", false);
    corner(px, px0 + ps - 1, py0 + 1, "2", false);
    corner(px, px0 + 1, py0 + ps - 8, "3", false);
    corner(px, px0 + ps - 1, py0 + ps - 8, "CRAZY", true);
    let centred = (pos[0] - 0.5).abs() < 0.005 && (pos[1] - 0.5).abs() < 0.005;
    tm(px, (px0 + ps / 2) as f32, (py0 + 4) as f32, if centred { "MORPH · OFF" } else { "MORPH · ON" }, F::Tiny, if centred { INK } else { RED }, Al::C);
    if r.hovered() {
        st.help = "MORPH: drag the dot. the middle (it snaps there) is your sound, off centre every value of every disc gets pulled towards the corners, also without mods. double click: back to the middle (CRAZY: everything to the edge). your moves are recorded: 2 BAR / 4 BAR loops them".into();
    }
    if r.drag_started() {
        setter.begin_set_parameter(&params.morph_x);
        setter.begin_set_parameter(&params.morph_y);
        if looping {
            s.morph.bars = 0;
            s.touch();
        }
    }
    if r.dragged() || r.clicked() {
        if let Some(p) = r.interact_pointer_pos() {
            let mut u = ((p.x / 2.0 - px0 as f32) / (ps - 1) as f32).clamp(0.0, 1.0);
            let mut v = ((p.y / 2.0 - py0 as f32) / (ps - 1) as f32).clamp(0.0, 1.0);
            // the middle (your sound, no morph) catches the dot
            if ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() < 0.07 {
                u = 0.5;
                v = 0.5;
            }
            if r.clicked() {
                set_f(setter, &params.morph_x, u);
                set_f(setter, &params.morph_y, v);
                if looping {
                    s.morph.bars = 0;
                    s.touch();
                }
            } else {
                setter.set_parameter(&params.morph_x, u);
                setter.set_parameter(&params.morph_y, v);
            }
        }
    }
    if r.drag_stopped() {
        setter.end_set_parameter(&params.morph_x);
        setter.end_set_parameter(&params.morph_y);
    }
    if r.double_clicked() {
        set_f(setter, &params.morph_x, 0.5);
        set_f(setter, &params.morph_y, 0.5);
        s.morph.bars = 0;
        s.touch();
    }
    // the row under the pad: loop what you just did, or a shape
    let by = py0 + ps + 3;
    let mut bx = px0;
    for bars in [2u8, 4] {
        let lab = format!("{bars} BAR");
        let w = bw(&lab, F::Tiny, 2);
        let on = looping && s.morph.bars == bars && s.morph.shape == 255;
        let rr = btn(px, ui, st, &format!("mloop{bars}"), bx, by, w, 8, &lab, if on { Sty::ChipRed } else { Sty::Chip }, if bars == 2 { "2 BAR: loop the last 2 bars of what you did on the pad" } else { "4 BAR: loop the last 4 bars of what you did on the pad" });
        if rr.clicked() {
            if on {
                s.morph.bars = 0;
            } else {
                let n = bars as usize * 32;
                s.morph.path.resize(MPN, [0.5, 0.5]);
                for back in 0..n {
                    let c = (cell + MPN - back) % MPN;
                    let v = st.mrec[c];
                    s.morph.path[c] = v;
                    if bars == 2 {
                        s.morph.path[(c + 64) % MPN] = v;
                    }
                }
                s.morph.bars = bars;
                s.morph.shape = 255;
            }
            s.touch();
        }
        bx += w + 2;
    }
    let shape_on = looping && s.morph.shape != 255;
    let lab = if shape_on { MSHAPES[s.morph.shape as usize % 4] } else { "SHAPE" };
    let w = px0 + ps - bx;
    let rr = btn(px, ui, st, "mshape", bx, by, w, 8, lab, if shape_on { Sty::ChipRed } else { Sty::Chip }, "SHAPE: the dot runs a figure by itself: circle, eight, zigzag, random walk (click: next)");
    if rr.clicked() {
        let k = if shape_on { (s.morph.shape + 1) % 5 } else { 0 };
        if k == 4 {
            s.morph.bars = 0;
            s.morph.shape = 255;
        } else {
            let bars = if s.morph.bars == 2 { 2 } else { 4 };
            let seed = s.seed;
            s.morph.shape(k, bars, seed);
        }
        s.touch();
    }

    // ---- MIX, BYPASS and new corners at the far right
    let cx0 = px0 + ps + 6;
    let cw = ST_X + SW - cx0;
    let mix = params.mix.value();
    let byp = params.bypass.value();
    let (kx, ky, kr) = (cx0 + cw / 2, y0 + 15, 12);
    let rk = hit(ui, "mix", cx0, y0, cw, 34);
    // a knob: ring of ticks, red arc for the amount
    for i in 0..=40 {
        let a = 0.75 * std::f32::consts::PI + i as f32 / 40.0 * 1.5 * std::f32::consts::PI;
        let on = (i as f32) / 40.0 <= mix;
        let (cxp, cyp) = (kx as f32 + a.cos() * kr as f32, ky as f32 + a.sin() * kr as f32);
        px.set(cxp.round() as i32, cyp.round() as i32, if on && !byp { RED } else { LGREY });
        let (cxq, cyq) = (kx as f32 + a.cos() * (kr - 1) as f32, ky as f32 + a.sin() * (kr - 1) as f32);
        if on && !byp {
            px.set(cxq.round() as i32, cyq.round() as i32, RED);
        }
    }
    for yy in -8..=8 {
        for xx in -8..=8 {
            let d = ((xx * xx + yy * yy) as f32).sqrt();
            if d <= 8.5 {
                px.set(kx + xx, ky + yy, if d > 7.5 { INK } else if 0.3 > bay(kx + xx, ky + yy) { GREY } else { WHITE });
            }
        }
    }
    let a = 0.75 * std::f32::consts::PI + mix * 1.5 * std::f32::consts::PI;
    px.line(kx as f32 + 0.5, ky as f32 + 0.5, kx as f32 + 0.5 + a.cos() * 7.0, ky as f32 + 0.5 + a.sin() * 7.0, if byp { GREY } else { RED });
    tm(px, kx as f32, (y0 + 31) as f32, format!("MIX {}", (mix * 100.0).round()), F::Tiny, WHITE, Al::C);
    if rk.hovered() {
        st.help = "MIX: dry / wet for everything (drag up / down, double click: 100)".into();
    }
    if rk.drag_started() {
        setter.begin_set_parameter(&params.mix);
    }
    if rk.dragged() {
        let v = (mix - rk.drag_delta().y / 2.0 / 80.0).clamp(0.0, 1.0);
        setter.set_parameter(&params.mix, v);
    }
    if rk.drag_stopped() {
        setter.end_set_parameter(&params.mix);
    }
    if rk.double_clicked() {
        set_f(setter, &params.mix, 1.0);
    }
    if btn(px, ui, st, "bypass", cx0, y0 + 38, cw, 11, if byp { "BYPASSED" } else { "BYPASS" }, if byp { Sty::BOn } else { Sty::B }, "BYPASS: the plugin is out, the dry signal passes (glides, no click)").clicked() {
        setter.begin_set_parameter(&params.bypass);
        setter.set_parameter(&params.bypass, !byp);
        setter.end_set_parameter(&params.bypass);
    }
    if btn(px, ui, st, "mroll", cx0, y0 + 53, cw, 10, "⚄ CORNERS", Sty::Chip, "⚄ CORNERS: new random settings in the four MORPH corners").clicked() {
        s.roll_corners();
    }
    let ml = if looping {
        if s.morph.shape != 255 {
            format!("{} {}", MSHAPES[s.morph.shape as usize % 4], s.morph.bars)
        } else {
            format!("LOOP {} BAR", s.morph.bars)
        }
    } else {
        "REC ●".to_string()
    };
    let blink = !looping && ((t * 2.0) as i32) % 2 == 0;
    tm(px, (cx0 + cw / 2) as f32, (y0 + 70) as f32, ml, F::Tiny, if blink { RED } else { WHITE }, Al::C);
    if looping && btn(px, ui, st, "mstop", cx0, y0 + 75, cw, 9, "■ STOP", Sty::Chip, "stop the morph loop, the dot stays where your hand left it").clicked() {
        s.morph.bars = 0;
        s.touch();
    }
}

// ------------------------------------------------------------------ the selected disc

#[allow(clippy::too_many_arguments)]
fn selected(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, eps: &HashMap<u32, [f32; 6]>, ab: usize, t: f32, vis: &Vis, l: Layer) {
    let (wx, wy) = (8, 129);
    window(px, wx, wy, 624, 265);
    let info = l.ty.info();
    px.fill(wx + 4, wy + 3, 5, 5, lcol(l.ty));
    px.rect(wx + 4, wy + 3, 5, 5, WHITE);
    let title = format!("{} {}", short(l.id), info.name);
    tm(px, (wx + 12) as f32, (wy + 6) as f32, &title, F::Label, WHITE, Al::L);
    let sub = format!("{} · stack {}", info.kind, l.stack + 1);
    tm(px, (wx + 14 + tw(&title, F::Label)) as f32, (wy + 6) as f32, &sub, F::Small, WHITE, Al::L);
    if l.ty == LType::Pit {
        let ax = wx + 20 + tw(&title, F::Label) + tw(&sub, F::Small);
        let lab = "ADVANCED ▸";
        if btn(px, ui, st, "advopen", ax, wy + 2, bw(lab, F::Small, 3), 8, lab, Sty::TOn, "ADVANCED: open the filter big. drag the peak of the curve: left/right FREQ, up/down RES").clicked() {
            st.adv = true;
        }
    }
    if l.ty == LType::Grab {
        let ax = wx + 20 + tw(&title, F::Label) + tw(&sub, F::Small);
        let lab = "ADVANCED ▸";
        if btn(px, ui, st, "advopen", ax, wy + 2, bw(lab, F::Small, 3), 8, lab, Sty::TOn, "ADVANCED: paint the 16 steps big, with ratchets").clicked() {
            st.adv = true;
        }
    }
    if l.ty == LType::Disc && l.dk.on {
        let ax = wx + 20 + tw(&title, F::Label) + tw(&sub, F::Small);
        let lab = "ADVANCED ▸";
        if btn(px, ui, st, "advopen", ax, wy + 2, bw(lab, F::Small, 3), 8, lab, Sty::TOn, "ADVANCED: open the disc big. the lasers, the disc type, groove and what one hit becomes").clicked() {
            st.adv = true;
        }
    }
    // title band chips, right to left
    let mut x = wx + 624 - 3;
    let chip = |px: &mut Px, st: &mut Ui, id: &str, label: &str, on: bool, help: &str, x: &mut i32| -> bool {
        let w = bw(label, F::Small, 3);
        *x -= w;
        let c = btn(px, ui, st, id, *x, wy + 2, w, 8, label, if on { Sty::TOn } else { Sty::T }, help).clicked();
        *x -= 2;
        c
    };
    if chip(px, st, "rem", "REMOVE", false, "remove this disc", &mut x) {
        s.remove(l.id);
    }
    if chip(px, st, "later", "▲ LATER", false, "later in the stack (one step up)", &mut x) {
        s.shift(l.id, 1);
    }
    if chip(px, st, "earlier", "▼ EARLIER", false, "earlier in the stack (one step down)", &mut x) {
        s.shift(l.id, -1);
    }
    if chip(px, st, "sright", "STACK ►", false, "move to the stack on the right", &mut x) {
        s.move_stack(l.id, 1);
    }
    if chip(px, st, "sleft", "◄ STACK", false, "move to the stack on the left", &mut x) {
        s.move_stack(l.id, -1);
    }
    x -= 4;
    if chip(px, st, "rands", "⚄ RANDOMIZE DISC", true, "RANDOMIZE DISC: new values, mode and mods for this disc", &mut x) {
        s.rand_layer(l.id, ab);
    }
    x -= 4;
    for (i, v) in VIEWS.iter().enumerate().rev() {
        if chip(px, st, &format!("view{i}"), v, s.view as usize == i, "how the disc is seen: from the side, very close, or from above", &mut x) {
            s.view = i as u8;
            s.touch();
        }
    }
    tm(px, (x - 2) as f32, (wy + 6) as f32, "VIEW", F::Small, WHITE, Al::R);
    x -= 26;
    tm(px, x as f32, (wy + 6) as f32, if ab == 0 { "EDITING CALL A" } else { "EDITING RESPONSE B" }, F::Small, WHITE, Al::R);
    layer_mix(px, ui, st, s, l.id, x - tw("EDITING RESPONSE B", F::Small) - 8, wy + 2);

    // ---- three group boxes: LAYER | MODE | INTERFERENCE
    let (ry, rh) = (ROW_Y, ROW_H);
    let group = |px: &mut Px, x: i32, w: i32, title: &str, bg: u8| {
        px.fill(x, ry + 4, w, rh - 4, bg);
        px.rect(x, ry + 4, w, rh - 4, INK);
        let tw0 = tw(title, F::Tiny) + 6;
        px.fill(x + 4, ry, tw0, 8, INK);
        tm(px, (x + 4 + tw0 / 2) as f32, (ry + 4) as f32, title, F::Tiny, WHITE, Al::C);
    };
    group(px, 10, 230, "LAYER", WIN);
    let mname = format!("{} MODE · {}", info.name, if ab == 0 { "A" } else { "B" });
    group(px, 244, 140, &mname, DGREY);
    group(px, 388, 241, "INTERFERENCE", PANEL);

    // the layer types: little screens drawn like the displays below
    let mut x = 13;
    let mut on_x = 13;
    for &ty in TYPES.iter() {
        let on = ty == l.ty;
        let (tx, ty0, tw0, th0) = (x, ry + 9, 26, rh - 11);
        let r = hit(ui, ("ty", ty as u8), tx, ty0, tw0, th0);
        let hov = r.hovered();
        let lc = lcol(ty);
        if on {
            on_x = tx;
            px.fill(tx, ty0, tw0, th0, lc);
            px.rect(tx, ty0, tw0, th0, INK);
            px.rect(tx + 1, ty0 + 1, tw0 - 2, th0 - 2, INK);
        } else {
            px.fill(tx + 1, ty0 + 1, tw0, th0, INK);
            px.fill(tx, ty0, tw0, th0, if hov { WHITE } else { CHIP });
            px.rect(tx, ty0, tw0, th0, INK);
            px.tone(tx + 1, ty0 + th0 - 3, tw0 - 2, 2, 0.5, lc);
        }
        let (sx, sy, sw, sh) = (tx + 3, ty0 + 2, tw0 - 6, 14);
        px.fill(sx, sy, sw, sh, WHITE);
        px.rect(sx, sy, sw, sh, if on { RED } else { INK });
        type_icon(px, ty, sx + 1, sy + 1, sw - 2, sh - 2, if on || hov { t } else { 0.0 });
        tm(px, tx as f32 + tw0 as f32 / 2.0, (ty0 + 20) as f32, ty.info().name, F::Micro, if on { WHITE } else { INK }, Al::C);
        if hov {
            st.help = format!("{} ({}): {}", ty.info().name, ty.info().kind, ty.info().help);
        }
        if r.clicked() && !on {
            s.set_type(l.id, ty);
        }
        x += 28;
    }
    let _ = on_x;

    // ---- the modes: a disc changer. the chosen disc pops up and spins
    if let Some(m) = mode_tray(px, ui, st, 244, ry + 4, 140, rh - 4, &l, ab, t, l.modes()) {
        if let Some(lm) = s.find_mut(l.id) {
            lm.mode[ab] = m as u8;
        }
        s.touch();
    }

    // ---- interference, small: who is linked to this disc. click = the detail view
    let ix = 392;
    let mine: Vec<Link> = s.links.iter().filter(|c| c.dst == l.id || c.src == l.id).copied().collect();
    let all = s.links.len();
    let open = hit(ui, "interopen", 388, ry + 4, 241, rh - 4);
    let hov = open.hovered();
    if hov {
        px.rect(389, ry + 5, 239, rh - 6, RED);
        st.help = "INTERFERENCE: click to see every link, the discs side by side, and what each one does over a bar".into();
    }
    if open.clicked() {
        st.inter_open = true;
    }
    if mine.is_empty() {
        tm(px, ix as f32, (ry + 15) as f32, "this disc is not linked.", F::Small, INK, Al::L);
        tm(px, ix as f32, (ry + 24) as f32, format!("{} links in this sound · click to open", all), F::Tiny, TXT2, Al::L);
    }
    for (n, c) in mine.iter().take(3).enumerate() {
        let ly = ry + 8 + n as i32 * 9;
        let mut lx = ix;
        let into = c.dst == l.id;
        for (k, id) in [c.src, c.dst].iter().enumerate() {
            let o = s.find(*id).copied();
            let lab = o.map(|o| short(o.id)).unwrap_or_default();
            let me = *id == l.id;
            let w = tw(&lab, F::Tiny) + 7;
            px.fill(lx, ly, w, 7, if me { INK } else { WHITE });
            px.rect(lx, ly, w, 7, INK);
            if let Some(o) = o {
                px.fill(lx + 1, ly + 1, 2, 5, lcol(o.ty));
            }
            tm(px, (lx + 4) as f32, (ly + 4) as f32, lab, F::Tiny, if me { WHITE } else { INK }, Al::L);
            lx += w;
            if k == 0 {
                // the op on a little wire
                px.hline(lx, lx + 22, ly + 3, RED);
                let o = OPS[c.op as usize % OPS.len()];
                let ow = tw(o, F::Tiny) + 4;
                px.fill(lx + 11 - ow / 2, ly, ow, 7, RED);
                tm(px, (lx + 11) as f32, (ly + 4) as f32, o, F::Tiny, WHITE, Al::C);
                px.set(lx + 21, ly + 2, RED);
                px.set(lx + 21, ly + 4, RED);
                lx += 23;
            }
        }
        let pn = if is_val(c.op) { s.find(c.dst).map(|o| o.ty.info().params[c.pi as usize % 6]).unwrap_or("") } else { "AUDIO" };
        tm(px, (lx + 3) as f32, (ry + 12 + n as i32 * 9) as f32, format!("{pn} {}%", (c.amt * 100.0).round()), F::Tiny, if into { RED } else { TXT2 }, Al::L);
        // a live level dot
        let lv = vis.lvl_of(c.src).clamp(0.0, 1.0);
        let dx = 588;
        px.rect(dx, ly + 1, 30, 5, INK);
        px.fill(dx + 1, ly + 2, (lv * 28.0).round() as i32, 3, if into { RED } else { GREY });
    }
    if mine.len() > 3 {
        tm(px, 626.0, (ry + 33) as f32, format!("+{}", mine.len() - 3), F::Tiny, RED, Al::R);
    }
    let ow = tw("OPEN ▸", F::Tiny) + 6;
    px.fill(625 - ow, ry, ow, 8, if hov { RED } else { INK });
    tm(px, (625 - ow / 2) as f32, (ry + 4) as f32, "OPEN ▸", F::Tiny, WHITE, Al::C);

    let e = eps.get(&l.id).copied().unwrap_or(l.p[ab]);
    st.hurt_sel = vis.hurt_of(l.id);
    big_disc(px, st, s, &l, &e, ab, t);
    // a disc is CLASSIC (the delay from 0.1, its modes CLEAN DIGI DIRTY SEEK) or
    // SPIRAL (three lasers); ADVANCED opens the spiral (or a PIT's filter) big
    {
        let (bx, by) = (ST_X + SW - 4, BG_Y + 4);
        // 0.5: every type has its ADVANCED page
        let has_adv = true;
        let mut x = bx;
        if has_adv {
            let lab = "ADVANCED ▸";
            let w = bw(lab, F::Label, 8);
            x -= w;
            let r = hit(ui, "advbig", x, by, w, 15);
            let hot = r.hovered();
            px.fill(x + 2, by + 2, w, 15, INK);
            px.fill(x, by, w, 15, if hot { REDH } else { RED });
            px.rect(x, by, w, 15, INK);
            tm(px, (x + w / 2) as f32, (by + 8) as f32, lab, F::Label, WHITE, Al::C);
            if hot {
                st.help = adv::adv_help(&l).into();
            }
            if r.clicked() {
                st.adv = true;
            }
            x -= 6;
        }
        if l.ty == LType::Disc {
            for (i, (lab, help)) in [("SPIRAL", "SPIRAL: the disc with three lasers (CD-R, DVD, MINIDISC, SCRATCHED, BURNT). opens in ADVANCED"), ("CLASSIC", "CLASSIC: the first delay, with its modes CLEAN, DIGI, DIRTY and SEEK")].iter().enumerate() {
                let w = bw(lab, F::Small, 4);
                x -= w;
                let on = (i == 0) == l.dk.on;
                if btn(px, ui, st, &format!("eng{i}"), x, by + 3, w, 10, lab, if on { Sty::ChipRed } else { Sty::Chip }, help).clicked() && !on {
                    s.set_disc_engine(l.id, i == 0);
                }
                x -= 2;
            }
        }
    }
    settings(px, ui, st, s, &l, &e, ab, t, vis);
    // the mod sources open big
    let (ox, oy) = (ST_X + RX + 24, SE_Y + 2);
    let lab = "EDIT MODS ▸";
    let w = bw(lab, F::Tiny, 3);
    if btn(px, ui, st, "modopen", ox, oy, w, 9, lab, Sty::ChipRed, "EDIT MODS: the five sources big: LFO shapes, rates, phase, the 16 steps, FOLLOW and DICE").clicked() {
        st.mod_open = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn big_disc(px: &mut Px, st: &mut Ui, s: &State, l: &Layer, ep: &[f32; 6], ab: usize, t: f32) {
    let md = mode_name(l, ab);
    let rot = st.rot.get(&l.id).copied().unwrap_or(0.0);
    st.seen_gen = st.seen_gen.wrapping_add(1).max(1);
    let gen = st.seen_gen;
    {
        let mut b = Sub::new(px, ST_X, BG_Y, SW, TH);
        for y in 0..TH {
            for x in 0..SW {
                b.seti(x, y, if x % 8 == 4 && y % 8 == 4 { DOT } else { WELL });
            }
        }
        // cx, cy, rx, ry, thickness, track 0, track 1, laser angle
        let v: (i32, i32, i32, i32, i32, f32, f32, f32) = [(308, 22, 400, 46, 12, 0.12, 0.975, 1.15), (308, -76, 900, 122, 30, 0.6, 0.95, 1.45), (308, 38, 330, 330, 0, 0.14, 0.96, 0.35)][(s.view as usize).min(2)];
        disc(&mut b, v.0, v.1, v.2, v.3, v.4, l, md, rot, ep, t, INK, false, true);
        let crack = ((st.depth - 0.7) / 0.3).clamp(0.0, 1.0);
        view::cracks(&mut b, v.0, v.1, v.2, v.3, l.seed, crack, st.hurt_sel, rot, t, WELL);
        let tr = v.5 + (v.6 - v.5) * ep[0];
        let n = if s.view == 1 { 9000 } else { 4000 };
        let seen = &mut st.seen;
        let mut mark = |b: &mut Sub, x: i32, y: i32, ink: bool| {
            if x < 0 || x >= SW || y < 0 || y >= TH {
                return;
            }
            let k = (y * SW + x) as usize;
            if seen[k] == gen {
                return;
            }
            seen[k] = gen;
            if ink {
                b.seti(x, y, INK);
            } else {
                b.diff(x, y);
            }
        };
        for i in 0..n {
            let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
            let x = (v.0 as f32 + a0.cos() * v.2 as f32 * tr).round() as i32;
            let y = (v.1 as f32 + a0.sin() * v.3 as f32 * tr).round() as i32;
            mark(&mut b, x, y, false);
            mark(&mut b, x, y + 1, false);
            mark(&mut b, x, y + 2, true);
        }
        let lx = v.0 as f32 + v.7.cos() * v.2 as f32 * tr;
        let ly = (v.1 as f32 + v.7.sin() * v.3 as f32 * tr).max(2.0);
        // the laser sled
        for w in 0..3 {
            let (x0, y0, x1, y1) = (lx.round() as i32 + w, ly.round() as i32, (lx + 46.0).round() as i32 + w, TH - 1);
            let nn = (x1 - x0).abs().max((y1 - y0).abs());
            for j in 0..=nn {
                let x2 = (x0 as f32 + (x1 - x0) as f32 * j as f32 / nn as f32).round() as i32;
                let y2 = (y0 as f32 + (y1 - y0) as f32 * j as f32 / nn as f32).round() as i32;
                mark(&mut b, x2, y2, w == 2);
            }
        }
        for y in -3..=3 {
            for x in -3..=3 {
                b.set(lx + x as f32, ly + y as f32, if x == -3 || x == 3 || y == -3 || y == 3 { INK } else { RED });
            }
        }
        // the type label
        let info = l.ty.info();
        let sub = format!("{} · {} · {} · VIEW {}", short(l.id), md, if ab == 0 { "A" } else { "B" }, VIEWS[(s.view as usize).min(2)]);
        let w = (tw(info.name, F::Big) as f32 * 2.0).max(tw(&sub, F::Small) as f32 * 2.0) + 30.0;
        let ly0 = (TH * 2 - 56) as f32;
        b.rc(8.0, ly0, w, 48.0, PANEL);
        b.rc(8.0, ly0, w, 2.0, INK);
        b.rc(8.0, ly0 + 46.0, w, 2.0, INK);
        b.rc(8.0, ly0, 6.0, 48.0, lcol(l.ty));
        b.tt(20.0, ly0, info.name, F::Big, INK, Al::L);
        b.tt(20.0, ly0 + 30.0, sub, F::Small, RED, Al::L);
        let v0 = if l.ty == LType::Disc { time_label(l, ep[0]) } else { format!("{}", (ep[0] * 100.0).round()) };
        let lbl = format!("LASER READS {} {}", info.params[0], v0);
        let lw = tw(&lbl, F::Small) as f32 * 2.0 + 10.0;
        b.rc(1222.0 - lw, ly0 + 32.0, lw, 16.0, RED);
        b.tt(1217.0, ly0 + 33.0, lbl, F::Small, WHITE, Al::R);
    }
    // the mode, big, next to the type name
    let info = l.ty.info();
    let ix = ST_X + 10 + tw(info.name, F::Big) + 4;
    let iy = BG_Y + TH - 27;
    view::icon_w(px, mode_icon(md), ix as f32, iy as f32, 22.0, 13.0, RED, 2.5);
    px.rect(ST_X - 1, BG_Y - 1, SW + 2, TH + 2, INK);
}

fn time_label(l: &Layer, e: f32) -> String {
    if l.sync && l.ty == LType::Disc && l.dk.on {
        SPINS[spin_idx(e)].to_string()
    } else if l.sync {
        DIVS[div_idx(e)].to_string()
    } else {
        format!("{:.0}ms", free_ms(e))
    }
}

#[allow(clippy::too_many_arguments)]
fn settings(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, ep: &[f32; 6], ab: usize, t: f32, vis: &Vis) {
    let info = l.ty.info();
    let md = mode_name(l, ab);
    let p = l.p[ab];
    let now = st.last_t;
    let hot_pi = match st.hot {
        Some((pi, until)) if now < until => Some(pi),
        _ => None,
    };
    // the real signal of this layer over the last bar
    let win: Vec<f32> = (0..WAVE).map(|i| vis.wave_in[i].load(Ordering::Relaxed)).collect();
    let wout: Vec<f32> = (0..WAVE).map(|i| vis.wave_out[i].load(Ordering::Relaxed)).collect();
    let pk = win.iter().chain(wout.iter()).fold(0.0f32, |a, &b| a.max(b));
    st.norm += (pk.max(0.05) - st.norm) * 0.05;
    let nrm = st.norm.max(0.05);
    let play = ((vis.beat() / 4.0).rem_euclid(1.0) * WAVE as f64) as usize % WAVE;
    let stack = s.stacks()[l.stack as usize].clone();
    let below: Vec<String> = stack.iter().take_while(|&&id| id != l.id).map(|&id| s.find(id).map(|o| format!("{} {}", short(o.id), o.ty.info().name)).unwrap_or_default()).collect();
    let in_label = if below.is_empty() { "your loop".to_string() } else { format!("loop ▸ {}", below.join(" ▸ ")) };
    {
        let mut b = Sub::new(px, ST_X, SE_Y, SW, GH);
        b.rect(0, 0, SW, GH, PANEL);
        let ia_at = |x: f32| -> f32 {
            let q = x.rem_euclid(1.0) * WAVE as f32;
            let i0 = q.floor() as usize % WAVE;
            let fr = q - q.floor();
            (win[i0] * (1.0 - fr) + win[(i0 + 1) % WAVE] * fr) / nrm
        };
        let ep2 = hot_pi.map(|pi| {
            let mut e2 = *ep;
            e2[pi] = (e2[pi] + if e2[pi] > 0.85 { -0.15 } else { 0.15 }).clamp(0.0, 1.0);
            e2
        });
        let cy = (MVY + MVH / 2) as f32;
        let hh = (MVH / 2 - 3) as f32;
        b.boxo(MVX, MVY, MVW, MVH, INK);
        b.line((MVX + 2) as f32, (cy - hh * 0.8).round(), (MVX + MVW - 3) as f32, (cy - hh * 0.8).round(), GREY, 4, 0);
        b.line((MVX + 2) as f32, (cy + hh * 0.8).round(), (MVX + MVW - 3) as f32, (cy + hh * 0.8).round(), GREY, 4, 0);
        let (mut prev_t, mut prev_b): (Option<f32>, Option<f32>) = (None, None);
        for x in (MVX + 2)..(MVX + MVW - 2) {
            let k = ((x - MVX - 2) as usize * WAVE / (MVW - 4) as usize).min(WAVE - 1);
            let xx = k as f32 / WAVE as f32;
            let ia = (win[k] / nrm).min(1.1);
            let oa = (wout[k] / nrm).min(1.1);
            if x % 2 == 0 {
                b.l(x as f32, (cy - ia * hh).round(), x as f32, (cy + ia * hh).round(), LGREY);
            }
            let yt = (cy - oa * hh).round();
            let yb = (cy + oa * hh).round();
            for y in (yt as i32)..=(yb as i32) {
                if 0.32 > bay(x, y) {
                    b.seti(x, y, INK);
                }
            }
            if oa > ia + 0.06 {
                let ya = (cy - ia * hh).round() as i32;
                for y in (yt as i32)..ya {
                    if 0.3 > bay(x + 1, y) {
                        b.seti(x, y, RED);
                    }
                }
            }
            if let Some(e2) = ep2.as_ref() {
                let m1 = out_amp(l, md, ep, xx, t, &ia_at);
                let m2 = out_amp(l, md, e2, xx, t, &ia_at);
                let ob = (oa + (m2 - m1)).clamp(0.0, 1.1);
                if (ob - oa).abs() > 0.015 {
                    let y1 = (cy - oa.max(ob) * hh).round() as i32;
                    let y2 = (cy - oa.min(ob) * hh).round() as i32;
                    for y in y1..=y2 {
                        if 0.65 > bay(x, y) {
                            b.seti(x, y, RED);
                            b.seti(x, 2 * cy.round() as i32 - y, RED);
                        }
                    }
                    b.set(x as f32, (cy - ob * hh).round(), RED);
                    b.set(x as f32, (cy + ob * hh).round(), RED);
                }
            }
            let hot = if oa > 0.92 { RED } else { INK };
            if let (Some(pt), Some(pb)) = (prev_t, prev_b) {
                b.l((x - 1) as f32, pt, x as f32, yt, hot);
                b.l((x - 1) as f32, pb, x as f32, yb, hot);
            }
            prev_t = Some(yt);
            prev_b = Some(yb);
        }
        // the laser reads here (the playhead of the bar)
        let read_x = MVX + 2 + (play * (MVW - 4) as usize / WAVE) as i32;
        for y in (MVY + 1)..(MVY + MVH - 1) {
            b.diff(read_x, y);
            b.diff(read_x + 1, y);
        }
        b.rect(read_x - 2, MVY + 1, 6, 3, RED);
        b.l(0.0, cy, MVX as f32, cy, INK);
        b.l((MVX + MVW) as f32, cy, (MVX + MVW + 4) as f32, cy, INK);

        // the six parameter cells
        let mut tags: Vec<(f32, f32, String)> = Vec::new();
        let msh = morph_shift(l, ab, [vis.mpos[0].load(Ordering::Relaxed), vis.mpos[1].load(Ordering::Relaxed)]);
        for pi in 0..6 {
            let cx = CX0 + pi as i32 * CSTEP;
            b.line((cx + CW / 2) as f32, (MVY + MVH) as f32, (cx + CW / 2) as f32, (CVY - 2) as f32, GREY, 2, 0);
            b.rect(cx + CW / 2 - 1, MVY + MVH - 1, 3, 3, INK);
            let pk = st.peek_last;
            let peeked = pk.param == Some(pi)
                || pk.src.is_some_and(|r| r < 5 && l.mods[pi].src as usize == r + 1)
                || (pk.src == Some(5) && pk.param.is_none() && s.links.iter().any(|k| k.dst == l.id && is_val(k.op) && k.pi as usize == pi));
            let hot = hot_pi == Some(pi) || peeked;
            b.boxo(cx, CVY, CW, CVH, if hot { RED } else { INK });
            if hot {
                b.boxo(cx - 1, CVY - 1, CW + 2, CVH + 2, RED);
            }
            {
                let mut c = Cell { b: &mut b, px: cx, cvy: CVY, cw: CW, cvh: CVH };
                kind(&mut c, info.kinds[pi], ep[pi], t, l);
            }
            // what moves this value, written on the display itself
            let m = l.mods[pi];
            if m.src > 0 {
                let tag = MOD_TAGS[(m.src - 1) as usize % 5];
                let w = tw(tag, F::Tiny) + 4;
                b.rect(cx + CW - 1 - w, CVY + 1, w, 7, if m.d < 0.0 { RED } else { INK });
                tags.push(((cx + CW - 1 - w) as f32 + w as f32 / 2.0, (CVY + 4) as f32, tag.to_string()));
            }
            if msh[pi].abs() > 0.01 {
                let tag = format!("MORPH {:+}", (msh[pi] * 100.0).round());
                let w = tw(&tag, F::Tiny) + 4;
                b.rect(cx + 1, CVY + CVH - 8, w, 7, RED);
                tags.push(((cx + 1) as f32 + w as f32 / 2.0, (CVY + CVH - 5) as f32, tag));
            }
            if let Some(k) = s.links.iter().find(|k| k.dst == l.id && is_val(k.op) && k.pi as usize == pi) {
                let tag = format!("{} FLW", short(k.src));
                let w = tw(&tag, F::Tiny) + 4;
                b.rect(cx + 1, CVY + 1, w, 7, RED);
                tags.push(((cx + 1) as f32 + w as f32 / 2.0, (CVY + 4) as f32, tag));
            }
            let by = CVY + CVH + 3;
            for x in cx..cx + CW {
                b.seti(x, by, if x % 2 == 1 { GREY } else { PANEL });
            }
            let bx = cx + (p[pi] * (CW - 2) as f32).round() as i32;
            let ex = cx + (ep[pi] * (CW - 2) as f32).round() as i32;
            for y in (by - 2)..=(by + 2) {
                b.seti(ex, y, RED);
                b.seti(ex + 1, y, RED);
                b.seti(bx, y, INK);
            }
            let m = l.mods[pi];
            if m.src > 0 {
                // the mod range, right on the value (Serum's ring, flat)
                let span = (CW - 2) as f32;
                let x0 = cx + (p[pi] * span).round() as i32;
                let x1 = cx + ((p[pi] + m.d * 0.5).clamp(0.0, 1.0) * span).round() as i32;
                b.rect(x0.min(x1), by + 3, (x1 - x0).abs().max(1), 2, RED);
                b.rect(x1 - 1, by + 2, 3, 4, INK);
                b.seti(x1, by + 3, RED);
                b.seti(x1, by + 4, RED);
                let mv = vis.modv[(m.src - 1) as usize].load(Ordering::Relaxed) * m.d;
                let my = (CVY as f32 + CVH as f32 / 2.0 - mv * (CVH as f32 / 2.0 - 3.0)).round() as i32;
                b.rect(cx + CW - 5, my - 1, 3, 3, RED);
                b.line((cx + CW + 1) as f32, (CVY + 2) as f32, (cx + CW + 1) as f32, (CVY + CVH - 3) as f32, GREY, 2, 0);
            }
        }
        // the mod side
        let mut chips: Vec<(f32, f32, String, u8)> = Vec::new();
        let mut hints: Vec<(f32, f32, &str)> = Vec::new();
        b.l((RX - 5) as f32, 2.0, (RX - 5) as f32, (GH - 3) as f32, INK);
        for r in 0..6 {
            let ry = ROWY + r * ROWH;
            b.line(RX as f32, (ry + ROWH - 1) as f32, (SW - 3) as f32, (ry + ROWH - 1) as f32, LGREY, 2, 0);
            b.boxo(RVX, ry + 1, RVW, ROWH - 3, INK);
            if r < 5 {
                let h = &st.hist[r as usize];
                mod_disp(&mut b, r as usize, RVX + 1, ry + 2, RVW - 2, ROWH - 5, h, &s.ms.steps, vis.step.load(Ordering::Relaxed));
            } else {
                // the interference row: the levels of the other layers, live
                let others: Vec<&Layer> = s.layers.iter().filter(|o| o.id != l.id).collect();
                let n = others.len().max(1) as i32;
                for (k, o) in others.iter().enumerate() {
                    let x0 = RVX + 2 + k as i32 * (RVW - 4) / n;
                    let w = ((RVW - 4) / n - 1).max(1);
                    let lv = vis.lvl_of(o.id).clamp(0.0, 1.0);
                    let h = ((ROWH - 7) as f32 * lv).round() as i32;
                    for y in 0..h {
                        for x in 0..w {
                            if 0.55 > bay(x0 + x, y) || y == h - 1 {
                                b.seti(x0 + x, ry + ROWH - 4 - y, lcol(o.ty));
                            }
                        }
                    }
                }
            }
            // the handle: grab it and drop it on a value
            let dragging = st.mdrag == Some(r as usize);
            let (hx, hy) = (HDX, ry + 2);
            b.rect(hx, hy, 8, ROWH - 5, if dragging { RED } else { INK });
            // a grip: two columns of dots
            for gy in 0..4 {
                b.seti(hx + 2, hy + 2 + gy * 2, WHITE);
                b.seti(hx + 5, hy + 2 + gy * 2, WHITE);
            }
            // where this source goes, with how much
            for (k, d) in dests(s, l, r as usize).iter().take(3).enumerate() {
                let (cx2, cy2) = (CHX + k as i32 * 30, ry + 2);
                let peek = st.peek_last.param == Some(d.0) && st.peek_last.src == Some(r as usize);
                let col = if r == 5 { RED } else if d.1 < 0.0 { RED } else { INK };
                b.rect(cx2, cy2, 28, 13, if peek { RED } else { WHITE });
                b.boxo(cx2, cy2, 28, 13, col);
                // amount: bipolar from the middle for mods, from the left for links
                let (y0, wd) = (cy2 + 9, 24);
                for x in 0..wd {
                    b.seti(cx2 + 2 + x, y0 + 1, if x % 2 == 0 { GREY } else { if peek { RED } else { WHITE } });
                }
                if r == 5 {
                    let f = (d.1 * wd as f32).round() as i32;
                    b.rect(cx2 + 2, y0, f, 2, RED);
                } else {
                    let mid = cx2 + 2 + wd / 2;
                    let f = (d.1 * (wd / 2) as f32).round() as i32;
                    b.rect(mid.min(mid + f), y0, f.abs().max(1), 2, col);
                    b.seti(mid, y0 - 1, INK);
                }
                chips.push(((cx2 * 2 + 28) as f32, ((cy2 + 4) * 2) as f32, d.2.clone(), if peek { WHITE } else { col }));
            }
            let nd = dests(s, l, r as usize).len();
            if nd == 0 {
                hints.push((((CHX + 2) * 2) as f32, ((ry + 8) * 2) as f32, if r == 5 { "◂ drag onto a value" } else { "◂ drag onto a value" }));
            } else if nd > 3 {
                hints.push((((SW - 4) * 2) as f32, ((ry + 15) * 2) as f32, "+more"));
            }
        }
        // texts
        b.tc(8.0, 12.0, format!("{} · {}", info.name, md), F::Small, INK, Al::L);
        b.tc(150.0, 12.0, format!("IN (grey): {in_label}   ·   OUT (black)   ·   red = what you are changing"), F::Small, DGREY, Al::L);
        for pi in 0..6 {
            let x0 = ((CX0 + pi as i32 * CSTEP) * 2) as f32;
            let name = if l.ty == LType::Disc && pi == 0 { format!("TIME·{}", if l.sync { "SYNC" } else { "MS" }) } else { info.params[pi].to_string() };
            b.tc(x0 + CW as f32, (CNY * 2 + 10) as f32, name, F::Small, INK, Al::C);
            let vv = if info.kinds[pi] == Kind::Radius { time_label(l, ep[pi]) } else { format!("{}", (ep[pi] * 100.0).round()) };
            let dd = ((ep[pi] - p[pi]) * 100.0).round() as i32;
            let txt = if dd != 0 { format!("{vv} {}{dd}", if dd > 0 { "+" } else { "" }) } else { vv };
            b.tc(x0 + CW as f32, ((CVY + CVH + 11) * 2) as f32, txt, F::Mono, if dd != 0 { RED } else { INK }, Al::C);
        }
        for (x, y, tag) in tags.iter() {
            b.tc(x * 2.0, y * 2.0, tag.clone(), F::Tiny, WHITE, Al::C);
        }
        b.tc((RX * 2) as f32, 12.0, "MOD", F::Small, INK, Al::L);
        b.tc((HDX * 2) as f32, 12.0, "drag a grip onto a value", F::Tiny, DGREY, Al::L);
        for (x, y, txt, c) in chips.iter() {
            b.tc(*x, *y, txt.clone(), F::Tiny, *c, Al::C);
        }
        for (x, y, txt) in hints.iter() {
            b.tc(*x, *y, *txt, F::Tiny, GREY, if *txt == "+more" { Al::R } else { Al::L });
        }
        // cables: from the hovered source to every value it moves
        if let Some(r) = st.peek_last.src {
            let ry = ROWY + r as i32 * ROWH + ROWH / 2;
            b.rect(RX - 7, ry - 2, 4, 5, RED);
            for pi in 0..6 {
                let on = if r < 5 { l.mods[pi].src as usize == r + 1 } else { s.links.iter().any(|k| k.dst == l.id && is_val(k.op) && k.pi as usize == pi) };
                if on && st.peek_last.param.is_none_or(|q| q == pi) {
                    let tx = CX0 + pi as i32 * CSTEP + CW - 4;
                    b.line((RX - 6) as f32, ry as f32, tx as f32, (CVY - 1) as f32, RED, 4, (-t * 24.0).floor() as i32);
                    b.rect(tx - 1, CVY - 3, 3, 3, RED);
                }
            }
        }
        let rows = ["LFO1", "LFO2", "STEP", "FOLLOW", "DICE", "LINKS"];
        for (r, name) in rows.iter().enumerate() {
            let ry2 = ((ROWY + r as i32 * ROWH) * 2) as f32;
            b.tc((RX * 2) as f32, ry2 + 12.0, *name, F::Small, if r == 5 { RED } else { INK }, Al::L);
            let sub = match r {
                0 | 1 => format!("{} {}", SHAPES[s.ms.lfo[r].shape as usize % 5], LFO_DIVS[lfo_idx(s.ms.lfo[r].rate)]),
                2 => format!("{}", STEP_DIVS[step_idx(s.ms.step_rate)]),
                3 => format!("sens {}", (s.ms.follow * 100.0).round()),
                4 => format!("{}", DICE_DIVS[dice_idx(s.ms.dice_rate)]),
                _ => String::new(),
            };
            if !sub.is_empty() {
                b.tc((RX * 2) as f32, ry2 + 25.0, sub, F::Tiny, DGREY, Al::L);
            }
        }
    }
    px.rect(ST_X - 1, SE_Y - 1, SW + 2, GH + 2, INK);
    if let (Some(r), Some((mx, my))) = (st.mdrag, st.mdrag_at) {
        let (hx, hy) = ((ST_X + HDX + 4) as f32, (SE_Y + ROWY + r as i32 * ROWH + ROWH / 2) as f32);
        px.line_d(hx, hy, mx, my, RED, 4, (-t * 24.0).floor() as i32);
        px.line_d(hx + 1.0, hy, mx + 1.0, my, RED, 4, (-t * 24.0).floor() as i32);
        px.fill(mx as i32 - 2, my as i32 - 2, 5, 5, RED);
        px.rect(mx as i32 - 3, my as i32 - 3, 7, 7, INK);
    }

    // ---- interaction in the panel
    for pi in 0..6 {
        let cx = ST_X + CX0 + pi as i32 * CSTEP;
        let r = hit(ui, ("cell", pi), cx, SE_Y + CNY, CW, GH - CNY - 2);
        if r.hovered() {
            st.peek.param = Some(pi);
            st.help = format!("{}   ·   drag up / down{}", info.phelp[pi], if l.ty == LType::Disc && pi == 0 { "   ·   click the name: SYNC / MS" } else { "" });
        }
        if r.drag_started() {
            st.drag = Some((l.id, ab, pi));
        }
        if r.dragged() {
            if let Some((id, dab, dpi)) = st.drag {
                if let Some(lm) = s.find_mut(id) {
                    let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
                    lm.p[dab][dpi] = (lm.p[dab][dpi] - r.drag_delta().y / 120.0 * fine).clamp(0.0, 1.0);
                    s.touch();
                }
                st.hot = Some((dpi, now + 99.0));
            }
        }
        if r.drag_stopped() {
            st.drag = None;
            st.hot = Some((pi, now + 1.5));
        }
        if r.clicked() {
            let py = r.interact_pointer_pos().map(|p| p.y / 2.0).unwrap_or(0.0);
            if l.ty == LType::Disc && pi == 0 && py < (SE_Y + CNY + 10) as f32 {
                if let Some(lm) = s.find_mut(l.id) {
                    lm.sync = !lm.sync;
                }
                s.touch();
            }
            st.hot = Some((pi, now + 1.5));
        }
        if r.double_clicked() {
            if let Some(lm) = s.find_mut(l.id) {
                lm.p[ab][pi] = 0.5;
            }
            s.touch();
        }
    }
    for r in 0..5 {
        let ry = SE_Y + ROWY + r * ROWH;
        // the source itself: drag = rate, click = shape / new steps / new dice
        let rr = hit(ui, ("src", r), ST_X + RX, ry, HDX - RX - 1, ROWH);
        if rr.hovered() {
            st.peek.src = Some(r as usize);
            st.help = match r {
                0 | 1 => format!("{}: drag = rate (synced), click = shape", SRCS[r as usize]),
                2 => "STEP: 16 steps, drag = rate, click = new steps".into(),
                3 => "FOLLOW: the loudness of your input, drag = sensitivity".into(),
                _ => "DICE: a new random value on the grid, drag = rate, click = new dice".into(),
            };
        }
        if rr.dragged() {
            let d = -rr.drag_delta().y / 150.0;
            let ms = &mut s.ms;
            match r {
                0 | 1 => ms.lfo[r as usize].rate = (ms.lfo[r as usize].rate + d).clamp(0.0, 1.0),
                2 => ms.step_rate = (ms.step_rate + d).clamp(0.0, 1.0),
                3 => ms.follow = (ms.follow + d).clamp(0.0, 1.0),
                _ => ms.dice_rate = (ms.dice_rate + d).clamp(0.0, 1.0),
            }
            s.touch();
        }
        if rr.clicked() {
            match r {
                0 | 1 => {
                    let sh = &mut s.ms.lfo[r as usize].shape;
                    *sh = (*sh + 1) % 5;
                }
                2 => {
                    let mut rn = s.next_seed();
                    let sd = (rn.f() * 99999.0) as u32;
                    s.ms.reseed(sd);
                }
                4 => s.ms.dice_seed = s.ms.dice_seed.wrapping_add(1),
                _ => {}
            }
            s.touch();
        }
    }
    let lr = hit(ui, "layersrow", ST_X + RX, SE_Y + ROWY + 5 * ROWH, HDX - RX - 1, ROWH);
    if lr.hovered() {
        st.peek.src = Some(5);
        st.help = "LINKS: the bars are how loud the other layers are. a link turns that loudness into a value here".into();
    }
    // handles: drag a source onto a value
    for r in 0..6usize {
        let ry = SE_Y + ROWY + r as i32 * ROWH;
        let h = hit(ui, ("mh", r), ST_X + HDX, ry + 2, 8, ROWH - 5);
        if h.hovered() {
            st.peek.src = Some(r);
            st.help = format!("drag {} onto one of the six values", if r == 5 { "a LINK (the loudest other layer)".to_string() } else { SRCS[r].to_string() });
        }
        if h.drag_started() {
            st.mdrag = Some(r);
        }
        if h.dragged() {
            st.peek.src = Some(r);
            if let Some(pos) = h.interact_pointer_pos() {
                st.mdrag_at = Some((pos.x / 2.0, pos.y / 2.0));
                if let Some(pi) = cell_at(pos.x / 2.0, pos.y / 2.0) {
                    st.peek.param = Some(pi);
                }
            }
        }
        if h.drag_stopped() {
            if let Some(pi) = st.mdrag_at.and_then(|(x, y)| cell_at(x, y)) {
                if r < 5 {
                    if let Some(lm) = s.find_mut(l.id) {
                        lm.mods[pi] = Route { src: (r + 1) as u8, d: 0.5 };
                    }
                } else if !s.links.iter().any(|k| k.dst == l.id && is_val(k.op) && k.pi as usize == pi) && s.links.len() < MAX_LINKS {
                    let src = s.layers.iter().filter(|o| o.id != l.id).max_by(|a, b| vis.lvl_of(a.id).total_cmp(&vis.lvl_of(b.id))).map(|o| o.id);
                    if let Some(src) = src {
                        s.links.push(Link { src, op: 0, dst: l.id, pi: pi as u8, amt: 0.5 });
                    }
                }
                st.hot = Some((pi, now + 1.5));
                s.touch();
            }
            st.mdrag = None;
            st.mdrag_at = None;
        }
        // the chips: drag left / right = amount, double click = remove
        for (k, d) in dests(s, l, r).iter().take(3).enumerate() {
            let c = hit(ui, ("mc", r, k), ST_X + CHX + k as i32 * 30, ry + 2, 28, 13);
            let name = info.params[d.0];
            if c.hovered() || c.dragged() {
                st.peek.src = Some(r);
                st.peek.param = Some(d.0);
                if r == 5 {
                    st.peek.link = s.links.iter().position(|q| q.dst == l.id && is_val(q.op) && q.pi as usize == d.0);
                }
                st.help = if r == 5 {
                    format!("link into {name}: {}%   ·   drag left / right = amount, click = next operation, double click = remove", (d.1 * 100.0).round())
                } else {
                    format!("{} → {name}: {}%   ·   drag left / right = amount (also below the display), double click = remove", SRCS[r], (d.1 * 100.0).round())
                };
            }
            if c.dragged() {
                let dx = c.drag_delta().x / 2.0 / 40.0;
                set_amount(s, l, r, d.0, dx);
                st.hot = Some((d.0, now + 1.5));
            }
            if c.double_clicked() {
                if r < 5 {
                    if let Some(lm) = s.find_mut(l.id) {
                        lm.mods[d.0] = Route::default();
                    }
                } else if let Some(i) = s.links.iter().position(|q| q.dst == l.id && is_val(q.op) && q.pi as usize == d.0) {
                    s.links.remove(i);
                }
                s.touch();
            } else if c.clicked() && r == 5 {
                st.inter_open = true;
            }
        }
    }
    // the mod range under each display: drag it like Serum's ring
    for pi in 0..6 {
        if l.mods[pi].src == 0 {
            continue;
        }
        let cx = ST_X + CX0 + pi as i32 * CSTEP;
        let by = SE_Y + CVY + CVH + 3;
        let r = hit(ui, ("mamt", pi), cx, by + 1, CW, 6);
        if r.hovered() || r.dragged() {
            st.peek.param = Some(pi);
            st.peek.src = Some((l.mods[pi].src - 1) as usize);
            st.help = format!("{} → {}: {}%   ·   drag left / right = how far it moves", SRCS[(l.mods[pi].src - 1) as usize], info.params[pi], (l.mods[pi].d * 100.0).round());
        }
        if r.dragged() {
            let dx = r.drag_delta().x / 2.0 / ((CW - 2) as f32 * 0.5);
            set_amount(s, l, (l.mods[pi].src - 1) as usize, pi, dx);
            st.hot = Some((pi, now + 1.5));
        }
    }
    let pv = hit(ui, "procview", ST_X + MVX, SE_Y + MVY, MVW, MVH);
    if pv.hovered() {
        st.help = "the real signal over one bar: grey = what comes in, black = what this layer makes of it, red line = the laser".into();
    }
}

// ------------------------------------------------------------------ menus

fn menu_frame(px: &mut Px, ui: &egui::Ui, st: &mut Ui, x: i32, y: i32, w: i32, h: i32, title: &str) -> bool {
    let _bg = hit(ui, ("menubg", title), x, y, w, h);
    px.cover(x, y, w + 3, h + 3);
    px.fill(x + 3, y + 3, w, h, INK);
    px.fill(x, y, w, h, WIN);
    px.rect(x, y, w, h, INK);
    px.fill(x + 1, y + 1, w - 2, 9, RED);
    tm(px, (x + 4) as f32, (y + 5) as f32, title, F::Label, WHITE, Al::L);
    btn(px, ui, st, &format!("close{title}"), x + w - 30, y + 1, 27, 8, "CLOSE", Sty::T, "").clicked()
}

fn preset_menu(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State) {
    let (x, y, w) = (20, 21, 600);
    let rows = (0..CATS.len()).map(|c| PRESETS.iter().filter(|p| p.cat == c).count()).max().unwrap_or(1) as i32;
    let h = 10 + 5 + 18 + rows * 9 + 6;
    if menu_frame(px, ui, st, x, y, w, h, "PRESETS") {
        st.menu = Menu::None;
    }
    let nc = CATS.len() as i32;
    let cw = (w - 10 - 5 * (nc - 1)) / nc;
    for (ci, cat) in CATS.iter().enumerate() {
        let cx = x + 5 + ci as i32 * (cw + 5);
        let cy = y + 15;
        tm(px, cx as f32, (cy + 3) as f32, cat.name, F::Small, RED, Al::L);
        px.hline(cx, cx + cw - 1, cy + 8, INK);
        tm(px, cx as f32, (cy + 13) as f32, cat.sub, F::Small, TXT2, Al::L);
        let mut iy = cy + 18;
        for (pi, pr) in PRESETS.iter().enumerate().filter(|(_, p)| p.cat == ci) {
            let r = hit(ui, ("pm", pi), cx, iy, cw, 9);
            let on = pi == s.preset;
            if on || r.hovered() {
                px.fill(cx, iy, cw, 9, if on { RED } else { INK });
            }
            tm(px, (cx + 3) as f32, (iy + 4) as f32, pr.name, F::Mono, if on || r.hovered() { WHITE } else { INK }, Al::L);
            if r.clicked() {
                s.build_preset(pi);
                st.menu = Menu::None;
            }
            iy += 9;
        }
    }
}

/// A or B for an absolute bar, and whether that bar ends in a fill
fn bar_info(s: &State, bar: i64, ab_now: usize) -> (u8, bool) {
    let cells: Vec<u8> = s.pat.iter().copied().filter(|&c| c != 0).collect();
    let v = if s.pat_on && !cells.is_empty() { cells[bar.rem_euclid(cells.len() as i64) as usize] } else { ab_now as u8 + 1 };
    let fe = s.fill_every as i64;
    (v, fe > 0 && bar.rem_euclid(fe) == fe - 1)
}

/// eight bars from the start of the current 8 bar block: letter, fill tail, playhead
fn arrange_cells(px: &mut Px, s: &State, beat: f64, ab: usize, x: i32, y: i32, cw: i32, ch: i32) {
    let b = beat.max(0.0);
    let bar = (b / 4.0).floor() as i64;
    let first = bar - bar.rem_euclid(8);
    for k in 0..8 {
        let bb = first + k;
        let (v, fill) = bar_info(s, bb, ab);
        let cx = x + k as i32 * cw;
        let now = bb == bar;
        let (bg, fg) = if v == 2 { (INK, WHITE) } else { (CHIP, INK) };
        px.fill(cx, y, cw - 1, ch, bg);
        if fill {
            px.fill(cx + cw / 2, y + ch - 3, cw - 1 - cw / 2, 3, RED);
        }
        if now {
            px.rect(cx, y, cw - 1, ch, RED);
            let ph = ((b / 4.0).fract() * (cw - 2) as f64) as i32;
            px.vline(cx + 1 + ph, y + 1, y + ch - 2, RED);
        }
        tm(px, cx as f32 + (cw - 1) as f32 / 2.0, y as f32 + ch as f32 / 2.0 - 1.0, if v == 2 { "B" } else { "A" }, F::Micro, fg, Al::C);
    }
}

fn ab_menu(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, beat: f64, ab: usize) {
    let (x, y, w, h) = (150, 21, 236, 150);
    if menu_frame(px, ui, st, x, y, w, h, "ARRANGE · CALL / RESPONSE + FILL") {
        st.menu = Menu::None;
    }
    // ---- the schematic: the next eight bars, beats ticked, fills marked
    let (sx, sy, cw, ch) = (x + 6, y + 14, 28, 26);
    let b = beat.max(0.0);
    let bar = (b / 4.0).floor() as i64;
    let first = bar - bar.rem_euclid(8);
    for k in 0..8 {
        let bb = first + k;
        let (v, fill) = bar_info(s, bb, ab);
        let cx = sx + k as i32 * cw;
        let now = bb == bar;
        let (bg, fg) = if v == 2 { (INK, WHITE) } else { (WHITE, INK) };
        px.fill(cx, sy, cw - 2, ch, bg);
        px.rect(cx, sy, cw - 2, ch, INK);
        for q in 1..4 {
            px.vline(cx + q * (cw - 2) / 4, sy + ch - 4, sy + ch - 2, if v == 2 { GREY } else { LGREY });
        }
        if fill {
            let fx = cx + (cw - 2) / 2;
            for yy in sy + 1..sy + ch - 1 {
                for xx in fx..cx + cw - 3 {
                    if (xx + yy) % 2 == 0 {
                        px.set(xx, yy, RED);
                    }
                }
            }
            tm(px, (fx + (cw - 2) / 4) as f32, (sy + ch - 7) as f32, "FILL", F::Micro, WHITE, Al::C);
        }
        tm(px, (cx + 7) as f32, (sy + 9) as f32, if v == 2 { "B" } else { "A" }, F::Title, fg, Al::C);
        tm(px, (cx + cw - 4) as f32, (sy + 4) as f32, format!("{}", k + 1), F::Micro, if v == 2 { LGREY } else { TXT2 }, Al::R);
        if now {
            px.rect(cx - 1, sy - 1, cw, ch + 2, RED);
            let ph = ((b / 4.0).fract() * (cw - 3) as f64) as i32;
            px.vline(cx + ph, sy, sy + ch - 1, RED);
            px.vline(cx + ph + 1, sy, sy + ch - 1, RED);
        }
    }
    let ty = sy + ch + 7;
    let lab = if s.pat_on { "A / B PATTERN ON" } else { "A / B PATTERN OFF" };
    if btn(px, ui, st, "paton", x + 6, ty - 4, 66, 9, lab, if s.pat_on { Sty::ChipRed } else { Sty::Chip }, "on: A and B change by themselves bar by bar. off: the A / B buttons decide").clicked() {
        s.pat_on = !s.pat_on;
        s.touch();
    }
    tm(px, (x + 76) as f32, ty as f32, "A = call · B = response · red = fill (last 2 beats, everything at once)", F::Micro, TXT2, Al::L);
    // ---- A / B forms
    tm(px, (x + 6) as f32, (ty + 11) as f32, "A / B", F::Small, INK, Al::L);
    let cur: String = s.pat.iter().filter(|&&c| c != 0).map(|&c| if c == 2 { 'B' } else { 'A' }).collect();
    let (mut fx, mut fy) = (x + 34, ty + 7);
    for f in FORMS.iter() {
        let lab: String = f.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
        let fw = bw(&lab, F::Small, 3);
        if fx + fw > x + w - 5 {
            fx = x + 34;
            fy += 11;
        }
        if btn(px, ui, st, &format!("form{f}"), fx, fy, fw, 10, &lab, if *f == cur { Sty::ChipOn } else { Sty::Chip }, "a form repeats: one letter = one bar").clicked() {
            let mut p = [0u8; 8];
            for (i, c) in f.chars().enumerate().take(8) {
                p[i] = if c == 'B' { 2 } else { 1 };
            }
            s.pat = p;
            s.pat_on = true;
            s.touch();
        }
        fx += fw + 2;
    }
    // custom cells
    let cy = fy + 14;
    tm(px, (x + 6) as f32, (cy + 5) as f32, "OWN", F::Small, INK, Al::L);
    for i in 0..8 {
        let v = s.pat[i];
        let (bx, by) = (x + 34 + i as i32 * 12, cy);
        let r = hit(ui, ("pc", i), bx, by, 11, 11);
        let (bg, fg) = match v {
            1 => (WHITE, INK),
            2 => (INK, WHITE),
            _ => (WIN, MGREY),
        };
        px.fill(bx, by, 11, 11, bg);
        px.rect(bx, by, 11, 11, if r.hovered() { RED } else { INK });
        tm(px, bx as f32 + 5.5, by as f32 + 5.5, match v { 1 => "A", 2 => "B", _ => "·" }, F::Small, fg, Al::C);
        if r.hovered() {
            st.help = "click a cell: A → B → off (off cells are skipped)".into();
        }
        if r.clicked() {
            s.pat[i] = match v {
                1 => 2,
                2 => 0,
                _ => 1,
            };
            if s.pat_len() == 0 {
                s.pat[0] = 1;
            }
            s.pat_on = true;
            s.touch();
        }
    }
    // ---- fills
    let fy2 = cy + 16;
    tm(px, (x + 6) as f32, (fy2 + 5) as f32, "FILL", F::Small, INK, Al::L);
    let mut bx = x + 34;
    for &fe in FILLS.iter() {
        let lab = match fe {
            0 => "NEVER".to_string(),
            1 => "EVERY BAR".to_string(),
            n => format!("EVERY {n}"),
        };
        let fw = bw(&lab, F::Small, 3);
        if btn(px, ui, st, &format!("fe{fe}"), bx, fy2, fw, 10, &lab, if s.fill_every == fe { Sty::ChipRed } else { Sty::Chip }, "when the fill comes by itself: in the last 2 beats of every n-th bar").clicked() {
            s.fill_every = fe;
            s.touch();
        }
        bx += fw + 2;
    }
}

// ------------------------------------------------------------------ screenshots

#[cfg(feature = "demo")]
fn demo_setup(s: &mut State, setter: &ParamSetter, params: &LayerParams, st: &mut Ui, t: f32) {
    let Ok(v) = std::env::var("DVD_SHOT") else { return };
    if st.shot_done || t < 0.3 {
        return;
    }
    st.shot_done = true;
    let mut parts = v.split(',');
    let preset = parts.next().unwrap_or("");
    if let Some(i) = PRESETS.iter().position(|p| p.name.to_lowercase().replace(' ', "_") == preset) {
        s.build_preset(i);
    }
    for p in parts {
        match p {
            "side" => s.view = 0,
            "close" => s.view = 1,
            "top" => s.view = 2,
            "b" => set_bool(setter, &params.resp_b, true),
            "pmenu" => st.menu = Menu::Preset,
            "abmenu" => st.menu = Menu::Ab,
            "inter" => st.inter_open = true,
            "mods" => st.mod_open = true,
            "adv" => st.adv = true,
            "how" => st.how = true,
            "fadv" => st.fadv = true,
            x if x.starts_with("gr") => {
                // grN: the GRAB RANDOM slider at N %
                let v = x[2..].parse::<f32>().unwrap_or(0.0) / 100.0;
                for l in s.layers.iter_mut().filter(|l| l.ty == LType::Grab) {
                    l.p[0][2] = v;
                    l.p[1][2] = v;
                }
            }
            "lf" => {
                let sid = s.sel;
                if let Some(l) = s.find_mut(sid) {
                    l.dk.las[1].kind = 6;
                    l.dk.las[1].amt = 0.15;
                }
            }
            x if x.starts_with("fpos") => {
                s.filt.on = true;
                s.filt.pos = x[4..].parse().unwrap_or(1);
            }
            x if x.starts_with("fm") => {
                let m: u8 = x[2..].parse().unwrap_or(5);
                s.filt.mode = m.min(7);
                let sid = s.sel;
                if let Some(l) = s.find_mut(sid) {
                    if l.ty == LType::Pit {
                        l.mode = [m.min(7), m.min(7)];
                    }
                }
            }
            "old" => {
                for l in s.layers.iter_mut().filter(|l| l.ty == LType::Disc) {
                    l.dk.on = false;
                    l.mode = [2, 2];
                }
            }
            "dmenu" => st.menu = Menu::Disc,
            x if x.starts_with("dp") => {
                let n: usize = x[2..].parse().unwrap_or(0);
                s.dpre = n.min(DISC_PRESETS.len() - 1) as u8;
                let dp = DISC_PRESETS[s.dpre as usize].1;
                let sid = s.sel;
                if let Some(l) = s.find_mut(sid) {
                    if l.ty == LType::Disc {
                        apply_disc(l, &dp);
                    }
                }
            }
            "hot" => st.hot = Some((1, 1e9)),
            "eight" => s.morph.shape(1, 4, 3),
            "mpos" => {
                set_f(setter, &params.morph_x, 0.78);
                set_f(setter, &params.morph_y, 0.7);
            }
            x if x.starts_with("route") => s.route = x[5..].parse().unwrap_or(0),
            x if x.starts_with("depth") => set_f(setter, &params.depth, x[5..].parse::<f32>().unwrap_or(55.0) / 100.0),
            x if x.starts_with("sel") => {
                let n: usize = x[3..].parse().unwrap_or(0);
                if let Some(l) = s.layers.get(n) {
                    s.sel = l.id;
                }
            }
            _ => {}
        }
    }
    s.touch();
}

// ------------------------------------------------------------------ type icons and the mode switch

/// a type as a tiny instrument display: solid line, dither, one red accent
fn type_icon(px: &mut Px, ty: LType, x: i32, y: i32, w: i32, h: i32, t: f32) {
    let (xf, yf, wf, hf) = (x as f32, y as f32, w as f32, h as f32);
    let base = y + h - 2;
    match ty {
        LType::Disc => {
            // echoes that fade
            for k in 0..4 {
                let ex = x + 2 + k * 5;
                let eh = ((hf - 3.0) * 0.62f32.powi(k)).round() as i32;
                for yy in (base - eh)..=base {
                    for xx in ex + 1..(ex + 5).min(x + w) {
                        px.shade(xx, yy, 0.3 * 0.7f32.powi(k), INK);
                    }
                }
                px.vline(ex, base - eh, base, if k == 0 { RED } else { INK });
            }
            px.hline(x, x + w - 1, base, INK);
            let rx = x + ((t * 8.0) as i32).rem_euclid(w);
            px.set(rx, base + 1, RED);
        }
        LType::Pit => {
            let fc = 0.5 + 0.12 * (t * 1.3).sin();
            let mut prev: Option<(f32, f32)> = None;
            for xx in 0..w {
                let f = xx as f32 / wf;
                let a = if f < fc { 0.55 + 0.4 * (-(f - fc).powi(2) * 120.0).exp() } else { 0.95 * (-(f - fc) * 9.0).exp() };
                let yy = base as f32 - a * (hf - 3.0);
                for y2 in (yy.round() as i32 + 1)..=base {
                    px.shade(x + xx, y2, 0.35, INK);
                }
                if let Some((px0, py0)) = prev {
                    px.line(px0, py0, (x + xx) as f32, yy, INK);
                }
                prev = Some(((x + xx) as f32, yy));
            }
            let pxx = x + (fc * wf) as i32;
            px.fill(pxx - 1, y + 1, 2, 2, RED);
        }
        LType::Smear => {
            for k in 0..4 {
                let yy = y + 2 + k * 3;
                let x0 = x + 1 + k * 3 + ((t * 3.0 + k as f32) as i32 % 2);
                for xx in x..x0 {
                    px.shade(xx, yy, 0.4, INK);
                }
                px.hline(x0, (x0 + 7).min(x + w - 1), yy, if k == 2 { RED } else { INK });
            }
        }
        LType::Loop => {
            let mid = y as f32 + hf * 0.6;
            let half = w / 2;
            for xx in 0..w {
                let ph = (xx % half) as f32 / half as f32;
                let v = (ph * std::f32::consts::TAU).sin() * (1.0 - ph * 0.5) * (hf * 0.32);
                let yy = (mid - v).round() as i32;
                if xx < half {
                    px.set(x + xx, yy, INK);
                    px.set(x + xx, yy + 1, INK);
                } else {
                    for y2 in yy.min(mid as i32)..=yy.max(mid as i32) {
                        px.shade(x + xx, y2, 0.5, INK);
                    }
                }
            }
            // the loop arrow
            px.hline(x + 2, x + w - 3, y + 1, RED);
            px.vline(x + 2, y + 1, y + 3, RED);
            px.vline(x + w - 3, y + 1, y + 3, RED);
            px.set(x + 1, y + 3, RED);
            px.set(x + 3, y + 3, RED);
            let rx = x + half + ((t * 6.0) as i32).rem_euclid(half);
            px.vline(rx, y + 4, base, RED);
        }
        LType::Scramble => {
            let hs = [0.9f32, 0.45, 0.7, 0.3];
            let sh = ((t * 2.0) as usize) % 4;
            let bw = w / 4;
            for k in 0..4 {
                let hh = (hs[(k + sh) % 4] * (hf - 2.0)).round() as i32;
                let x0 = x + k as i32 * bw;
                if k == 1 {
                    px.fill(x0 + 1, base - hh, bw - 1, hh + 1, RED);
                } else if k % 2 == 0 {
                    px.fill(x0 + 1, base - hh, bw - 1, hh + 1, INK);
                } else {
                    px.tone(x0 + 1, base - hh, bw - 1, hh + 1, 0.5, INK);
                    px.rect(x0 + 1, base - hh, bw - 1, hh + 1, INK);
                }
            }
        }
        LType::Burn => {
            let mid = yf + hf / 2.0;
            let amp = hf / 2.0 - 1.5;
            px.line_d(xf, yf + 1.0, xf + wf - 1.0, yf + 1.0, GREY, 2, 0);
            px.line_d(xf, yf + hf - 2.0, xf + wf - 1.0, yf + hf - 2.0, GREY, 2, 0);
            let mut prev: Option<(f32, f32)> = None;
            for xx in 0..w {
                let ph = xx as f32 / wf * std::f32::consts::TAU * 1.5 + t;
                let mut v = ph.sin() * 1.8;
                let mut red = false;
                if v > 1.0 {
                    v = 2.0 - v;
                    red = true;
                } else if v < -1.0 {
                    v = -2.0 - v;
                    red = true;
                }
                let yy = mid - v * amp;
                if let Some((px0, py0)) = prev {
                    px.line(px0, py0, (x + xx) as f32, yy, if red { RED } else { INK });
                }
                prev = Some(((x + xx) as f32, yy));
            }
        }
        LType::Phase => {
            let mid = yf + hf / 2.0;
            let amp = hf / 2.0 - 1.5;
            let mut prev: Option<(f32, f32)> = None;
            for xx in 0..w {
                let ph = xx as f32 / wf * std::f32::consts::TAU * 1.5;
                let a = mid - ph.sin() * amp;
                let b = mid - (ph + 1.2 + t * 1.5).sin() * amp;
                for y2 in a.min(b).round() as i32..=a.max(b).round() as i32 {
                    px.shade(x + xx, y2, 0.4, INK);
                }
                if let Some((px0, py0)) = prev {
                    px.line(px0, py0, (x + xx) as f32, a, INK);
                }
                prev = Some(((x + xx) as f32, a));
                if (a - b).abs() < 0.6 {
                    px.vline(x + xx, y, y + h - 1, RED);
                }
            }
        }
        LType::Grab => {
            // one hit (red), then its ratchet: shorter and quieter, step after step
            let k0 = ((t * 5.0) as i32).rem_euclid(5);
            let hs = [1.0f32, 0.0, 0.6, 0.45, 0.3, 0.0, 0.75, 0.5];
            for (k, hv) in hs.iter().enumerate() {
                let xx = x + 1 + k as i32 * (w - 2) / 8;
                let hh = (hv * (hf - 3.0)).round() as i32;
                if hh == 0 {
                    px.set(xx, base, INK);
                    continue;
                }
                let c = if k == 0 || (t > 0.0 && k as i32 == k0 + 2) { RED } else { INK };
                px.fill(xx, base - hh, 2, hh + 1, c);
            }
            px.hline(x, x + w - 1, base, INK);
        }
    }
}


/// which of the six value displays is under a point (grid coordinates)
fn cell_at(x: f32, y: f32) -> Option<usize> {
    if y < (SE_Y + CNY - 4) as f32 || y > (SE_Y + GH) as f32 {
        return None;
    }
    (0..6).find(|&pi| {
        let cx = (ST_X + CX0 + pi as i32 * CSTEP) as f32;
        x >= cx && x < cx + CW as f32
    })
}

/// where a mod source (0..4) or the links (5) go: (value, amount, label)
fn dests(s: &State, l: &Layer, r: usize) -> Vec<(usize, f32, String)> {
    let info = l.ty.info();
    let short4 = |pi: usize| info.params[pi].chars().take(4).collect::<String>();
    if r < 5 {
        (0..6).filter(|&pi| l.mods[pi].src as usize == r + 1).map(|pi| (pi, l.mods[pi].d, short4(pi))).collect()
    } else {
        s.links.iter().filter(|k| k.dst == l.id && is_val(k.op)).map(|k| (k.pi as usize % 6, k.amt, format!("FLW {}", short4(k.pi as usize % 6)))).collect()
    }
}

/// change how much a source moves a value (mods -1..1, links 0..1)
fn set_amount(s: &mut State, l: &Layer, r: usize, pi: usize, dx: f32) {
    if r < 5 {
        if let Some(lm) = s.find_mut(l.id) {
            let m = &mut lm.mods[pi];
            m.d = (m.d + dx).clamp(-1.0, 1.0);
        }
    } else if let Some(k) = s.links.iter_mut().find(|k| k.dst == l.id && is_val(k.op) && k.pi as usize == pi) {
        k.amt = (k.amt + dx).clamp(0.05, 1.0);
    }
    s.touch();
}

/// the modes as a disc changer: four discs in a tray, the chosen one pops up,
/// spins and gets read by the laser. hover lifts a disc a little
#[allow(clippy::too_many_arguments)]
fn mode_tray(px: &mut Px, ui: &egui::Ui, st: &mut Ui, x: i32, y: i32, w: i32, h: i32, l: &Layer, ab: usize, t: f32, modes: &[&str]) -> Option<usize> {
    // up to five discs show; with more (PIT has eight) the tray slides so the
    // chosen one and its neighbours are in it
    let all = modes.len().max(1);
    let n = all.min(5);
    let cur_all = (l.mode[ab] as usize).min(all - 1);
    let off = cur_all.saturating_sub(2).min(all - n);
    let modes = &modes[off..off + n];
    let slot = w / n as i32;
    let cur = cur_all - off;
    let mut pick = None;
    let mut hov = [false; 5];
    let dr = (slot / 2 - 1).min(14);
    for i in 0..n {
        let r = hit(ui, ("md", i), x + i as i32 * slot, y + 1, slot, h - 1);
        hov[i] = r.hovered();
        if hov[i] {
            st.help = format!("{} mode {} (for {}): {}", l.ty.info().name, modes[i], if ab == 0 { "call A" } else { "response B" }, mode_help(modes[i]));
        }
        if r.clicked() && i != cur {
            pick = Some(i + off);
        }
        let target = if i == cur { 1.0 } else if hov[i] { 0.3 } else { 0.0 };
        st.lift[i] += (target - st.lift[i]) * 0.3;
    }
    {
        let mut b = Sub::new(px, x + 1, y + 1, w - 2, h - 2);
        // the tray: a dark well with a slot per disc
        for i in 0..n {
            let cx = i as i32 * slot + slot / 2 - 1;
            let base = h - 12;
            // the slot
            b.rect(cx - dr - 1, base + 1, 2 * dr + 2, 3, INK);
            b.rect(cx - dr, base + 2, 2 * dr, 1, GREY);
            let lift = st.lift[i];
            let cy = base - 2 - (lift * 9.0).round() as i32;
            let mut ll = *l;
            ll.mode = [(i + off) as u8, (i + off) as u8];
            let rot = if i == cur { t * 2.4 } else { 0.0 };
            let e = l.p[ab];
            disc(&mut b, cx, cy, dr, 4, 2, &ll, modes[i], rot, &e, t, if i == cur { RED } else { INK }, false, false);
            if i == cur {
                // the laser reads it from below
                let lx = cx + 5;
                for yy in (cy + 3)..(base + 1) {
                    if (yy + (t * 20.0) as i32) % 2 == 0 {
                        b.seti(lx, yy, RED);
                    }
                }
                b.rect(lx - 1, cy + 1, 3, 2, RED);
                // little spin marks
                let a = t * 6.0;
                b.seti(cx + (a.cos() * 17.0).round() as i32, cy - 1 + (a.sin() * 3.0).round() as i32, WHITE);
                b.seti(cx - (a.cos() * 17.0).round() as i32, cy - 1 - (a.sin() * 3.0).round() as i32, WHITE);
            }
        }
    }
    for i in 0..n {
        let cx = x + 1 + i as i32 * slot + slot / 2 - 1;
        let nm = modes[i];
        let on = i == cur;
        let wt = tw(nm, F::Micro) + 4;
        let ly = y + h - 6;
        px.fill(cx - wt / 2, ly - 3, wt, 7, if on { RED } else { INK });
        tm(px, cx as f32, ly as f32, nm, F::Micro, if on || hov[i] { WHITE } else { LGREY }, Al::C);
    }
    if off > 0 {
        tm(px, (x + 3) as f32, (y + 6) as f32, "◄", F::Micro, WHITE, Al::L);
    }
    if off + n < all {
        tm(px, (x + w - 3) as f32, (y + 6) as f32, "►", F::Micro, WHITE, Al::R);
    }
    pick
}

/// the interference detail: every disc side by side, every link as a lane
/// that shows over one bar what the source does to the value
#[allow(clippy::too_many_arguments)]
fn inter_view(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, vis: &Vis, ab: usize, t: f32, beat: f64) {
    let (wx, wy, ww, wh) = (8, 129, 624, 265);
    window(px, wx, wy, ww, wh);
    // the window catches the pointer first; everything on it sits on top
    if hit(ui, "ibg", wx, wy, ww, wh).hovered() {
        st.help = "INTERFERENCE: every link as a lane. hover a lane to light it up above".into();
    }
    px.fill(wx + 4, wy + 3, 5, 5, WHITE);
    tm(px, (wx + 12) as f32, (wy + 6) as f32, "INTERFERENCE", F::Label, WHITE, Al::L);
    tm(px, (wx + 74) as f32, (wy + 6) as f32, "one disc plays another: ducks it, vocodes it, bends its pitch, makes it stutter. FOLLOW only bends a value", F::Small, WHITE, Al::L);
    let mut x = wx + ww - 3;
    let chip = |px: &mut Px, st: &mut Ui, id: &str, label: &str, on: bool, help: &str, x: &mut i32| -> bool {
        let w = bw(label, F::Small, 3);
        *x -= w;
        let c = btn(px, ui, st, id, *x, wy + 2, w, 8, label, if on { Sty::TOn } else { Sty::T }, help).clicked();
        *x -= 2;
        c
    };
    if chip(px, st, "iclose", "× CLOSE", true, "back to the disc", &mut x) {
        st.inter_open = false;
    }
    x -= 4;
    if chip(px, st, "iadd", "+ LINK", false, "+ LINK: the selected disc gets bent by another one", &mut x) {
        let sel = s.sel;
        let others: Vec<u32> = s.layers.iter().filter(|o| o.id != sel).map(|o| o.id).collect();
        if !others.is_empty() && s.links.len() < MAX_LINKS {
            let mut r = s.next_seed();
            let src = others[r.n(others.len())];
            s.links.push(Link { src, op: r.n(NOPS as usize) as u8, dst: sel, pi: r.n(6) as u8, amt: 0.5 });
            s.touch();
        }
    }
    if chip(px, st, "iwild", "⚄ WILD", false, "⚄ WILD: many hard links (RING, BITS, CATCH, BEND, VOCODE)", &mut x) {
        s.rand_links_mode(true);
    }
    if chip(px, st, "isoft", "⚄ SOFT", false, "⚄ SOFT: a few gentle links (FOLLOW, DUCK, BEND, VOCODE)", &mut x) {
        s.rand_links_mode(false);
    }

    // ---- the discs side by side, the links as numbered arcs above them
    let (dy, dh) = (wy + 14, 44);
    let mut pos: HashMap<u32, i32> = HashMap::new();
    let n = s.layers.len().max(1) as i32;
    let slot = (ww - 8) / n;
    let rx = (slot / 2 - 6).clamp(8, 24);
    let peek = st.peek_last.link;
    {
        let mut b = Sub::new(px, wx + 4, dy, ww - 8, dh);
        grid_bg(&mut b);
        for (i, l) in s.layers.iter().enumerate() {
            let cx = i as i32 * slot + slot / 2;
            pos.insert(l.id, cx);
            let rot = st.rot.get(&l.id).copied().unwrap_or(0.0);
            let e = vis.eff_of(l.id).unwrap_or(l.p[ab]);
            disc(&mut b, cx, 30, rx, 5, 2, l, mode_name(l, ab), rot, &e, t, if l.id == s.sel { RED } else { INK }, false, false);
        }
        for (j, c) in s.links.iter().enumerate() {
            let (Some(&ax), Some(&bx)) = (pos.get(&c.src), pos.get(&c.dst)) else { continue };
            let hi = peek == Some(j);
            let top = 22.0 - ((bx - ax).abs() as f32 / slot as f32).min(3.0) * 5.0 - (j % 3) as f32 * 2.0;
            let mut ss = 0.0f32;
            while ss <= 1.0 {
                let x = (1.0 - ss) * (1.0 - ss) * ax as f32 + 2.0 * (1.0 - ss) * ss * ((ax + bx) as f32 / 2.0) + ss * ss * bx as f32;
                let y = (1.0 - ss) * (1.0 - ss) * 24.0 + 2.0 * (1.0 - ss) * ss * (top - 8.0) + ss * ss * 24.0;
                if hi || (ss * 120.0 - t * 14.0).rem_euclid(4.0) < 1.6 {
                    b.set(x, y, RED);
                    if hi {
                        b.set(x, y + 1.0, RED);
                    }
                }
                ss += 0.004;
            }
            b.rect(bx - 1, 23, 3, 3, RED);
        }
    }
    px.rect(wx + 3, dy - 1, ww - 6, dh + 2, INK);
    for (j, c) in s.links.iter().enumerate() {
        let (Some(&ax), Some(&bx)) = (pos.get(&c.src), pos.get(&c.dst)) else { continue };
        let top = 22.0 - ((bx - ax).abs() as f32 / slot as f32).min(3.0) * 5.0 - (j % 3) as f32 * 2.0;
        // the number sits on its own arc, at a different spot per link
        let ss = 0.3 + 0.2 * (j % 3) as f32;
        let qx = (1.0 - ss) * (1.0 - ss) * ax as f32 + 2.0 * (1.0 - ss) * ss * ((ax + bx) as f32 / 2.0) + ss * ss * bx as f32;
        let qy = (1.0 - ss) * (1.0 - ss) * 24.0 + 2.0 * (1.0 - ss) * ss * (top - 8.0) + ss * ss * 24.0;
        let (mx, my) = (wx + 4 + qx.round() as i32, dy + qy.round() as i32);
        let lab = format!("{}", j + 1);
        px.fill(mx - 4, my - 4, 9, 8, if peek == Some(j) { INK } else { RED });
        tm(px, mx as f32 + 0.5, my as f32, lab, F::Tiny, WHITE, Al::C);
    }
    for l in s.layers.iter() {
        let cx = wx + 4 + pos[&l.id];
        tm(px, cx as f32, (dy + dh - 4) as f32, format!("{} {}", short(l.id), l.ty.info().name), F::Micro, if l.id == s.sel { RED } else { INK }, Al::C);
    }

    // ---- one lane per link
    let ly0 = dy + dh + 10;
    let lane_h = 37;
    tm(px, (wx + 80) as f32, (dy + dh + 5) as f32, "each lane = one bar.   dither: the source   ·   FOLLOW: dotted = your value, red = what it becomes   ·   audio ops: dotted = the target, red = how hard it gets hit", F::Micro, INK, Al::L);
    if s.links.is_empty() {
        tm(px, (wx + 12) as f32, (ly0 + 14) as f32, "no links yet. + LINK, or ⚄ SOFT / ⚄ WILD for random ones.", F::Mono, INK, Al::L);
    }
    let play = ((beat / 4.0).rem_euclid(1.0) * LHN as f64) as usize % LHN;
    let mut remove = None;
    let links: Vec<Link> = s.links.clone();
    for (j, c) in links.iter().enumerate().take(5) {
        let y = ly0 + j as i32 * lane_h;
        let hi = peek == Some(j);
        px.fill(wx + 4, y, ww - 8, lane_h - 2, if hi { WHITE } else { PANEL });
        px.rect(wx + 4, y, ww - 8, lane_h - 2, if hi { RED } else { INK });
        let lane = hit(ui, ("lane", j), wx + 4, y, ww - 8, lane_h - 2);
        if lane.hovered() {
            st.peek.link = Some(j);
        }
        // number
        px.fill(wx + 6, y + 2, 9, 9, RED);
        tm(px, (wx + 10) as f32 + 0.5, (y + 6) as f32 + 0.5, format!("{}", j + 1), F::Tiny, WHITE, Al::C);
        let so = s.find(c.src).copied();
        let dq = s.find(c.dst).copied();
        let pname = dq.map(|o| o.ty.info().params[c.pi as usize % 6]).unwrap_or("?");
        let sname = so.map(|o| format!("{} {}", short(o.id), o.ty.info().name)).unwrap_or("?".into());
        let dname = dq.map(|o| format!("{} {}", short(o.id), o.ty.info().name)).unwrap_or("?".into());
        // the source
        let sx = wx + 18;
        {
            let mut b = Sub::new(px, sx, y + 2, 34, 20);
            if let Some(o) = so {
                let rot = st.rot.get(&o.id).copied().unwrap_or(0.0);
                disc(&mut b, 17, 9, 15, 4, 2, &o, mode_name(&o, ab), rot, &o.p[ab], t, INK, false, false);
            }
        }
        if btn(px, ui, st, &format!("ils{j}"), sx - 2, y + 22, 56, 8, &sname, Sty::Chip, "the disc whose loudness bends (click: next disc)").clicked() {
            let ids: Vec<u32> = s.layers.iter().filter(|o| o.id != c.dst).map(|o| o.id).collect();
            if !ids.is_empty() {
                let i = ids.iter().position(|&o| o == c.src).map(|i| (i + 1) % ids.len()).unwrap_or(0);
                s.links[j].src = ids[i];
                s.touch();
            }
        }
        tm(px, (sx + 26) as f32, (y + 32) as f32, if is_val(c.op) { "LOUDNESS" } else { "AUDIO" }, F::Micro, TXT2, Al::C);
        // the graph over one bar
        let (gx, gy, gw, gh) = (wx + 80, y + 2, 330, 24);
        let h = st.lhist.get(j).copied().unwrap_or([[0.0; 3]; LHN]);
        let scol = so.map(|o| lcol(o.ty)).unwrap_or(GREY);
        px.fill(gx, gy, gw, gh + 8, WHITE);
        px.rect(gx, gy, gw, gh + 8, INK);
        let bitwise = false;
        let mut prev: Option<(f32, f32, f32)> = None;
        for xx in 1..gw - 1 {
            let k = (xx as usize * LHN / gw as usize).min(LHN - 1);
            let [lv, base, res] = h[k];
            // the source loudness, dithered, from the bottom
            let top = gy + gh - 1 - (lv * (gh - 3) as f32).round() as i32;
            for yy in top..(gy + gh - 1) {
                if 0.4 > bay(gx + xx, yy) {
                    px.set(gx + xx, yy, scol);
                }
            }
            let yb = gy as f32 + 1.0 + (1.0 - base) * (gh - 3) as f32;
            let yr = gy as f32 + 1.0 + (1.0 - res) * (gh - 3) as f32;
            if xx % 3 == 0 {
                px.set(gx + xx, yb.round() as i32, INK);
            }
            if let Some((_, _, pr)) = prev {
                px.line((gx + xx - 1) as f32, pr, (gx + xx) as f32, yr, RED);
            }
            prev = Some((yb, lv, yr));
            // the strip: bits for AND / XOR, the push for + and ×
            let sy = gy + gh + 1;
            if bitwise {
                let (vb, sb) = ((base * 15.0).round() as u32, (lv * 15.0).round() as u32);
                let rb = if c.op == 2 { vb & sb } else { vb ^ sb };
                for bit in 0..4 {
                    if rb >> (3 - bit) & 1 == 1 && xx % 2 == 0 {
                        px.set(gx + xx, sy + 1 + bit, if sb >> (3 - bit) & 1 == 1 { RED } else { INK });
                    }
                }
            } else {
                let d = res - base;
                let hh = (d.abs() * 12.0).round().min(3.0) as i32;
                for yy in 0..=hh {
                    px.set(gx + xx, if d > 0.0 { sy + 3 - yy } else { sy + 3 + yy }, if d > 0.0 { RED } else { INK });
                }
            }
        }
        px.hline(gx + 1, gx + gw - 2, gy + gh, LGREY);
        let phx = gx + 1 + (play * (gw - 2) as usize / LHN) as i32;
        for yy in (gy + 1)..(gy + gh + 7) {
            px.diff(phx, yy);
        }
        // the operation
        let ox = gx + gw + 6;
        let o = OPS[c.op as usize % OPS.len()];
        let r = hit(ui, ("iop", j), ox, y + 3, 34, 18);
        px.fill(ox + 1, y + 4, 34, 18, INK);
        px.fill(ox, y + 3, 34, 18, if r.hovered() { REDH } else if is_val(c.op) { GREY } else { RED });
        px.rect(ox, y + 3, 34, 18, INK);
        tm(px, (ox + 17) as f32, (y + 12) as f32, o, if tw(o, F::Title) > 32 { F::Label } else { F::Title }, WHITE, Al::C);
        if r.hovered() {
            st.help = format!("{}   ·   click: next operation", op_sentence(c.op, &sname, pname));
        }
        if r.clicked() {
            s.links[j].op = if c.op >= NOPS { 0 } else { (c.op + 1) % NOPS };
            s.touch();
        }
        let am = format!("{}%", (c.amt * 100.0).round());
        let ra = hit(ui, ("iam", j), ox, y + 23, 34, 9);
        px.fill(ox, y + 23, 34, 9, WHITE);
        px.rect(ox, y + 23, 34, 9, if ra.hovered() { RED } else { INK });
        px.fill(ox + 1, y + 24, (c.amt * 32.0).round() as i32, 7, LGREY);
        tm(px, (ox + 17) as f32, (y + 27) as f32 + 0.5, am, F::Small, INK, Al::C);
        if ra.hovered() {
            st.help = "how much: drag left / right".into();
        }
        if ra.dragged() {
            s.links[j].amt = (c.amt + ra.drag_delta().x / 2.0 / 60.0).clamp(0.05, 1.0);
            s.touch();
        }
        // arrows in and out of the op
        px.hline(gx + gw + 1, ox - 1, y + 12, RED);
        px.hline(ox + 35, ox + 42, y + 12, RED);
        px.set(ox + 41, y + 11, RED);
        px.set(ox + 41, y + 13, RED);
        // the target
        let dx = ox + 44;
        {
            let mut b = Sub::new(px, dx, y + 2, 34, 20);
            if let Some(o) = dq {
                let rot = st.rot.get(&o.id).copied().unwrap_or(0.0);
                disc(&mut b, 17, 9, 15, 4, 2, &o, mode_name(&o, ab), rot, &o.p[ab], t, RED, false, false);
            }
        }
        if btn(px, ui, st, &format!("ild{j}"), dx + 36, y + 3, 70, 8, &dname, Sty::Chip, "the disc that gets bent (click: open it)").clicked() {
            s.sel = c.dst;
            st.inter_open = false;
            s.touch();
        }
        if is_val(c.op) {
            let pn = format!("→ {pname}");
            if btn(px, ui, st, &format!("ilp{j}"), dx + 36, y + 13, 70, 9, &pn, Sty::ChipRed, "the value that gets bent (click: next value)").clicked() {
                s.links[j].pi = (c.pi + 1) % 6;
                s.touch();
            }
        } else {
            px.fill(dx + 36, y + 13, 70, 9, INK);
            tm(px, (dx + 71) as f32, (y + 17) as f32 + 0.5, "→ ITS AUDIO", F::Small, WHITE, Al::C);
        }
        let now = h[play][2];
        tm(px, (dx + 36) as f32, (y + 29) as f32, if is_val(c.op) { format!("now {}", (now * 100.0).round()) } else { format!("hit {}%", (now * 100.0).round()) }, F::Small, RED, Al::L);
        if btn(px, ui, st, &format!("ilx{j}"), wx + ww - 14, y + 2, 8, 8, "×", Sty::Chip, "remove this link").clicked() {
            remove = Some(j);
        }
        tm(px, (wx + ww - 10) as f32, (y + 30) as f32, op_short(c.op), F::Micro, TXT2, Al::R);
    }
    if links.len() > 5 {
        tm(px, (wx + ww - 8) as f32, (wy + wh - 4) as f32, format!("+{} more links", links.len() - 5), F::Tiny, RED, Al::R);
    }
    if let Some(j) = remove {
        s.links.remove(j);
        s.touch();
    }
}

/// a flat slider: returns the new value while dragged or clicked
#[allow(clippy::too_many_arguments)]
fn slider(px: &mut Px, ui: &egui::Ui, st: &mut Ui, id: &str, x: i32, y: i32, w: i32, label: &str, v: f32, txt: &str, help: &str) -> Option<f32> {
    tm(px, x as f32, (y + 4) as f32, label, F::Tiny, INK, Al::L);
    let lx = x + 34;
    let sw = w - 34 - 22;
    let r = hit(ui, id, lx - 2, y, sw + 4, 9);
    px.hline(lx, lx + sw - 1, y + 4, LGREY);
    let kx = lx + (v.clamp(0.0, 1.0) * (sw - 3) as f32).round() as i32;
    px.hline(lx, kx, y + 4, RED);
    px.hline(lx, kx, y + 5, RED);
    px.fill(kx, y + 1, 3, 7, if r.hovered() || r.dragged() { RED } else { INK });
    tm(px, (x + w) as f32, (y + 4) as f32, txt, F::Tiny, INK, Al::R);
    if r.hovered() {
        st.help = help.to_string();
    }
    if r.dragged() || r.clicked() {
        if let Some(p) = r.interact_pointer_pos() {
            return Some(((p.x / 2.0 - lx as f32) / (sw - 3) as f32).clamp(0.0, 1.0));
        }
    }
    None
}

/// where a source goes: chips like "L2 WOBB"
fn targets(s: &State, src: usize) -> String {
    let mut out = Vec::new();
    for l in &s.layers {
        for (pi, m) in l.mods.iter().enumerate() {
            if m.src as usize == src + 1 {
                out.push(format!("{} {}", short(l.id), l.ty.info().params[pi].chars().take(4).collect::<String>()));
            }
        }
    }
    if out.is_empty() {
        "goes nowhere yet: drag its grip onto a value".into()
    } else {
        format!("→ {}", out.join("  "))
    }
}

#[allow(clippy::too_many_arguments)]
fn mod_view(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, vis: &Vis, t: f32, beat: f64) {
    let _ = t;
    let (wx, wy, ww, wh) = (8, 129, 624, 265);
    window(px, wx, wy, ww, wh);
    if hit(ui, "mbg", wx, wy, ww, wh).hovered() {
        st.help = "MODS: the five sources that move values. drag a grip in the disc view onto a value to use one".into();
    }
    px.fill(wx + 4, wy + 3, 5, 5, WHITE);
    tm(px, (wx + 12) as f32, (wy + 6) as f32, "MODS", F::Label, WHITE, Al::L);
    tm(px, (wx + 44) as f32, (wy + 6) as f32, "two LFOs, a 16 step sequencer, your loudness, a die. all on the grid", F::Small, WHITE, Al::L);
    let cw = bw("× CLOSE", F::Small, 3);
    if btn(px, ui, st, "mclose", wx + ww - 3 - cw, wy + 2, cw, 8, "× CLOSE", Sty::TOn, "back to the disc").clicked() {
        st.mod_open = false;
    }
    let panel = |px: &mut Px, x: i32, y: i32, w: i32, h: i32, name: &str, sub: &str| {
        px.fill(x, y, w, h, PANEL);
        px.rect(x, y, w, h, INK);
        let nw = tw(name, F::Label) + 8;
        px.fill(x, y, nw, 10, INK);
        tm(px, (x + 4) as f32, (y + 5) as f32, name, F::Label, WHITE, Al::L);
        tm(px, (x + nw + 4) as f32, (y + 5) as f32, sub, F::Tiny, TXT2, Al::L);
    };
    let modv: [f32; 5] = std::array::from_fn(|k| vis.modv[k].load(Ordering::Relaxed));
    let b = beat.max(0.0);

    // ---- the two LFOs
    for k in 0..2 {
        let (x, y, w, h) = (wx + 5 + k as i32 * 309, wy + 15, 304, 118);
        let lf = s.ms.lfo[k];
        panel(px, x, y, w, h, SRCS[k], &targets(s, k));
        // one cycle, big, with the live dot
        let (gx, gy, gw, gh) = (x + 5, y + 14, 150, 60);
        px.fill(gx, gy, gw, gh, WHITE);
        px.rect(gx, gy, gw, gh, INK);
        px.hline(gx + 1, gx + gw - 2, gy + gh / 2, LGREY);
        let mut prev = None;
        for xx in 1..gw - 1 {
            let ph = (xx - 1) as f64 / (gw - 3) as f64 + lf.phase as f64;
            let v = crate::engine::Engine::lfo_v(lf.shape, ph);
            let yy = gy as f32 + gh as f32 / 2.0 - v * (gh as f32 / 2.0 - 4.0);
            for q in (yy.min((gy + gh / 2) as f32) as i32)..=(yy.max((gy + gh / 2) as f32) as i32) {
                if 0.25 > bay(gx + xx, q) {
                    px.set(gx + xx, q, INK);
                }
            }
            if let Some(p) = prev {
                px.line((gx + xx - 1) as f32, p, (gx + xx) as f32, yy, INK);
            }
            prev = Some(yy);
        }
        let cyc = b / LFO_DIVB[lfo_idx(lf.rate)];
        let fx = gx + 1 + (cyc.rem_euclid(1.0) * (gw - 3) as f64) as i32;
        let fy = (gy as f32 + gh as f32 / 2.0 - modv[k] * (gh as f32 / 2.0 - 4.0)).round() as i32;
        px.vline(fx, gy + 1, gy + gh - 2, RED);
        px.fill(fx - 2, fy - 2, 5, 5, RED);
        tm(px, (gx + 3) as f32, (gy + 5) as f32, "ONE CYCLE", F::Micro, TXT2, Al::L);
        // shapes as little screens
        let sx0 = gx + gw + 6;
        tm(px, sx0 as f32, (y + 17) as f32, "SHAPE", F::Tiny, INK, Al::L);
        for (i, nm) in SHAPES.iter().enumerate() {
            let (bx, by, bwid, bh) = (sx0 + (i as i32 % 3) * 45, y + 22 + (i as i32 / 3) * 24, 42, 21);
            let on = lf.shape as usize == i;
            let r = hit(ui, ("lsh", k, i), bx, by, bwid, bh);
            px.fill(bx, by, bwid, bh, if on { RED } else if r.hovered() { WHITE } else { CHIP });
            px.rect(bx, by, bwid, bh, INK);
            let mut pv = None;
            for xx in 2..bwid - 2 {
                let v = crate::engine::Engine::lfo_v(i as u8, (xx - 2) as f64 / (bwid - 5) as f64);
                let yy = by as f32 + 7.0 - v * 4.5;
                if let Some(p) = pv {
                    px.line((bx + xx - 1) as f32, p, (bx + xx) as f32, yy, if on { WHITE } else { INK });
                }
                pv = Some(yy);
            }
            tm(px, (bx + bwid / 2) as f32, (by + 16) as f32, *nm, F::Micro, if on { WHITE } else { INK }, Al::C);
            if r.clicked() {
                s.ms.lfo[k].shape = i as u8;
                s.touch();
            }
        }
        // rate on the grid
        let ry = gy + gh + 6;
        tm(px, gx as f32, (ry + 4) as f32, "RATE", F::Tiny, INK, Al::L);
        let mut bx = gx + 26;
        for (i, d) in LFO_DIVS.iter().enumerate() {
            let w0 = bw(d, F::Tiny, 2);
            let on = lfo_idx(lf.rate) == i;
            if btn(px, ui, st, &format!("lr{k}{i}"), bx, ry, w0, 9, d, if on { Sty::ChipRed } else { Sty::Chip }, "one cycle lasts this long").clicked() {
                s.ms.lfo[k].rate = i as f32 / 7.0;
                s.touch();
            }
            bx += w0 + 2;
        }
        if let Some(v) = slider(px, ui, st, &format!("lph{k}"), gx, ry + 13, 150, "PHASE", lf.phase, &format!("{}°", (lf.phase * 360.0).round()), "PHASE: where in its cycle the LFO is on the 1 of the bar") {
            s.ms.lfo[k].phase = v;
            s.touch();
        }
    }

    // ---- STEP: paint the 16 steps
    let (x, y, w, h) = (wx + 5, wy + 137, 304, 124);
    panel(px, x, y, w, h, "STEP", &targets(s, 2));
    let (gx, gy, gw, gh) = (x + 5, y + 14, 294, 66);
    px.fill(gx, gy, gw, gh, WHITE);
    px.rect(gx, gy, gw, gh, INK);
    let r = hit(ui, "stepdraw", gx, gy, gw, gh);
    let n = s.ms.step_len.clamp(1, 16) as usize;
    let cur = vis.step.load(Ordering::Relaxed);
    let cwid = (gw - 2) / 16;
    let mid = gy + gh / 2;
    px.hline(gx + 1, gx + gw - 2, mid, LGREY);
    for i in 0..16 {
        let v = s.ms.steps[i];
        let cx = gx + 1 + i as i32 * cwid;
        let yt = (mid as f32 - v * (gh / 2 - 3) as f32).round() as i32;
        let off = i >= n;
        let c = if i == cur && !off { RED } else if off { LGREY } else { INK };
        for yy in yt.min(mid)..=yt.max(mid) {
            for xx in cx + 1..cx + cwid - 1 {
                if !off && (i == cur || 0.5 > bay(xx, yy)) || off && (xx + yy) % 3 == 0 {
                    px.set(xx, yy, c);
                }
            }
        }
        px.hline(cx + 1, cx + cwid - 2, yt, c);
        tm(px, (cx + cwid / 2) as f32, (gy + gh - 4) as f32, format!("{}", i + 1), F::Micro, if off { LGREY } else { TXT2 }, Al::C);
    }
    if r.hovered() {
        st.help = "STEP: paint the steps with the pointer (up = more, down = less). steps after LENGTH are skipped".into();
    }
    if r.dragged() || r.clicked() {
        if let Some(p) = r.interact_pointer_pos() {
            let i = (((p.x / 2.0) as i32 - gx - 1) / cwid).clamp(0, 15) as usize;
            let v = ((mid as f32 - p.y / 2.0) / (gh / 2 - 3) as f32).clamp(-1.0, 1.0);
            s.ms.steps[i] = (v * 8.0).round() / 8.0;
            s.touch();
        }
    }
    let ry = gy + gh + 5;
    tm(px, gx as f32, (ry + 4) as f32, "RATE", F::Tiny, INK, Al::L);
    let mut bx = gx + 26;
    for (i, d) in STEP_DIVS.iter().enumerate() {
        let w0 = bw(d, F::Tiny, 3);
        if btn(px, ui, st, &format!("sr{i}"), bx, ry, w0, 9, d, if step_idx(s.ms.step_rate) == i { Sty::ChipRed } else { Sty::Chip }, "one step lasts this long").clicked() {
            s.ms.step_rate = i as f32 / 3.0;
            s.touch();
        }
        bx += w0 + 2;
    }
    bx += 8;
    for (lab, id, help) in [("⚄ NEW", "snew", "new random steps"), ("FLAT", "sflat", "all steps to zero"), ("RAMP", "sramp", "steps rise from -1 to +1")] {
        let w0 = bw(lab, F::Tiny, 3) + 4;
        if btn(px, ui, st, id, bx, ry, w0, 9, lab, Sty::Chip, help).clicked() {
            match id {
                "snew" => {
                    let mut rn = s.next_seed();
                    let sd = (rn.f() * 99999.0) as u32;
                    s.ms.reseed(sd);
                }
                "sflat" => s.ms.steps = [0.0; 16],
                _ => {
                    for i in 0..16 {
                        s.ms.steps[i] = if i < n { -1.0 + 2.0 * i as f32 / (n.max(2) - 1) as f32 } else { 0.0 };
                    }
                }
            }
            s.touch();
        }
        bx += w0 + 2;
    }
    let lv = (s.ms.step_len as f32 - 1.0) / 15.0;
    if let Some(v) = slider(px, ui, st, "slen", gx, ry + 13, 180, "LENGTH", lv, &format!("{} steps", s.ms.step_len), "LENGTH: how many steps run before it starts again (odd lengths drift against the bar)") {
        s.ms.step_len = (1.0 + v * 15.0).round() as u8;
        s.touch();
    }

    // ---- FOLLOW
    let (x, y, w, h) = (wx + 313, wy + 137, 150, 124);
    panel(px, x, y, w, h, "FOLLOW", "");
    tm(px, (x + 5) as f32, (y + 16) as f32, "your input's loudness", F::Tiny, TXT2, Al::L);
    let (gx, gy, gw, gh) = (x + 5, y + 22, 140, 50);
    px.fill(gx, gy, gw, gh, WHITE);
    px.rect(gx, gy, gw, gh, INK);
    {
        let mut sb = Sub::new(px, 0, 0, LW as i32, LH as i32);
        mod_disp(&mut sb, 3, gx + 1, gy + 2, gw - 2, gh - 4, &st.hist[3], &s.ms.steps, 0);
    }
    if let Some(v) = slider(px, ui, st, "fsens", gx, gy + gh + 5, 140, "SENS", s.ms.follow, &format!("{}", (s.ms.follow * 100.0).round()), "SENS: how quiet an input still opens it all the way") {
        s.ms.follow = v;
        s.touch();
    }
    if let Some(v) = slider(px, ui, st, "frel", gx, gy + gh + 17, 140, "FALL", s.ms.follow_rel, &format!("{}", (s.ms.follow_rel * 100.0).round()), "FALL: how slowly it falls back after a hit (left fast, right slow)") {
        s.ms.follow_rel = v;
        s.touch();
    }
    tm(px, (x + 5) as f32, (y + h - 9) as f32, targets(s, 3).chars().take(34).collect::<String>(), F::Micro, TXT2, Al::L);

    // ---- DICE
    let (x, y, w, h) = (wx + 467, wy + 137, 152, 124);
    panel(px, x, y, w, h, "DICE", "");
    tm(px, (x + 5) as f32, (y + 16) as f32, "a new random value on the grid", F::Tiny, TXT2, Al::L);
    let (gx, gy, gw, gh) = (x + 5, y + 22, 142, 50);
    px.fill(gx, gy, gw, gh, WHITE);
    px.rect(gx, gy, gw, gh, INK);
    {
        let mut sb = Sub::new(px, 0, 0, LW as i32, LH as i32);
        mod_disp(&mut sb, 4, gx + 1, gy + 2, gw - 2, gh - 4, &st.hist[4], &s.ms.steps, 0);
    }
    let ry = gy + gh + 4;
    let mut bx = gx;
    for (i, d) in DICE_DIVS.iter().enumerate() {
        let w0 = bw(d, F::Micro, 1) + 1;
        if btn(px, ui, st, &format!("dr{i}"), bx, ry, w0, 9, d, if dice_idx(s.ms.dice_rate) == i { Sty::ChipRed } else { Sty::Chip }, "a new value every ...").clicked() {
            s.ms.dice_rate = i as f32 / 5.0;
            s.touch();
        }
        bx += w0 + 1;
    }
    if let Some(v) = slider(px, ui, st, "dgl", gx, ry + 13, 142, "GLIDE", s.ms.dice_glide, &format!("{}", (s.ms.dice_glide * 100.0).round()), "GLIDE: jump (left) or slide (right) to the next value") {
        s.ms.dice_glide = v;
        s.touch();
    }
    if btn(px, ui, st, "dnew", gx, ry + 25, 50, 9, "⚄ NEW DICE", Sty::Chip, "a different row of random values").clicked() {
        s.ms.dice_seed = s.ms.dice_seed.wrapping_add(1);
        s.touch();
    }
    tm(px, (x + 5) as f32, (y + h - 9) as f32 + 0.0, targets(s, 4).chars().take(34).collect::<String>(), F::Micro, TXT2, Al::L);
}

fn op_short(op: u8) -> &'static str {
    ["bends a value", "ring mod", "sidechain pump", "breathing crush", "tape pitch", "vocoder", "stutters on hits", "scales a value", "bit AND", "bit XOR"][op as usize % 10]
}

/// a disc being burned: the laser comes in from above. A burns the whole disc,
/// B only the outer half (the response). spins while hovered
fn burn_icon(px: &mut Px, x: i32, y: i32, half: bool, hov: bool, t: f32) {
    let (cx, cy, r) = (x + 6, y + 6, 5.2f32);
    let rot = if hov { t * 8.0 } else { 0.0 };
    for yy in -6..=6 {
        for xx in -6..=6 {
            let d = ((xx * xx + yy * yy) as f32).sqrt();
            if d > r + 0.3 {
                continue;
            }
            let a = (yy as f32).atan2(xx as f32) + rot;
            let c = if d > r - 0.8 {
                WHITE
            } else if d < 1.3 {
                WHITE
            } else if d < 2.3 {
                RED
            } else if (!half || d > 3.6) && ((a * 3.0).sin() > 0.0) == ((xx + yy) % 2 == 0) {
                INK
            } else {
                RED
            };
            px.set(cx + xx, cy + yy, c);
        }
    }
    // the laser
    px.line((cx + 8) as f32, (y - 1) as f32, (cx + 2) as f32, (cy - 2) as f32, WHITE);
    let sp = if hov { ((t * 12.0) as i32) % 2 } else { 0 };
    px.set(cx + 1 + sp, cy - 4, WHITE);
    px.set(cx + 3, cy - 3 + sp, WHITE);
}

// ------------------------------------------------------------------ ADVANCED: the disc (0.2)

const DK_HELP: [&str; 5] = [
    "CD-R: warm and a little dull, every turn gets a soft knee. a burned CD that has been played a lot",
    "DVD: clear and wide, left and right read a hair apart, every turn a bit wider",
    "MINIDISC: mid-focused and squeezed, the loop pumps against what you play",
    "SCRATCHED: alive and unsteady. the spindle wobbles and pieces drop out, always on the grid",
    "BURNT: clipped, crushed and broken up. the loud one",
];
const LK_HELP: [&str; 7] = [
    "CLEAN: reads clean, only a little darker every pass",
    "WORN: a worn track. the top goes, it saturates: warm and soft",
    "SCRATCH: a scratch at one spot of the turn. the echo sticks there and repeats, always at the same place",
    "PITCH: reads too fast or too slow, every pass is shifted (CHANGE picks the interval)",
    "REVERSE: reads against the spin. what passes comes back backwards",
    "SMEAR: an out-of-focus laser. the echo blurs into a wash",
    "FILTER: a singing filter the echo passes every turn, so every repeat goes one step further. CHANGE: left darker, middle a band, right thinner",
];
const LK_SHORT: [&str; 7] = ["CLN", "WORN", "SCR", "PIT", "REV", "SMR", "FLT"];
const DP_SUB: [&str; 10] = [
    "warm tape-like echo",
    "slow ping-pong, dark and wobbly",
    "every turn an octave lower",
    "climbs up an octave, blurs out",
    "one bar, the middle comes back backwards",
    "sticks and skips on the beat",
    "short, pumping, drums",
    "swung ping-pong",
    "fifths and fourths walk around",
    "the loud one",
];
// what lights up on the disc (Ui::dpeek)
const PK_TIME: u8 = 1;
const PK_TURNS: u8 = 2;
const PK_SPREAD: u8 = 3;
const PK_AGE: u8 = 4;
const PK_WOW: u8 = 5;
const PK_TONE: u8 = 6;
const PK_SWING: u8 = 7;
const PK_FEEL: u8 = 8;
const PK_KIND: u8 = 9;
const PK_LASER: u8 = 10;

fn laser_amt_txt(l: &LaserP) -> String {
    match l.kind {
        3 => {
            let v = PITCH_SEMIS[((l.amt * (PITCH_SEMIS.len() - 1) as f32).round() as usize).min(PITCH_SEMIS.len() - 1)];
            if v.abs() < 1.0 {
                if v < 0.0 { "-1/4".into() } else { "+1/4".into() }
            } else {
                format!("{:+}", v as i32)
            }
        }
        4 => ["1/16", "1/8", "3/16"][((l.amt * 2.0).round() as usize).min(2)].into(),
        2 => format!("x{}", 1 + (l.amt * 3.0).round() as i32),
        6 => {
            let hz = 220.0 * 2f32.powf(l.amt * 4.5);
            let w = if l.amt < 0.35 { "DARK" } else if l.amt > 0.65 { "THIN" } else { "BAND" };
            if hz >= 1000.0 { format!("{w} {:.1}k", hz / 1000.0) } else { format!("{w} {:.0}", hz) }
        }
        _ => format!("{}", (l.amt * 100.0).round()),
    }
}

/// a point on the spiral, `u` turns from where the input is burned in.
/// `wob` makes the track eier (WOW), `fe` squeezes or stretches it outward (FEEL)
#[allow(clippy::too_many_arguments)]
fn spiral_pt(cx: f32, cy: f32, r0: f32, pitch: f32, u: f32, wind: f32, wob: f32, fe: f32, t: f32) -> (f32, f32) {
    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * u;
    let q = u / wind.max(1.0);
    let r = r0 + pitch * u * (1.0 + fe * 0.18 * (q - 0.5)) + wob * 3.5 * q * (3.0 * a + t * 2.2).sin();
    (cx + r * a.cos(), cy + r * a.sin())
}

fn ring(px: &mut Px, cx: f32, cy: f32, r: f32, c: u8) {
    let n = ((r * std::f32::consts::TAU) as i32 * 2).max(8);
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        px.set((cx + r * a.cos()).round() as i32, (cy + r * a.sin()).round() as i32, c);
    }
}

fn disk(px: &mut Px, cx: f32, cy: f32, r: f32, c: u8) {
    let ri = r.ceil() as i32;
    for y in -ri..=ri {
        for x in -ri..=ri {
            if ((x * x + y * y) as f32) <= r * r {
                px.set(cx as i32 + x, cy as i32 + y, c);
            }
        }
    }
}

/// a little picture of a disc type
fn kind_icon(px: &mut Px, k: usize, cx: f32, cy: f32, r: f32, fg: u8, bg: u8) {
    if k == 2 {
        // MINIDISC: the shell with a window
        px.fill((cx - r) as i32, (cy - r) as i32, (2.0 * r) as i32 + 1, (2.0 * r) as i32 + 1, bg);
        px.rect((cx - r) as i32, (cy - r) as i32, (2.0 * r) as i32 + 1, (2.0 * r) as i32 + 1, fg);
        px.fill((cx - r * 0.5) as i32, (cy - r + 2.0) as i32, (r) as i32, 3, fg);
        ring(px, cx, cy + 1.0, r * 0.45, fg);
        return;
    }
    disk(px, cx, cy, r, bg);
    ring(px, cx, cy, r, fg);
    ring(px, cx, cy, r * 0.28, fg);
    match k {
        0 => {
            // CD-R: the dye layer, an outer band of dither
            let ri = r as i32;
            for y in -ri..=ri {
                for x in -ri..=ri {
                    let d = ((x * x + y * y) as f32).sqrt();
                    if d > r * 0.6 && d < r - 1.0 && bay(cx as i32 + x, cy as i32 + y) < 0.4 {
                        px.set(cx as i32 + x, cy as i32 + y, fg);
                    }
                }
            }
        }
        1 => {
            ring(px, cx, cy, r * 0.62, fg);
            ring(px, cx, cy, r * 0.8, fg);
        }
        3 => {
            px.line(cx - r * 0.7, cy - r * 0.2, cx + r * 0.3, cy + r * 0.6, fg);
            px.line(cx - r * 0.2, cy - r * 0.75, cx + r * 0.75, cy - r * 0.1, fg);
        }
        _ => {
            disk(px, cx + r * 0.35, cy - r * 0.3, r * 0.3, fg);
            disk(px, cx - r * 0.45, cy + r * 0.4, r * 0.18, fg);
        }
    }
}

/// an instrument display you drag: a picture, its number, a meter for how hard it is set
#[allow(clippy::too_many_arguments)]
fn tile(px: &mut Px, ui: &egui::Ui, st: &mut Ui, id: &str, x: i32, y: i32, w: i32, h: i32, name: &str, num: &str, v: f32, peek: u8, help: &str, art: &mut dyn FnMut(&mut Px, i32, i32, i32, i32)) -> Option<f32> {
    let r = hit(ui, id, x, y, w, h);
    let hot = r.hovered() || r.dragged();
    px.fill(x, y, w, h, WHITE);
    px.rect(x, y, w, h, if hot { RED } else { INK });
    tm(px, (x + 3) as f32, (y + 5) as f32, name, F::Tiny, INK, Al::L);
    let v = v.clamp(0.0, 1.0);
    tm(px, (x + w - 3) as f32, (y + 5) as f32, num, F::Small, if v > 0.75 { RED } else { INK }, Al::R);
    art(px, x + 3, y + 10, w - 6, h - 15);
    // how hard: a meter along the bottom, red in the last quarter
    let mw = w - 6;
    let fill = (v * mw as f32).round() as i32;
    px.hline(x + 3, x + 3 + mw - 1, y + h - 3, LGREY);
    for q in 0..fill {
        let c = if q as f32 > mw as f32 * 0.75 { RED } else { INK };
        px.set(x + 3 + q, y + h - 3, c);
        px.set(x + 3 + q, y + h - 4, c);
    }
    if hot {
        st.help = help.to_string();
        st.dpeek = peek;
    }
    if r.dragged() {
        let d = r.drag_delta();
        let dv = (d.x - d.y) / 2.0 / (w as f32 * 1.2);
        if dv != 0.0 {
            return Some((v + dv).clamp(0.0, 1.0));
        }
    }
    if r.double_clicked() {
        return Some(0.5);
    }
    None
}

/// one sine-ish line across a picture
fn wave_line(px: &mut Px, x: i32, y: i32, w: i32, h: i32, amp: f32, cyc: f32, c: u8) {
    let mid = y as f32 + h as f32 / 2.0;
    let mut prev = mid;
    for xx in 0..w {
        let yy = mid - (xx as f32 / w as f32 * cyc * std::f32::consts::TAU).sin() * amp * (h as f32 / 2.0 - 1.0);
        if xx > 0 {
            px.line((x + xx - 1) as f32, prev, (x + xx) as f32, yy, c);
        }
        prev = yy;
    }
}

#[allow(clippy::too_many_arguments)]
fn disc_page(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, vis: &Vis, beat: f64, t: f32, id: u32, ab: usize, eps: &HashMap<u32, [f32; 6]>) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let Some(l) = s.find(id).copied() else { return };
    st.dpeek_last = st.dpeek;
    st.dpeek = 0;
    let (wx, wy, ww, wh) = (8, 26, 624, 368);
    window(px, wx, wy, ww, wh);
    st.help = "THE DISC: what you play is burned on the inside and wanders outward one winding per turn (one repeat). every laser it passes reads it and changes it".into();
    px.fill(wx + 4, wy + 3, 5, 5, lcol(l.ty));
    px.rect(wx + 4, wy + 3, 5, 5, WHITE);
    let title = format!("{} DISC · ADVANCED", short(l.id));
    tm(px, (wx + 12) as f32, (wy + 6) as f32, &title, F::Label, WHITE, Al::L);
    // disc presets
    let np = DISC_PRESETS.len();
    let mut x = wx + 20 + tw(&title, F::Label);
    let apply = |s: &mut State, i: usize| {
        s.dpre = i as u8;
        if let Some(l) = s.find_mut(id) {
            apply_disc(l, &DISC_PRESETS[i].1);
        }
        s.touch();
    };
    if btn(px, ui, st, "dpp", x, wy + 2, 9, 8, "◄", Sty::T, "previous disc preset").clicked() {
        apply(s, (s.dpre as usize + np - 1) % np);
    }
    x += 11;
    let r = hit(ui, "dpname", x, wy + 2, 78, 8);
    px.fill(x, wy + 2, 78, 8, WHITE);
    px.rect(x, wy + 2, 78, 8, if r.hovered() { RED } else { INK });
    tm(px, (x + 3) as f32, (wy + 6) as f32, DISC_PRESETS[(s.dpre as usize).min(np - 1)].0, F::Small, INK, Al::L);
    tm(px, (x + 74) as f32, (wy + 6) as f32, "▾", F::Small, INK, Al::R);
    if r.hovered() {
        st.help = "disc presets: a disc, its lasers and how it spins (sets A and B)".into();
    }
    if r.clicked() {
        st.menu = if st.menu == Menu::Disc { Menu::None } else { Menu::Disc };
    }
    x += 80;
    if btn(px, ui, st, "dpn", x, wy + 2, 9, 8, "►", Sty::T, "next disc preset").clicked() {
        apply(s, (s.dpre as usize + 1) % np);
    }
    let cw = bw("× CLOSE", F::Small, 3);
    if btn(px, ui, st, "advclose", wx + ww - 3 - cw, wy + 2, cw, 8, "× CLOSE", Sty::TOn, "back to the layers").clicked() {
        st.adv = false;
    }
    tm(px, (wx + ww - 8 - cw) as f32, (wy + 6) as f32, if ab == 0 { "EDITING CALL A" } else { "EDITING RESPONSE B" }, F::Small, WHITE, Al::R);
    how_button(px, ui, st, wx + ww - 8 - cw - tw("EDITING RESPONSE B", F::Small) - 8, wy + 2);
    layer_mix(px, ui, st, s, id, wx + ww - 8 - cw - tw("EDITING RESPONSE B", F::Small) - 8 - bw("? HOW IT WORKS", F::Small, 3) - 8, wy + 2);

    // what plays right now (mods, morph and A/B included) and what you set
    let e = eps.get(&id).copied().unwrap_or(l.p[ab]);
    let pv = l.p[ab];
    let dk = l.dk;
    let kind = (l.mode[ab] as usize).min(4);
    let tb = SPINB[spin_idx(e[0])];
    let turns_now = DiscP { turns: e[1], age: e[3], ..dk }.turns_n();
    let wind = turns_now.round().clamp(2.0, 7.0);
    let turn = (beat.max(0.0) / tb).rem_euclid(1.0) as f32;
    let pk = st.dpeek_last;

    // ---- the disc itself: the same coating as in the main window (its
    // patterns move with the values), seen from the top on the dotted well
    let (bx, by, bwd, bh) = (wx + 4, wy + 14, 324, 350);
    let (cx, cy) = ((bx + bwd / 2) as f32, (by + 150) as f32);
    let rr = 128.0f32;
    let rot = turn * TAU;
    let (r0, r1) = (28.0f32, rr - 7.0);
    let pitch = (r1 - r0) / wind;
    let (age, wow, tone) = (e[3], e[2], e[5]);
    let fe = (dk.feel - 0.5) * 2.0;
    let ri = rr as i32 + 1;
    {
        let mut b = Sub::new(px, bx, by, bwd, bh);
        for y in 0..bh {
            for x in 0..bwd {
                b.seti(x, y, if x % 8 == 4 && y % 8 == 4 { DOT } else { WELL });
            }
        }
        let md = mode_name(&l, ab);
        let lrot = st.rot.get(&l.id).copied().unwrap_or(0.0);
        let (scx, scy, sr) = ((cx - bx as f32) as i32, (cy - by as f32) as i32, rr as i32);
        view::disc(&mut b, scx, scy, sr, sr, 0, &l, md, lrot, &e, t, INK, false, true);
        let crack = ((st.depth - 0.7) / 0.3).clamp(0.0, 1.0);
        view::cracks(&mut b, scx, scy, sr, sr, l.seed, crack, st.hurt_sel, lrot, t, WELL);
    }
    px.rect(bx, by, bwd, bh, INK);
    // TONE: a sheen that turns with the disc; BURNT: holes burned through
    for yy in -ri..=ri {
        for xx in -ri..=ri {
            let (fx, fy) = (xx as f32, yy as f32);
            let r = (fx * fx + fy * fy).sqrt();
            if r > rr - 2.0 || r < 24.0 {
                continue;
            }
            let (gx, gy) = (cx as i32 + xx, cy as i32 + yy);
            let a = fy.atan2(fx);
            let sh = (2.0 * (a - rot)).cos();
            if sh > 0.93 - tone * 0.12 && bay(gx, gy) < 0.25 + tone * 0.35 {
                px.set(gx, gy, if pk == PK_TONE { RED } else { WHITE });
            }
            if kind == 4 && hash((gx / 7) as i64, (gy / 7) as i64, 4) < 0.08 {
                px.set(gx, gy, WELL);
            }
        }
    }
    if kind == 2 {
        // MINIDISC: the shell around it
        let (sx, sy, sw) = (cx as i32 - ri - 6, cy as i32 - ri - 6, 2 * ri + 12);
        for q in 0..3 {
            px.rect(sx + q, sy + q, sw - 2 * q, sw - 2 * q, if q == 1 { GREY } else { INK });
        }
        px.fill(sx + sw / 2 - 30, sy, 60, 6, INK);
    }
    if kind == 3 {
        // SCRATCHED: scratches that turn with the disc
        for k in 0..7 {
            let a0 = hash(k, 3, 3) * TAU + rot;
            let rs = 40.0 + hash(k, 4, 3) * 80.0;
            let len = 0.25 + hash(k, 5, 3) * 0.4;
            let (x0, y0) = (cx + rs * a0.cos(), cy + rs * a0.sin());
            let (x1, y1) = (cx + (rs + 14.0) * (a0 + len).cos(), cy + (rs + 14.0) * (a0 + len).sin());
            px.line(x0, y0, x1, y1, INK);
        }
    }
    for (r, c) in [(rr, INK), (rr - 3.0, GREY), (23.0, INK), (8.0, INK)] {
        ring(px, cx, cy, r, if pk == PK_TIME && r == rr { RED } else { c });
    }
    if pk == PK_TIME {
        ring(px, cx, cy, rr + 1.0, RED);
    }
    for q in 10..22 {
        let a = rot - FRAC_PI_2;
        px.set((cx + q as f32 * a.cos()).round() as i32, (cy + q as f32 * a.sin()).round() as i32, INK);
    }

    // the lasers, in order along the turn (SWING moves the ones on odd 1/16s)
    let mut ord: Vec<(u8, usize)> = (0..3).map(|k| (dk.las[k].pos.clamp(1, 16), k)).collect();
    ord.sort();
    let swing_off = |p: u8| -> f32 {
        let at = p as f64 / 16.0 * tb;
        let six = at / 0.25;
        if (six - six.round()).abs() < 0.08 && (six.round() as i64) % 2 != 0 {
            dk.swing * (0.25 / 3.0) / tb as f32
        } else {
            0.0
        }
    };
    let lpos = |k: usize| dk.las[k].pos.clamp(1, 16) as f32 / 16.0 + swing_off(dk.las[k].pos.clamp(1, 16));
    // which laser an echo passed last, `u` turns after it was burned in
    let last_of = |u: f32| -> Option<usize> {
        let fr = u.fract();
        let mut last = None;
        for &(_, k) in &ord {
            if lpos(k) <= fr + 1e-4 {
                last = Some(k);
            }
        }
        if last.is_none() && u >= 1.0 {
            last = ord.last().map(|o| o.1);
        }
        last
    };
    // the spiral track: after every laser it looks like what that laser does to it; AGE crumbles the outside
    {
        let mut u = 0.0f32;
        let mut k = 0i64;
        let red_track = matches!(pk, PK_TURNS | PK_WOW | PK_FEEL);
        while u < wind {
            let (x0, y0) = spiral_pt(cx, cy, r0, pitch, u, wind, wow, fe, t);
            let (xi, yi) = (x0.round() as i32, y0.round() as i32);
            let q = u / wind;
            let crumble = age * q * q;
            let gone = hash(k / 3, 9, 1) < crumble * 0.55;
            let base = if red_track { RED } else { INK };
            if !gone {
                match last_of(u).map(|k| dk.las[k].kind) {
                    None | Some(0) => px.set(xi, yi, base),
                    Some(1) => {
                        if bay(xi, yi) < 0.6 {
                            px.set(xi, yi, base);
                        }
                    }
                    Some(2) => {
                        if k % 9 < 6 {
                            px.set(xi, yi, base);
                        }
                    }
                    Some(3) => {
                        px.set(xi, yi, base);
                        let (x1, y1) = spiral_pt(cx, cy, r0 + 2.0, pitch, u, wind, wow, fe, t);
                        if k % 2 == 0 {
                            px.set(x1.round() as i32, y1.round() as i32, GREY);
                        }
                    }
                    Some(4) => {
                        if k % 4 == 0 {
                            px.fill(xi, yi, 2, 1, base);
                        }
                    }
                    _ => {
                        px.set(xi, yi, base);
                        px.set(xi + 1, yi, GREY);
                        px.set(xi, yi + 1, GREY);
                    }
                }
            }
            // AGE: patina dots on the outer windings
            if crumble > 0.05 && hash(k, 21, 2) < crumble * 0.35 {
                px.set(xi + 1, yi + 1, if pk == PK_AGE { RED } else { GREY });
            }
            if pk == PK_AGE && q > 0.5 && k % 3 == 0 {
                px.set(xi, yi, RED);
            }
            k += 1;
            u += 0.8 / (TAU * (r0 + pitch * u));
        }
    }
    // 16 sectors around the rim
    for k in 0..16 {
        let a = -FRAC_PI_2 + TAU * k as f32 / 16.0;
        let (c, sn) = (a.cos(), a.sin());
        let l = if k % 4 == 0 { 6.0 } else { 3.0 };
        px.line(cx + (rr + 2.0) * c, cy + (rr + 2.0) * sn, cx + (rr + 2.0 + l) * c, cy + (rr + 2.0 + l) * sn, if pk == PK_TIME { RED } else { INK });
    }
    tm(px, cx + 3.0, cy - r0 + 1.0, "IN", F::Micro, RED, Al::L);
    px.fill(cx as i32 - 1, (cy - r0) as i32 - 1, 3, 3, RED);

    let glow: [f32; 3] = std::array::from_fn(|k| vis.d_glow[k].load(Ordering::Relaxed));
    let pans = [-1.0f32, 1.0, 0.0];
    for k in 0..3 {
        let la = dk.las[k];
        let a = -FRAC_PI_2 + TAU * lpos(k);
        let (c, sn) = (a.cos(), a.sin());
        let g = (glow[k] * 6.0).min(1.0);
        let (hx, hy) = (cx + (rr + 15.0) * c, cy + (rr + 15.0) * sn);
        let lit = pk == PK_LASER + k as u8 || (pk == PK_SWING && swing_off(la.pos) > 0.0);
        if (g > 0.05 || lit) && st.menu == Menu::None {
            px.ln([cx + 24.0 * c, cy + 24.0 * sn], [cx + rr * c, cy + rr * sn], RED, 1.0 + if lit { 4.0 } else { g * 3.0 });
        }
        px.line_d(cx + 24.0 * c, cy + 24.0 * sn, cx + (rr + 9.0) * c, cy + (rr + 9.0) * sn, RED, 3, 0);
        let (bx0, by0) = (hx.round() as i32 - 9, hy.round() as i32 - 5);
        let r = hit(ui, ("lzr", k), bx0, by0, 18, 10);
        let hot = r.hovered() || r.dragged();
        px.fill(bx0 + 1, by0 + 1, 18, 10, INK);
        px.fill(bx0, by0, 18, 10, if hot || lit { INK } else { RED });
        px.rect(bx0, by0, 18, 10, INK);
        tm(px, bx0 as f32 + 4.0, by0 as f32 + 5.0, format!("{}", k + 1), F::Small, WHITE, Al::C);
        tm(px, bx0 as f32 + 12.5, by0 as f32 + 5.0, LK_SHORT[(la.kind as usize).min(6)], F::Micro, WHITE, Al::C);
        // SPREAD: where it sits between left and right, a small mark under the head
        if pk == PK_SPREAD {
            let pan = (pans[k] * e[4] * 2.0 * 0.45).clamp(-1.0, 1.0);
            px.fill(bx0 + 9 + (pan * 8.0) as i32 - 1, by0 + 12, 3, 3, RED);
        }
        if hot {
            st.help = format!("LASER {} · {} at {}/16 of the turn. drag it around the rim. {}", k + 1, LASER_KINDS[(la.kind as usize).min(6)], la.pos, LK_HELP[(la.kind as usize).min(6)]);
            st.dpeek = PK_LASER + k as u8;
        }
        if r.dragged() {
            if let Some(p) = r.interact_pointer_pos() {
                let (dx, dy) = (p.x / 2.0 - cx, p.y / 2.0 - cy);
                let u = ((dy.atan2(dx) + FRAC_PI_2) / TAU).rem_euclid(1.0);
                let mut pos = (u * 16.0).round() as u8;
                if pos == 0 {
                    pos = 16;
                }
                if let Some(lm) = s.find_mut(id) {
                    if lm.dk.las[k].pos != pos {
                        lm.dk.las[k].pos = pos;
                        s.touch();
                    }
                }
            }
        }
    }

    // the echoes: every hit rides the spiral outward and takes the shape of the last laser
    let fb = DiscP::fb(e[1]);
    {
        let mut dots: Vec<(f64, f32)> = (0..crate::spiral::NH).map(|k| (f64::from_bits(vis.d_hits[k].load(Ordering::Relaxed)), vis.d_hlv[k].load(Ordering::Relaxed))).collect();
        dots.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (b0, lv) in dots {
            let u = ((beat - b0) / tb) as f32;
            if !(0.0..wind).contains(&u) {
                continue;
            }
            let level = lv * fb.powf(u.floor()) * (1.0 - (u / wind).powi(4));
            if level < 0.015 {
                continue;
            }
            let fr = u.fract();
            let flash = ord.iter().any(|&(_, k)| (0.0..0.03).contains(&(fr - lpos(k))));
            let (x0, y0) = spiral_pt(cx, cy, r0, pitch, u, wind, wow, fe, t);
            let (xi, yi) = (x0.round() as i32, y0.round() as i32);
            let sz = (3.0 + 5.0 * level.min(1.0).sqrt()).round() as i32;
            let h = sz / 2;
            match last_of(u).map(|k| dk.las[k].kind) {
                None => px.fill(xi - h, yi - h, sz, sz, INK),
                Some(0) => {
                    px.fill(xi - h, yi - h, sz, sz, WHITE);
                    px.rect(xi - h, yi - h, sz, sz, INK);
                }
                Some(1) => px.tone(xi - h - 1, yi - h - 1, sz + 2, sz + 2, 0.55, INK),
                Some(2) => {
                    px.line((xi - h - 1) as f32, (yi - h - 1) as f32, (xi + h + 1) as f32, (yi + h + 1) as f32, INK);
                    px.line((xi - h - 1) as f32, (yi + h + 1) as f32, (xi + h + 1) as f32, (yi - h - 1) as f32, INK);
                }
                Some(3) => {
                    for q in 0..=h + 1 {
                        px.set(xi - (h + 1 - q), yi - q, INK);
                        px.set(xi + (h + 1 - q), yi - q, INK);
                        px.set(xi - (h + 1 - q), yi + q, INK);
                        px.set(xi + (h + 1 - q), yi + q, INK);
                    }
                }
                Some(4) => {
                    for q in 0..=sz {
                        px.vline(xi - h + q, yi - (sz - q) / 2, yi + (sz - q) / 2, INK);
                    }
                }
                _ => {
                    for j in -2..=2 {
                        let (xs, ys) = spiral_pt(cx, cy, r0, pitch, u - j as f32 * 0.012, wind, wow, fe, t);
                        px.fill(xs.round() as i32, ys.round() as i32, 2, 2, if j == 0 { INK } else { GREY });
                    }
                }
            }
            if flash {
                px.rect(xi - h - 3, yi - h - 3, sz + 6, sz + 6, RED);
            }
        }
    }
    // tag: the disc type
    let kn = DISC_KINDS[kind];
    if !st.how {
        px.fill(bx + 5, by + 5, tw(kn, F::Big) + 10, 20, WHITE);
        px.rect(bx + 5, by + 5, tw(kn, F::Big) + 10, 20, if pk == PK_KIND { RED } else { INK });
        px.t((bx + 10) as f32, (by + 7) as f32, kn, F::Big, INK, Al::L);
    }

    // ECHOES under the disc: what one hit becomes over two bars
    let (gx, gy, gw, gh) = (bx + 6, by + bh - 52, bwd - 12, 34);
    tm(px, (gx + if st.how { 8 } else { 0 }) as f32, (gy - 5) as f32, "ECHOES · what one hit becomes over two bars · red = a laser changed it", F::Tiny, INK, Al::L);
    px.fill(gx, gy, gw, gh, WHITE);
    px.rect(gx, gy, gw, gh, INK);
    for bt in 1..8 {
        let x = gx + (bt as f32 / 8.0 * gw as f32) as i32;
        px.vline(x, gy + 1, gy + gh - 2, if bt == 4 { GREY } else { LGREY });
    }
    let tempo = vis.tempo.load(Ordering::Relaxed).max(20.0);
    let feel_b = fe * 0.025 * tempo / 60.0;
    let tbf = tb as f32;
    let fbn = fb * (0.97 - age * 0.12);
    'outer: for n in 0..64 {
        for &(_, k) in &ord {
            let la = dk.las[k];
            let tau = n as f32 * (tbf + feel_b) + lpos(k) * tbf;
            if tau > 8.0 {
                break 'outer;
            }
            let lv = la.lvl * fbn.powi(n);
            if lv > 0.02 && tau > 0.0 {
                let x = gx + (tau / 8.0 * gw as f32) as i32;
                let hh = ((gh - 4) as f32 * lv.min(1.0)).round().max(1.0) as i32;
                let changed = n > 0 || la.kind != 0;
                px.fill(x - 1, gy + gh - 2 - hh, 3, hh, if changed { RED } else { INK });
            }
        }
    }
    px.fill(gx + 1, gy + 1, 2, gh - 2, INK);
    let info = format!("1 TURN = {} · {}", SPINS[spin_idx(e[0])], if turns_now >= 99.0 { "NEVER ENDS".to_string() } else { format!("≈{} TURNS", turns_now.round()) });
    tm(px, (gx + gw) as f32, (gy - 5) as f32, info, F::Tiny, RED, Al::R);

    // ---- the controls, each one a picture
    let (px0, pw) = (wx + 332, 288);
    let gap = 4;
    let tw3 = (pw - 2 * gap) / 3;
    let mut y = wy + 14;
    // DISC TYPE: five little discs
    let kw = (pw - 4 * 3) / 5;
    for k in 0..5 {
        let xx = px0 + k as i32 * (kw + 3);
        let on = kind == k;
        let r = hit(ui, ("dk", k), xx, y, kw, 36);
        let hov = r.hovered();
        px.fill(xx, y, kw, 36, if on { INK } else if hov { WHITE } else { CHIP });
        px.rect(xx, y, kw, 36, if hov { RED } else { INK });
        kind_icon(px, k, (xx + kw / 2) as f32, (y + 14) as f32, 10.0, if on { WHITE } else { INK }, if on { INK } else { WHITE });
        tm(px, (xx + kw / 2) as f32, (y + 31) as f32, DISC_KINDS[k], F::Micro, if on { WHITE } else { INK }, Al::C);
        if hov {
            st.help = DK_HELP[k].into();
            st.dpeek = PK_KIND;
        }
        if r.clicked() {
            if let Some(lm) = s.find_mut(id) {
                lm.mode[ab] = k as u8;
            }
            s.touch();
        }
    }
    y += 40;
    let setp = |s: &mut State, j: usize, v: f32| {
        if let Some(lm) = s.find_mut(id) {
            lm.p[ab][j] = v;
        }
        s.touch();
    };
    let tcell = |i: i32| px0 + i * (tw3 + gap);
    let th = 46;
    // TIME: how long one turn is, as a piece of one bar
    let sidx = spin_idx(pv[0]);
    if let Some(v) = tile(px, ui, st, "t_time", tcell(0), y, tw3, th, "TURN", SPINS[sidx], pv[0], PK_TIME, "TURN: how long one turn of the disc takes = the time between two passes of one laser. changing it glides like a tape slowing down", &mut |px, x, y, w, h| {
        let beats = SPINB[sidx] as f32;
        let bars = 2.0;
        let bw_ = w as f32 / (bars * 4.0);
        for b in 0..=8 {
            px.vline(x + (b as f32 * bw_) as i32, y + h - 6, y + h - 2, if b % 4 == 0 { INK } else { LGREY });
        }
        let mut t0 = 0.0;
        while t0 < bars * 4.0 - 0.001 {
            let xa = x + (t0 * bw_) as i32;
            let xb = x + ((t0 + beats).min(8.0) * bw_) as i32;
            px.fill(xa + 1, y + 2, (xb - xa - 2).max(1), h - 10, if (t0 / beats) as i32 % 2 == 0 { RED } else { INK });
            t0 += beats;
        }
    }) {
        setp(s, 0, v);
    }
    // TURNS (feedback): a small spiral
    let fbp = (DiscP::fb(e[1]) * 100.0).round();
    let tn_txt = if fbp > 100.0 { format!("{fbp}% HOWL") } else if turns_now >= 99.0 { format!("{fbp}% ∞") } else { format!("{fbp}% ≈{}", turns_now.round()) };
    if let Some(v) = tile(px, ui, st, "t_turns", tcell(1), y, tw3, th, "FEEDBACK", &tn_txt, pv[1], PK_TURNS, "FEEDBACK: how much of every turn comes back, and so how many turns an echo survives. past 100 the loop builds up and howls into the disc's saturation", &mut |px, x, y, w, h| {
        let (scx, scy) = ((x + w / 2) as f32, (y + h / 2) as f32);
        let wn = turns_now.round().clamp(1.0, 5.0);
        let rmax = (h as f32 / 2.0 - 1.0).min(w as f32 / 2.0 - 1.0);
        let mut u = 0.0f32;
        while u < wn {
            let r = 2.0 + (rmax - 2.0) * u / wn;
            let a = u * TAU;
            px.set((scx + r * a.cos()).round() as i32, (scy + r * a.sin()).round() as i32, if u > wn - 1.0 { RED } else { INK });
            u += 0.6 / (TAU * r);
        }
    }) {
        setp(s, 1, v);
    }
    // SPREAD: the three lasers between left and right
    if let Some(v) = tile(px, ui, st, "t_spread", tcell(2), y, tw3, th, "SPREAD", &format!("{}", (pv[4] * 100.0).round()), pv[4], PK_SPREAD, "SPREAD: how far the three lasers sit apart between left and right", &mut |px, x, y, w, h| {
        let mid = x + w / 2;
        px.vline(mid, y + 1, y + h - 2, LGREY);
        tm(px, (x + 1) as f32, (y + h / 2) as f32, "L", F::Micro, TXT2, Al::L);
        tm(px, (x + w - 1) as f32, (y + h / 2) as f32, "R", F::Micro, TXT2, Al::R);
        for (k, pan) in pans.iter().enumerate() {
            let p = (pan * pv[4] * 2.0 * 0.45).clamp(-1.0, 1.0);
            let xx = mid + (p * (w as f32 / 2.0 - 8.0)) as i32;
            let yy = y + 3 + k as i32 * ((h - 8) / 2);
            px.fill(xx - 2, yy, 5, 4, RED);
        }
    }) {
        setp(s, 4, v);
    }
    y += th + gap;
    // AGE: a strip of track that crumbles
    if let Some(v) = tile(px, ui, st, "t_age", tcell(0), y, tw3, th, "AGE", &format!("{}", (pv[3] * 100.0).round()), pv[3], PK_AGE, "AGE: how much one turn ages the echo: darker, thinner, more of the disc. on the disc: the outer windings crumble", &mut |px, x, y, w, h| {
        for row in 0..4 {
            let yy = y + 2 + row * (h - 4) / 4;
            for xx in 0..w {
                let q = xx as f32 / w as f32;
                let gone = hash(xx as i64 / 2, row as i64, 7) < pv[3] * q * q * 1.3;
                if !gone {
                    px.set(x + xx, yy, INK);
                }
                if hash(xx as i64, row as i64, 8) < pv[3] * q * 0.6 {
                    px.set(x + xx, yy + 1, if q > 0.75 { RED } else { GREY });
                }
            }
        }
    }) {
        setp(s, 3, v);
    }
    // WOW: the pitch wobble as a wave
    if let Some(v) = tile(px, ui, st, "t_wow", tcell(1), y, tw3, th, "WOW", &format!("{}", (pv[2] * 100.0).round()), pv[2], PK_WOW, "WOW: the spindle is not perfect. slow wow and fast flutter bend the pitch. on the disc: the spiral eiert", &mut |px, x, y, w, h| {
        px.hline(x, x + w - 1, y + h / 2, LGREY);
        wave_line(px, x, y, w, h, (pv[2] * 1.1).min(1.0), 1.5, INK);
        wave_line(px, x, y, w, h, pv[2] * 0.25, 9.0, RED);
    }) {
        setp(s, 2, v);
    }
    // TONE: a lowpass curve
    if let Some(v) = tile(px, ui, st, "t_tone", tcell(2), y, tw3, th, "TONE", &format!("{}", (pv[5] * 100.0).round()), pv[5], PK_TONE, "TONE: dark to bright, every turn on the way back. on the disc: how much it shines", &mut |px, x, y, w, h| {
        let fc = 0.1 + pv[5] * 0.8;
        let mut prev = None;
        for xx in 0..w {
            let q = xx as f32 / w as f32;
            let g = if q < fc { 1.0 } else { (1.0 - (q - fc) * 4.0).max(0.0) };
            let yy = y as f32 + 2.0 + (1.0 - g) * (h as f32 - 4.0);
            if let Some(p) = prev {
                px.line((x + xx - 1) as f32, p, (x + xx) as f32, yy, INK);
            }
            prev = Some(yy);
            if q < fc {
                px.shade(x + xx, y + h - 2, 0.6, RED);
            }
        }
        px.vline(x + (fc * w as f32) as i32, y + 1, y + h - 2, RED);
    }) {
        setp(s, 5, v);
    }
    y += th + gap;
    let setd = |s: &mut State, f: &dyn Fn(&mut DiscP)| {
        if let Some(lm) = s.find_mut(id) {
            f(&mut lm.dk);
        }
        s.touch();
    };
    // SWING: eight 1/16s, the odd ones late
    if let Some(v) = tile(px, ui, st, "t_swing", tcell(0), y, tw3, th, "SWING", &format!("{}", (dk.swing * 100.0).round()), dk.swing, PK_SWING, "SWING: echoes that land on an odd 1/16 come late (full = triplet feel). on the disc: those lasers move", &mut |px, x, y, w, h| {
        let step = w as f32 / 8.0;
        for i in 0..8 {
            let off = if i % 2 == 1 { dk.swing * step / 3.0 * 2.0 } else { 0.0 };
            let xx = x + (i as f32 * step + 2.0 + off) as i32;
            px.fill(xx, y + if i % 2 == 0 { 2 } else { 6 }, 2, h - if i % 2 == 0 { 4 } else { 8 }, if i % 2 == 1 && dk.swing > 0.01 { RED } else { INK });
        }
    }) {
        setd(s, &|d| d.swing = v);
    }
    // FEEL: early or late every turn
    let fv = fe;
    let ft = if fv.abs() < 0.04 { "0".to_string() } else if fv < 0.0 { format!("-{}ms", (-fv * 25.0).round()) } else { format!("+{}ms", (fv * 25.0).round()) };
    if let Some(v) = tile(px, ui, st, "t_feel", tcell(1), y, tw3, th, "FEEL", &ft, dk.feel, PK_FEEL, "FEEL: every turn a few ms early (rushing) or late (laid back). it adds up like a drummer. double click: on the beat", &mut |px, x, y, w, h| {
        let mid = x + w / 2;
        px.fill(mid - 1, y + 1, 2, h - 2, INK);
        tm(px, (x + 1) as f32, (y + 3) as f32, "RUSH", F::Micro, TXT2, Al::L);
        tm(px, (x + w - 1) as f32, (y + 3) as f32, "LAID", F::Micro, TXT2, Al::R);
        let len = (fv * (w as f32 / 2.0 - 4.0)) as i32;
        if len != 0 {
            let yy = y + h / 2 + 3;
            px.hline(mid.min(mid + len), mid.max(mid + len), yy, RED);
            px.hline(mid.min(mid + len), mid.max(mid + len), yy + 1, RED);
            let tip = mid + len;
            let dir = len.signum();
            for q in 0..3 {
                px.vline(tip - dir * q, yy - 2 + q, yy + 3 - q, RED);
            }
        }
    }) {
        let v = if (v - 0.5).abs() < 0.03 { 0.5 } else { v };
        setd(s, &|d| d.feel = v);
    }
    // L/R: four ways, click through them
    let lh = [
        "L/R SAME: left and right read the same (click: next)",
        "L/R PING: the echo jumps between left and right every turn (click: next)",
        "L/R OFFSET: the right side reads a 1/16 later (click: next)",
        "L/R 3/4: the right side turns at 3/4 of the speed, the two sides drift through each other (click: next)",
    ];
    let lr = (dk.lr as usize).min(3);
    let r = hit(ui, "t_lr", tcell(2), y, tw3, th);
    let (lx, ly) = (tcell(2), y);
    px.fill(lx, ly, tw3, th, WHITE);
    px.rect(lx, ly, tw3, th, if r.hovered() { RED } else { INK });
    tm(px, (lx + 3) as f32, (ly + 5) as f32, "L/R", F::Tiny, INK, Al::L);
    tm(px, (lx + tw3 - 3) as f32, (ly + 5) as f32, LRS[lr], F::Small, INK, Al::R);
    {
        // left and right as two lanes of echoes
        let (ax, aw) = (lx + 4, tw3 - 8);
        for ch in 0..2 {
            let yy = ly + 16 + ch * 12;
            tm(px, ax as f32, (yy + 2) as f32, if ch == 0 { "L" } else { "R" }, F::Micro, TXT2, Al::L);
            px.hline(ax + 6, ax + aw - 1, yy + 2, LGREY);
            for n in 0..6 {
                let mut tt = n as f32 * 0.2 + 0.1;
                if ch == 1 {
                    tt = match lr {
                        2 => tt + 0.05,
                        3 => tt * 0.75,
                        _ => tt,
                    };
                }
                let on = lr != 1 || (n + ch as i32) % 2 == 0;
                if on && tt < 1.0 {
                    px.fill(ax + 6 + (tt * (aw - 8) as f32) as i32, yy, 2, 5, if ch == 1 && lr > 0 { RED } else { INK });
                }
            }
        }
    }
    if r.hovered() {
        st.help = lh[lr].into();
    }
    if r.clicked() {
        setd(s, &|d| d.lr = ((lr + 1) % 4) as u8);
    }
    y += th + gap;

    // ---- the three lasers
    let lh_ = wy + wh - 4 - y;
    px.fill(px0, y, pw, lh_, PANEL);
    px.rect(px0, y, pw, lh_, INK);
    let rowh = (lh_ - 4) / 3;
    for k in 0..3 {
        let la = dk.las[k];
        let ry = y + 3 + k as i32 * rowh;
        if k > 0 {
            px.hline(px0 + 3, px0 + pw - 4, ry - 2, LGREY);
        }
        let lit = st.dpeek_last == PK_LASER + k as u8;
        px.fill(px0 + 3, ry, 11, 12, if lit { INK } else { RED });
        tm(px, (px0 + 8) as f32, (ry + 6) as f32, format!("{}", k + 1), F::Small, WHITE, Al::C);
        // the seven ways to read, as pictures
        let cw = 26;
        for i in 0..7 {
            let xx = px0 + 17 + i * (cw + 2);
            let on = la.kind as i32 == i;
            let r = hit(ui, ("lk", k, i), xx, ry, cw, 12);
            px.fill(xx, ry, cw, 12, if on { INK } else if r.hovered() { WHITE } else { CHIP });
            px.rect(xx, ry, cw, 12, if r.hovered() { RED } else { INK });
            let c = if on { WHITE } else { INK };
            let (ix, iy) = (xx + 3, ry + 3);
            match i {
                0 => px.hline(ix, ix + 8, iy + 3, c),
                1 => {
                    for q in 0..9 {
                        if bay(ix + q, iy + 3) < 0.6 {
                            px.set(ix + q, iy + 3, c);
                        }
                        if q % 3 == 0 {
                            px.set(ix + q, iy + 4, c);
                        }
                    }
                }
                2 => {
                    px.line(ix as f32, iy as f32, (ix + 6) as f32, (iy + 6) as f32, c);
                    px.line(ix as f32, (iy + 6) as f32, (ix + 6) as f32, iy as f32, c);
                }
                3 => {
                    for q in 0..3 {
                        px.hline(ix + q * 3, ix + q * 3 + 2, iy + 6 - q * 3, c);
                    }
                }
                4 => {
                    px.hline(ix + 1, ix + 8, iy + 3, c);
                    px.line((ix + 3) as f32, iy as f32, ix as f32, (iy + 3) as f32, c);
                    px.line((ix + 3) as f32, (iy + 6) as f32, ix as f32, (iy + 3) as f32, c);
                }
                5 => {
                    px.tone(ix, iy + 1, 9, 5, 0.4, c);
                }
                _ => {
                    // a filter curve with a resonant bump
                    px.hline(ix, ix + 3, iy + 3, c);
                    px.set(ix + 4, iy + 1, c);
                    px.set(ix + 5, iy + 2, c);
                    px.line((ix + 5) as f32, (iy + 3) as f32, (ix + 8) as f32, (iy + 6) as f32, c);
                }
            }
            tm(px, (xx + cw - 2) as f32, (ry + 6) as f32, LK_SHORT[i as usize], F::Micro, c, Al::R);
            if r.hovered() {
                st.help = LK_HELP[i as usize].into();
                st.dpeek = PK_LASER + k as u8;
            }
            if r.clicked() {
                setd(s, &|d| d.las[k].kind = i as u8);
            }
        }
        // where it sits: a little clock of 16
        let (ox, oy) = (px0 + 17 + 7 * (cw + 2) + 2, ry);
        let r = hit(ui, ("lpos", k), ox, oy, pw - (ox - px0) - 3, 12);
        px.fill(ox, oy, pw - (ox - px0) - 3, 12, WHITE);
        px.rect(ox, oy, pw - (ox - px0) - 3, 12, if r.hovered() { RED } else { INK });
        let (ccx, ccy) = ((ox + 7) as f32, (oy + 6) as f32);
        ring(px, ccx, ccy, 4.0, LGREY);
        let a = -FRAC_PI_2 + TAU * la.pos as f32 / 16.0;
        px.line(ccx, ccy, ccx + 4.5 * a.cos(), ccy + 4.5 * a.sin(), RED);
        tm(px, (ox + 15) as f32, (oy + 6) as f32, format!("{}/16", la.pos), F::Small, INK, Al::L);
        if r.hovered() {
            st.help = "AT: where the laser sits in the turn (drag left/right, or drag its head on the disc)".into();
            st.dpeek = PK_LASER + k as u8;
        }
        if r.dragged() {
            let d = r.drag_delta();
            let acc = st.drag_acc + d.x - d.y;
            let steps = (acc / 8.0).trunc();
            st.drag_acc = acc - steps * 8.0;
            if steps != 0.0 {
                let np = ((la.pos as i32 - 1 + steps as i32).rem_euclid(16) + 1) as u8;
                setd(s, &|d| d.las[k].pos = np);
            }
        }
        // CHANGE and LEVEL as pictures
        let tw2 = (pw - 17 - 3 - gap) / 2;
        let ty = ry + 15;
        let th2 = rowh - 18;
        let kind_l = la.kind;
        let amt_txt = laser_amt_txt(&la);
        if let Some(v) = tile(px, ui, st, &format!("lc{k}"), px0 + 17, ty, tw2, th2, "CHANGE", &amt_txt, la.amt, PK_LASER + k as u8, "CHANGE: how much this laser changes the echo every pass (PITCH: the interval, REVERSE: the length, SCRATCH: repeats)", &mut |px, x, y, w, h| {
            let a = la.amt;
            match kind_l {
                // CLEAN: a line that dims a little
                0 => {
                    for i in 0..5 {
                        let xx = x + i * w / 5 + 2;
                        let hh = ((h - 2) as f32 * (1.0 - a * 0.15 * i as f32)) as i32;
                        px.fill(xx, y + h - 1 - hh, w / 5 - 4, hh, if i == 0 { INK } else { GREY });
                    }
                }
                // WORN: a line that frays
                1 => {
                    for xx in 0..w {
                        let q = xx as f32 / w as f32;
                        let jit = (hash(xx as i64, 3, 1) - 0.5) * a * q * (h as f32 - 2.0);
                        px.set(x + xx, y + h / 2 + jit as i32, if q * a > 0.5 { RED } else { INK });
                    }
                }
                // SCRATCH: the same block again and again
                2 => {
                    let reps = 1 + (a * 3.0).round() as i32;
                    let bw_ = (w - 4) / 5;
                    px.fill(x + 1, y + 2, bw_ - 2, h - 4, INK);
                    for q in 0..reps {
                        px.fill(x + 1 + (q + 1) * bw_, y + 2, bw_ - 2, h - 4, RED);
                    }
                }
                // PITCH: stairs up or down
                3 => {
                    let semi = PITCH_SEMIS[((a * (PITCH_SEMIS.len() - 1) as f32).round() as usize).min(PITCH_SEMIS.len() - 1)];
                    let st_h = (semi / 12.0 * (h as f32 / 3.0)).clamp(-(h as f32) / 3.0, h as f32 / 3.0);
                    for q in 0..4 {
                        let yy = (y as f32 + h as f32 / 2.0 - st_h * (q as f32 - 1.5)) as i32;
                        px.fill(x + q * w / 4 + 1, yy.clamp(y, y + h - 2), w / 4 - 2, 2, if q == 0 { INK } else { RED });
                    }
                }
                // REVERSE: an arrow back, as long as the piece
                4 => {
                    let len = ((0.33 + a * 0.67) * (w - 4) as f32) as i32;
                    let yy = y + h / 2;
                    px.hline(x + w - 2 - len, x + w - 2, yy, RED);
                    px.hline(x + w - 2 - len, x + w - 2, yy + 1, RED);
                    for q in 0..4 {
                        px.vline(x + w - 2 - len + q, yy - 3 + q, yy + 4 - q, RED);
                    }
                }
                // FILTER: the curve, its peak moves with CHANGE; repeats as fainter copies
                6 => {
                    let fc = 0.08 + a * 0.84;
                    for rep in (0..3).rev() {
                        let col = if rep == 0 { RED } else { GREY };
                        let mut prev: Option<(f32, f32)> = None;
                        for xx in 0..w {
                            let q = xx as f32 / w as f32;
                            let d = (q - fc) * 8.0;
                            let lp = 1.0 / (1.0 + (d.max(0.0)).powi(2));
                            let hp = 1.0 / (1.0 + ((-d).max(0.0)).powi(2));
                            let bump = (-(d * d) * 2.0).exp() * 0.6;
                            let m = a;
                            let g = (lp * (1.0 - m) + hp * m) * 0.7 + bump;
                            let g = g.powi(1 + rep as i32);
                            let yy = (y + h - 1) as f32 - g.min(1.0) * (h - 3) as f32;
                            if let Some((x0, y0)) = prev {
                                px.line(x0, y0, (x + xx) as f32, yy, col);
                            }
                            prev = Some(((x + xx) as f32, yy));
                        }
                    }
                }
                // SMEAR: a dot that spreads
                _ => {
                    for xx in 0..w {
                        let q = (xx as f32 / w as f32 - 0.5).abs() * 2.0;
                        let lv = (1.0 - q / (0.15 + a * 0.85)).max(0.0);
                        for yy in 0..h {
                            px.shade(x + xx, y + yy, lv, if lv > 0.7 { INK } else { GREY });
                        }
                    }
                }
            }
        }) {
            setd(s, &|d| d.las[k].amt = v);
        }
        if let Some(v) = tile(px, ui, st, &format!("ll{k}"), px0 + 17 + tw2 + gap, ty, tw2, th2, "LEVEL", &format!("{}", (la.lvl * 100.0).round()), la.lvl, PK_LASER + k as u8, "LEVEL: how loud you hear what it reads. at 0 it still changes the echo, you just don't hear this pass", &mut |px, x, y, w, h| {
            // the beam: thicker and brighter the louder
            let th_ = ((h - 2) as f32 * la.lvl).round().max(1.0) as i32;
            let yy = y + (h - th_) / 2;
            px.tone(x, yy, w, th_, 0.35 + la.lvl * 0.65, RED);
            let g = (glow[k] * 6.0).min(1.0);
            px.fill(x, y + h / 2, (g * w as f32) as i32, 1, INK);
        }) {
            setd(s, &|d| d.las[k].lvl = v);
        }
    }

    // ---- HOW IT WORKS: four numbered steps, one hit traced through them
    if st.how && st.menu == Menu::None {
        let steps: [(&str, String); 4] = [
            ("BURN", "your sound lands at IN".into()),
            ("TURN", format!("1 turn = {}, it moves out a winding", SPINS[spin_idx(e[0])])),
            ("READ", "every laser it passes = an echo".into()),
            ("AGAIN", format!("FEEDBACK {}%: what is left turns again", (fb * 100.0).round())),
        ];
        // one hit in slow motion, again and again: it sits at IN, rides the
        // spiral outward and stops at every laser it passes (wall clock, not tempo)
        let shown = wind.min(3.0);
        let (t_in, t_turn, t_hold) = (1.0f32, 1.6f32, 0.7f32);
        let mut stops: Vec<(f32, Option<usize>)> = ord.iter().map(|&(_, k)| (lpos(k).min(0.999), Some(k))).collect();
        stops.push((1.0, None));
        let per_turn = t_turn + t_hold * stops.len() as f32;
        let total = t_in + per_turn * shown + 0.8;
        let tt = t.rem_euclid(total) - t_in;
        let mut u = -0.3f32;
        let mut now = 0usize;
        let mut las_now: Option<usize> = None;
        if tt >= 0.0 {
            now = 1;
            let turn = (tt / per_turn).floor();
            let mut r = tt - turn * per_turn;
            u = turn + 1.0;
            let mut prev = 0.0f32;
            for &(sp, k) in &stops {
                let mv = (sp - prev) * t_turn;
                if r < mv {
                    u = turn + prev + r / t_turn;
                    break;
                }
                r -= mv;
                if r < t_hold {
                    u = turn + sp;
                    if k.is_some() {
                        now = 2;
                        las_now = k;
                    } else {
                        now = 3;
                    }
                    break;
                }
                r -= t_hold;
                prev = sp;
            }
            if turn >= shown {
                u = shown;
                now = 3;
            }
        }
        // the trail it has ridden so far, and the hit itself
        if u > 0.0 {
            let mut q = 0.0f32;
            let mut n = 0;
            while q < u.min(shown) {
                let (x0, y0) = spiral_pt(cx, cy, r0, pitch, q, wind, wow, fe, t);
                if n % 2 == 0 {
                    px.fill(x0.round() as i32, y0.round() as i32, 2, 2, RED);
                }
                n += 1;
                q += 1.6 / (TAU * (r0 + pitch * q));
            }
        }
        let uh = u.clamp(0.0, shown);
        let (hx, hy) = spiral_pt(cx, cy, r0, pitch, uh, wind, wow, fe, t);
        let (hx, hy) = (hx.round() as i32, hy.round() as i32);
        let lvh = fb.powf(uh.floor()).clamp(0.15, 1.0);
        let sz = (5.0 + 5.0 * lvh).round() as i32;
        px.fill(hx - sz / 2 - 1, hy - sz / 2 - 1, sz + 2, sz + 2, WHITE);
        px.fill(hx - sz / 2, hy - sz / 2, sz, sz, RED);
        if let Some(k) = las_now {
            let a = -FRAC_PI_2 + TAU * lpos(k);
            px.ln([cx + 24.0 * a.cos(), cy + 24.0 * a.sin()], [cx + (rr + 8.0) * a.cos(), cy + (rr + 8.0) * a.sin()], RED, 3.0);
        }
        // what happens right now, next to the hit
        let echo_n = if u < 0.0 { 0 } else { ord.iter().filter(|&&(_, k)| lpos(k) <= u.fract() + 1e-4).count() + 3 * u.floor() as usize };
        let say = match now {
            0 => "① YOUR HIT IS BURNED IN".to_string(),
            1 => format!("② TURNING · TURN {}", u.floor() as i32 + 1),
            2 => {
                let k = las_now.unwrap_or(0);
                format!("③ LASER {} READS: ECHO {} · {}", k + 1, echo_n, LASER_KINDS[(dk.las[k].kind as usize).min(6)])
            }
            _ => format!("④ ROUND AGAIN · {}% LEFT", (fb.powf(u.round()) * 100.0).round()),
        };
        let sw_ = tw(&say, F::Tiny) + 8;
        let (sx, sy) = ((hx + 8).min(bx + bwd - sw_ - 2), (hy - 16).max(by + 2));
        px.fill(sx + 1, sy + 1, sw_, 11, INK);
        px.fill(sx, sy, sw_, 11, RED);
        tm(px, (sx + 4) as f32, (sy + 6) as f32, &say, F::Tiny, WHITE, Al::L);
        // the story card (top left of the disc)
        let (cx0, cy0, cw0) = (bx + 4, by + 4, 150);
        px.fill(cx0, cy0, cw0, 4 * 12 + 6, WHITE);
        px.rect(cx0, cy0, cw0, 4 * 12 + 6, INK);
        for (i, (nm, txt)) in steps.iter().enumerate() {
            let yy = cy0 + 4 + i as i32 * 12;
            let on = i == now;
            if on {
                px.fill(cx0 + 2, yy - 1, cw0 - 4, 11, RED);
            }
            how_badge(px, cx0 + 8, yy + 4, i + 1, !on);
            tm(px, (cx0 + 15) as f32, (yy + 5) as f32, *nm, F::Tiny, if on { WHITE } else { INK }, Al::L);
            tm(px, (cx0 + 44) as f32, (yy + 5) as f32, txt, F::Micro, if on { WHITE } else { TXT2 }, Al::L);
        }
        // the numbers where they happen
        how_badge(px, cx as i32 - 10, (cy - r0) as i32, 1, now != 0);
        {
            // the spin: an arrow along the rim, clockwise
            let (a0, a1) = (-0.95f32, -0.35f32);
            let mut a = a0;
            while a < a1 {
                px.set((cx + (rr + 22.0) * a.cos()).round() as i32, (cy + (rr + 22.0) * a.sin()).round() as i32, RED);
                a += 0.01;
            }
            let (ex, ey) = (cx + (rr + 22.0) * a1.cos(), cy + (rr + 22.0) * a1.sin());
            px.line(ex, ey, ex - 5.0, ey - 2.0, RED);
            px.line(ex, ey, ex - 1.0, ey - 5.0, RED);
            how_badge(px, (cx + (rr + 22.0) * (-0.65f32).cos()) as i32 + 6, (cy + (rr + 22.0) * (-0.65f32).sin()) as i32 - 6, 2, now != 1);
        }
        for k in 0..3 {
            let a = -FRAC_PI_2 + TAU * lpos(k);
            let (lx, ly) = (cx + (rr + 15.0) * a.cos(), cy + (rr + 15.0) * a.sin());
            how_badge(px, lx as i32 + 14, ly as i32 - 6, 3, !(now == 2 && las_now == Some(k)));
        }
        // ECHOES: the hit's own echoes run by, a playhead in time with it
        how_badge(px, gx + 2, gy - 5, 4, now != 3);
        if u >= 0.0 {
            let tau = u * tbf;
            if tau < 8.0 {
                let x = gx + (tau / 8.0 * gw as f32) as i32;
                px.fill(x, gy + 1, 1, gh - 2, RED);
                px.fill(x - 2, gy - 2, 5, 3, RED);
            }
        }
        // which controls belong to which step
        let tcell = |i: i32| px0 + i * (tw3 + gap);
        let r0y = wy + 14 + 40;
        let marks: [(i32, i32, usize); 9] = [(0, 0, 2), (1, 0, 4), (2, 0, 3), (0, 1, 4), (1, 1, 2), (2, 1, 4), (0, 2, 3), (1, 2, 2), (2, 2, 3)];
        for (cxi, ry, n) in marks {
            how_badge(px, tcell(cxi) + tw3 - 40, r0y + ry * (46 + gap) + 5, n, n - 1 != now);
        }
        let ly0 = wy + 14 + 40 + 3 * (46 + gap);
        let rowh = (wy + wh - 4 - ly0 - 4) / 3;
        for k in 0..3 {
            let ry = ly0 + 3 + k as i32 * rowh;
            if now == 2 && las_now == Some(k) {
                px.rect(px0 + 1, ry - 2, pw - 2, rowh, RED);
                px.rect(px0 + 2, ry - 1, pw - 4, rowh - 2, RED);
            }
        }
        if st.help.starts_with("THE DISC") {
            st.help = match now {
                0 => "① BURN: your sound is burned onto the disc at IN (the centre)".into(),
                1 => format!("② TURN: the disc spins, one turn takes {}. with every turn the sound wanders one winding outward", SPINS[spin_idx(e[0])]),
                2 => "③ READ: a laser reads the sound as it passes: you hear an echo, changed by what the laser does (CLEAN, WORN, SCRATCH, PITCH, REVERSE, SMEAR, FILTER)".into(),
                _ => "④ AGAIN: FEEDBACK decides how much of it is burned again and goes round once more. ECHOES below shows all of them".into(),
            };
        }
    }
}

/// a numbered step of HOW IT WORKS (red, or white when it is not the step now)
fn how_badge(px: &mut Px, x: i32, y: i32, n: usize, dim: bool) {
    disk(px, x as f32, y as f32, 4.5, INK);
    disk(px, x as f32, y as f32, 3.6, if dim { WHITE } else { RED });
    tm(px, x as f32 + 0.5, y as f32 + 0.5, format!("{n}"), F::Micro, if dim { INK } else { WHITE }, Al::C);
}

/// the HOW IT WORKS switch in the title band of an ADVANCED page
/// LAYER MIX (0.5.1): a small slider on a layer's title band, right edge at `right`.
/// returns its left edge
fn layer_mix(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, id: u32, right: i32, y: i32) -> i32 {
    let Some(m) = s.find(id).map(|l| l.mix) else { return right };
    let sw = 44;
    let lw = tw("MIX", F::Small);
    let x0 = right - (lw + 4 + sw + 4 + 18);
    tm(px, x0 as f32, (y + 4) as f32, "MIX", F::Small, WHITE, Al::L);
    let lx = x0 + lw + 4;
    let r = hit(ui, ("lmix", id), lx - 2, y, sw + 4, 8);
    px.hline(lx, lx + sw - 1, y + 4, SOFT);
    let kx = lx + (m.clamp(0.0, 1.0) * (sw - 4) as f32).round() as i32;
    px.hline(lx, kx, y + 4, WHITE);
    px.hline(lx, kx, y + 3, WHITE);
    px.fill(kx, y + 1, 4, 6, if r.hovered() || r.dragged() { INK } else { WHITE });
    px.rect(kx, y + 1, 4, 6, INK);
    tm(px, (lx + sw + 4) as f32, (y + 4) as f32, format!("{}", (m * 100.0).round()), F::Mono, WHITE, Al::L);
    if r.hovered() {
        st.help = "LAYER MIX: how much of this layer you hear. 100 = all of it (as before), 0 = the layer steps aside and the sound passes clean. a disc keeps the dry sound and only its echoes get quieter (double click: 100)".into();
    }
    let mut nv = None;
    if r.dragged() || r.clicked() {
        if let Some(p) = r.interact_pointer_pos() {
            nv = Some(((p.x / 2.0 - lx as f32) / (sw - 4) as f32).clamp(0.0, 1.0));
        }
    }
    if r.double_clicked() {
        nv = Some(1.0);
    }
    if let Some(v) = nv {
        if let Some(l) = s.find_mut(id) {
            l.mix = v;
        }
        s.touch();
    }
    x0
}

fn how_button(px: &mut Px, ui: &egui::Ui, st: &mut Ui, right: i32, y: i32) {
    let lab = "? HOW IT WORKS";
    let w = bw(lab, F::Small, 3);
    if btn(px, ui, st, "howbtn", right - w, y, w, 8, lab, if st.how { Sty::TOn } else { Sty::T }, "HOW IT WORKS: numbered steps on the page, one hit traced through them. the same numbers sit on the controls that change that step").clicked() {
        st.how = !st.how;
    }
}

fn disc_menu(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State) {
    let (x, y, w) = (72, 37, 190);
    let h = 10 + 4 + DISC_PRESETS.len() as i32 * 11 + 3;
    if menu_frame(px, ui, st, x, y, w, h, "DISC PRESETS") {
        st.menu = Menu::None;
    }
    for (i, (nm, dp)) in DISC_PRESETS.iter().enumerate() {
        let iy = y + 13 + i as i32 * 11;
        let r = hit(ui, ("dm", i), x + 3, iy, w - 6, 10);
        let on = i == s.dpre as usize;
        if on || r.hovered() {
            px.fill(x + 3, iy, w - 6, 10, if on { RED } else { INK });
        }
        let fg = if on || r.hovered() { WHITE } else { INK };
        tm(px, (x + 6) as f32, (iy + 5) as f32, *nm, F::Mono, fg, Al::L);
        tm(px, (x + w - 6) as f32, (iy + 5) as f32, DP_SUB[i], F::Tiny, if on || r.hovered() { WHITE } else { TXT2 }, Al::R);
        let _ = dp;
        if r.clicked() {
            s.dpre = i as u8;
            let sid = s.sel;
            if let Some(l) = s.find_mut(sid) {
                if l.ty == LType::Disc {
                    apply_disc(l, dp);
                }
            }
            s.touch();
            st.menu = Menu::None;
        }
    }
}

// ------------------------------------------------------------------ the filter page (0.3)

#[derive(Clone, Copy, PartialEq)]
enum FTarget {
    Layer(u32),
    Global,
}

const FILT_HELP: [&str; 8] = [
    "LP: lowpass. the top gets cut, RES gives the corner a peak",
    "BP: bandpass. only a band around FREQ stays",
    "COMB: a metallic tone at FREQ (a tiny delay that feeds back)",
    "HOLLOW: phase notches, hollow like a tube",
    "HP: highpass. the bottom gets cut: thin, floating echoes",
    "LADDER: the old synth ladder. fat and resonant, RES past 90 whistles by itself",
    "VOWEL: a mouth. FREQ walks A E I O U, DEPTH opens it with the loudness",
    "MORPH: LP > BP > HP in one. DEPTH (loudness) and DRIFT move the shape instead of the frequency",
];

/// where a FREQ value sits across the 20 Hz .. 20 kHz axis (0..1)
fn f_axis(f: f32) -> f32 {
    (Filt::hz(f) / 20.0).ln() / 1000f32.ln()
}

/// a filter character as a tiny curve
fn filt_icon(px: &mut Px, x: i32, y: i32, w: i32, h: i32, mode: u8, c: u8) {
    let mut prev: Option<(f32, f32)> = None;
    for xx in 0..w {
        let q = xx as f32 / (w - 1) as f32;
        let d = (q - 0.5) * 6.0;
        let g = match mode {
            0 => 1.0 / (1.0 + d.max(0.0).powi(2) * 2.0) + (-(d * d) * 6.0).exp() * 0.3,
            1 => (-(d * d) * 1.2).exp(),
            2 => 0.5 + 0.45 * (q * 30.0).cos(),
            3 => 0.6 + 0.4 * (q * 9.0).cos().abs(),
            4 => 1.0 / (1.0 + (-d).max(0.0).powi(2) * 2.0),
            5 => 0.75 / (1.0 + d.max(0.0).powi(4) * 3.0) + (-(d * d) * 10.0).exp() * 0.5,
            6 => ((-((q - 0.2) * 14.0).powi(2)).exp() + (-((q - 0.5) * 14.0).powi(2)).exp() * 0.7 + (-((q - 0.8) * 14.0).powi(2)).exp() * 0.5).min(1.0),
            _ => {
                let lp = 1.0 / (1.0 + d.max(0.0).powi(2) * 2.0);
                let hp = 1.0 / (1.0 + (-d).max(0.0).powi(2) * 2.0);
                (lp * 0.5 + hp * 0.5).max((-(d * d) * 2.0).exp() * 0.8)
            }
        };
        let yy = (y + h - 1) as f32 - g.clamp(0.0, 1.0) * (h - 1) as f32;
        if let Some((x0, y0)) = prev {
            px.line(x0, y0, (x + xx) as f32, yy, c);
        }
        prev = Some(((x + xx) as f32, yy));
    }
}

#[allow(clippy::too_many_arguments)]
fn filter_page(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, setter: &ParamSetter, params: &LayerParams, t: f32, tgt: FTarget, ab: usize, eps: &HashMap<u32, [f32; 6]>) {
    let (wx, wy, ww, wh) = (8, 26, 624, 368);
    window(px, wx, wy, ww, wh);
    // what it is set to (pv) and what it does right now (e: mods, morph, A/B)
    let (pv, e, mode, title, stack) = match tgt {
        FTarget::Layer(id) => {
            let Some(l) = s.find(id).copied() else { return };
            (l.p[ab], eps.get(&id).copied().unwrap_or(l.p[ab]), l.mode[ab].min(7), format!("{} PIT · ADVANCED", short(id)), Some(l.stack))
        }
        FTarget::Global => {
            let mut p = s.filt.p;
            p[0] = params.ffreq.value();
            (p, p, s.filt.mode.min(7), "FILTER · ADVANCED".to_string(), None)
        }
    };
    let setv = |s: &mut State, j: usize, v: f32| {
        match tgt {
            FTarget::Layer(id) => {
                if let Some(lm) = s.find_mut(id) {
                    lm.p[ab][j] = v;
                }
            }
            FTarget::Global => {
                if j == 0 {
                    set_f(setter, &params.ffreq, v);
                } else {
                    s.filt.p[j] = v;
                }
            }
        }
        s.touch();
    };
    let setmode = |s: &mut State, m: u8| {
        match tgt {
            FTarget::Layer(id) => {
                if let Some(lm) = s.find_mut(id) {
                    lm.mode[ab] = m;
                }
            }
            FTarget::Global => s.filt.mode = m,
        }
        s.touch();
    };
    st.help = "THE FILTER: a cut through the disc. the pits are the landscape, its outline is the filter curve. drag the red peak: left/right FREQ, up/down RES".into();
    px.fill(wx + 4, wy + 3, 5, 5, lcol(LType::Pit));
    px.rect(wx + 4, wy + 3, 5, 5, WHITE);
    tm(px, (wx + 12) as f32, (wy + 6) as f32, &title, F::Label, WHITE, Al::L);
    let mut x = wx + 20 + tw(&title, F::Label);
    if tgt == FTarget::Global {
        let on = s.filt.on;
        let lab = if on { "■ ON" } else { "□ OFF" };
        let w = bw(lab, F::Small, 3);
        if btn(px, ui, st, "fpon", x, wy + 2, w, 8, lab, if on { Sty::TOn } else { Sty::T }, "the FILTER on or off").clicked() {
            s.filt.on = !on;
            s.touch();
        }
        x += w + 2;
    }
    let _ = x;
    let cw = bw("× CLOSE", F::Small, 3);
    if btn(px, ui, st, "fclose", wx + ww - 3 - cw, wy + 2, cw, 8, "× CLOSE", Sty::TOn, "back to the layers").clicked() {
        st.adv = false;
        st.fadv = false;
    }
    if let FTarget::Layer(lid) = tgt {
        tm(px, (wx + ww - 8 - cw) as f32, (wy + 6) as f32, if ab == 0 { "EDITING CALL A" } else { "EDITING RESPONSE B" }, F::Small, WHITE, Al::R);
        layer_mix(px, ui, st, s, lid, wx + ww - 8 - cw - tw("EDITING RESPONSE B", F::Small) - 8, wy + 2);
    }

    // ---- the artwork: a cut through the disc, the pits' outline is the curve
    let (ax, ay, aw, ah) = (wx + 4, wy + 14, ww - 8, 196);
    {
        let mut b = Sub::new(px, ax, ay, aw, ah);
        grid_bg(&mut b);
    }
    px.rect(ax, ay, aw, ah, INK);
    let n = (aw - 2) as usize;
    let mut key: Vec<f32> = pv.to_vec();
    key.push(mode as f32);
    key[2] = 0.0;
    key[4] = 0.0;
    key[5] = 0.0;
    if mode != 7 {
        key[3] = 0.0;
    }
    if key != st.fcurve_key || st.fcurve.len() != n {
        st.fcurve = Filt::curve(&pv, mode, 48000.0, n);
        st.fcurve_key = key;
    }
    let (top, bot) = (ay + 24, ay + ah - 16);
    let ydb = |db: f32| bot as f32 - ((db + 36.0) / 54.0).clamp(0.0, 1.0) * (bot - top) as f32;
    // frequency grid
    for (hz, lab) in [(50.0f32, "50"), (100.0, "100"), (200.0, "200"), (500.0, "500"), (1000.0, "1k"), (2000.0, "2k"), (5000.0, "5k"), (10000.0, "10k")] {
        let gx = ax + 1 + ((hz / 20.0).ln() / 1000f32.ln() * n as f32) as i32;
        for yy in (top..bot).step_by(3) {
            px.set(gx, yy, LGREY);
        }
        tm(px, gx as f32, (ay + ah - 7) as f32, lab, F::Micro, TXT2, Al::C);
    }
    // 0 dB: the surface of the disc
    let y0 = ydb(0.0) as i32;
    for xx in (ax + 1..ax + aw - 1).step_by(2) {
        px.set(xx, y0, GREY);
    }
    tm(px, (ax + aw - 4) as f32, (y0 - 4) as f32, "0 dB", F::Micro, TXT2, Al::R);
    // the land under the curve: dithered, with pits cut into it
    let drive = e[4];
    for (i, db) in st.fcurve.iter().enumerate() {
        let xx = ax + 1 + i as i32;
        let yy = ydb(*db).round() as i32;
        for y2 in yy..bot {
            let depth = (y2 - yy) as f32 / (bot - top) as f32;
            let lv = 0.75 - depth * 0.45;
            px.shade(xx, y2, lv, INK);
        }
        // pits: little notches in the surface, every few pixels
        if (i / 3) % 3 == 0 && yy + 4 < bot {
            px.vline(xx, yy + 1, yy + 3, WHITE);
        }
    }
    let mut prev: Option<(f32, f32)> = None;
    for (i, db) in st.fcurve.iter().enumerate() {
        let p = ((ax + 1 + i as i32) as f32, ydb(*db));
        if let Some(a) = prev {
            px.ln([a.0, a.1], [p.0, p.1], INK, 1.6);
        }
        prev = Some(p);
    }
    // the laser: where the filter is right now (mods, loudness and DRIFT move it)
    let wob = e[3] * 0.12 * ((t * 1.3).sin() * 0.6 + (t * 0.47 + 1.0).sin() * 0.4);
    let live = if mode == 7 { e[0] } else { (e[0] + wob).clamp(0.0, 1.0) };
    let lx = ax + 1 + (f_axis(live) * n as f32) as i32;
    let li = ((lx - ax - 1).max(0) as usize).min(n - 1);
    let ly = st.fcurve.get(li).map(|d| ydb(*d)).unwrap_or(bot as f32) as i32;
    st.ftrail.push(live);
    if st.ftrail.len() > 120 {
        st.ftrail.remove(0);
    }
    // DRIFT: the trail of where it was, along the top
    for (k, v) in st.ftrail.iter().enumerate() {
        let tx = ax + 1 + (f_axis(*v) * n as f32) as i32;
        let lv = k as f32 / st.ftrail.len() as f32;
        px.shade(tx, ay + 8 + ((st.ftrail.len() - k) / 12) as i32, lv, if lv > 0.85 { RED } else { INK });
    }
    tm(px, (ax + 4) as f32, (ay + 6) as f32, "DRIFT", F::Micro, TXT2, Al::L);
    // the beam, and DRIVE as heat where it hits
    px.fill(lx - 3, ay + 13, 7, 4, RED);
    px.ln([lx as f32 + 0.5, (ay + 17) as f32], [lx as f32 + 0.5, ly as f32], RED, 1.2);
    let heat = 3.0 + drive * 16.0;
    let hr = heat as i32;
    for yy in -hr..=hr {
        for xx in -hr..=hr {
            let d = ((xx * xx + yy * yy) as f32).sqrt() / heat;
            if d < 1.0 {
                px.shade(lx + xx, ly + yy, (1.0 - d) * (0.35 + drive * 0.65), RED);
            }
        }
    }
    // the peak you drag: FREQ across, RES up
    let hx = ax + 1 + (f_axis(pv[0]) * n as f32) as i32;
    let hy = top + 6 + ((1.0 - pv[1]) * (bot - top - 30) as f32) as i32;
    let r = hit(ui, "fpeak", ax, ay + 18, aw, ah - 30);
    let hot = r.hovered() || r.dragged();
    for yy in (hy + 4..bot).step_by(2) {
        px.set(hx, yy, if hot { RED } else { GREY });
    }
    px.fill(hx - 3, hy - 3, 7, 7, if hot { INK } else { RED });
    px.rect(hx - 4, hy - 4, 9, 9, WHITE);
    let hz = Filt::hz(pv[0]);
    let hz_t = if hz >= 1000.0 { format!("{:.1} kHz", hz / 1000.0) } else { format!("{:.0} Hz", hz) };
    let lab = if mode == 6 {
        format!("{} · RES {}", ["A", "E", "I", "O", "U"][((pv[0] * 4.0).round() as usize).min(4)], (pv[1] * 100.0).round())
    } else {
        format!("{hz_t} · RES {}", (pv[1] * 100.0).round())
    };
    let right = hx > ax + aw - 100;
    let lw = tw(&lab, F::Small) + 6;
    let lx0 = if right { hx - 8 - lw } else { hx + 8 };
    px.fill(lx0, hy - 5, lw, 10, WHITE);
    px.rect(lx0, hy - 5, lw, 10, INK);
    tm(px, (lx0 + 3) as f32, hy as f32, &lab, F::Small, if pv[1] > 0.75 { RED } else { INK }, Al::L);
    if hot {
        st.help = format!("FREQ {hz_t}, RES {}: drag left/right for the frequency, up/down for the resonance. double click: middle", (pv[1] * 100.0).round());
    }
    if r.dragged() {
        let d = r.drag_delta();
        let df = d.x / n as f32 * 1000f32.ln() / 500f32.ln();
        let dr = -d.y / (bot - top - 30) as f32;
        if df != 0.0 {
            setv(s, 0, (pv[0] + df).clamp(0.0, 1.0));
        }
        if dr != 0.0 {
            setv(s, 1, (pv[1] + dr).clamp(0.0, 1.0));
        }
    }
    if r.double_clicked() {
        setv(s, 0, 0.5);
        setv(s, 1, 0.5);
    }
    // what the character adds to the picture
    match mode {
        6 => {
            let pos = (e[0] * 4.0).clamp(0.0, 4.0);
            for (i, v) in ["A", "E", "I", "O", "U"].iter().enumerate() {
                let vx = ax + aw / 2 - 80 + i as i32 * 40;
                let near = (pos - i as f32).abs() < 0.5;
                tm(px, vx as f32, (ay + 30) as f32, *v, F::Label, if near { RED } else { GREY }, Al::C);
            }
        }
        7 => {
            let (mx0, mw) = (ax + aw - 130, 110);
            let shp = (e[3] * 0.5 + e[2] * 0.4 * ((t * 2.0).sin() * 0.5 + 0.5)).clamp(0.0, 1.0);
            tm(px, mx0 as f32, (ay + 30) as f32, "LP", F::Tiny, INK, Al::L);
            tm(px, (mx0 + mw / 2) as f32, (ay + 30) as f32, "BP", F::Tiny, INK, Al::C);
            tm(px, (mx0 + mw) as f32, (ay + 30) as f32, "HP", F::Tiny, INK, Al::R);
            px.hline(mx0, mx0 + mw, ay + 37, INK);
            px.fill(mx0 + (shp * mw as f32) as i32 - 2, ay + 35, 5, 5, RED);
        }
        _ => {}
    }

    // ---- the characters
    let my = ay + ah + 4;
    let mcw = (aw - 7 * 3) / 8;
    for i in 0..8u8 {
        let mx = ax + i as i32 * (mcw + 3);
        let on = mode == i;
        let r = hit(ui, ("fmc", i), mx, my, mcw, 20);
        px.fill(mx, my, mcw, 20, if on { INK } else if r.hovered() { WHITE } else { CHIP });
        px.rect(mx, my, mcw, 20, if r.hovered() { RED } else { INK });
        let c = if on { WHITE } else { INK };
        filt_icon(px, mx + 4, my + 4, 22, 12, i, if on { RED } else { INK });
        tm(px, (mx + mcw - 4) as f32, (my + 10) as f32, FILT_MODES[i as usize], F::Small, c, Al::R);
        if r.hovered() {
            st.help = FILT_HELP[i as usize].into();
        }
        if r.clicked() {
            setmode(s, i);
        }
    }

    // ---- the six values as pictures
    let ty = my + 26;
    let gap = 4;
    let tw6 = (aw - 5 * gap) / 6;
    let th = 58;
    let names = ["FREQ", "RES", "DEPTH", "DRIFT", "DRIVE", "MIX"];
    let helps = [
        "FREQ: where the filter sits",
        "RES: the peak at FREQ. LADDER whistles past 90",
        if mode == 7 { "DEPTH: how far the loudness pushes the shape from LP towards HP" } else if mode == 6 { "DEPTH: the loudness opens the mouth (moves the vowel)" } else { "DEPTH: how far the loudness pushes the filter up (an envelope filter)" },
        if mode == 7 { "DRIFT: the shape wanders by itself" } else { "DRIFT: the filter wanders by itself" },
        "DRIVE: the input is pushed into the filter. warm, then dirty",
        "MIX: dry against filtered",
    ];
    for j in 0..6 {
        let tx = ax + j as i32 * (tw6 + gap);
        let v = pv[j];
        let num = if j == 0 { hz_t.clone() } else { format!("{}", (v * 100.0).round()) };
        let art_v = e[j];
        if let Some(nv) = tile(px, ui, st, &format!("ft{j}"), tx, ty, tw6, th, names[j], &num, v, 0, helps[j], &mut |px, x, y, w, h| match j {
            0 => {
                // a bar along the axis with the spot
                px.hline(x, x + w - 1, y + h / 2, LGREY);
                let fx = x + (f_axis(art_v) * (w - 1) as f32) as i32;
                px.fill(x, y + h / 2 - 1, fx - x, 3, INK);
                px.fill(fx - 1, y + 2, 3, h - 4, RED);
            }
            1 => {
                // a bump that gets sharper and taller
                let mut prev: Option<(f32, f32)> = None;
                for xx in 0..w {
                    let d = (xx as f32 / w as f32 - 0.5) * (4.0 + art_v * 30.0);
                    let g = 0.25 + (-(d * d)).exp() * art_v * 0.75;
                    let yy = (y + h - 1) as f32 - g * (h - 1) as f32;
                    if let Some((x0, y0)) = prev {
                        px.line(x0, y0, (x + xx) as f32, yy, if art_v > 0.75 { RED } else { INK });
                    }
                    prev = Some(((x + xx) as f32, yy));
                }
            }
            2 => {
                // a hit and how far it lifts the filter
                for xx in 0..w {
                    let q = xx as f32 / w as f32;
                    let env = (-q * 5.0).exp();
                    let hh = (env * art_v * (h - 2) as f32) as i32;
                    px.vline(x + xx, y + h - 1 - hh, y + h - 1, if xx % 2 == 0 { INK } else { GREY });
                }
            }
            3 => {
                // a random walk, as wide as DRIFT
                let mut prev = (x as f32, (y + h / 2) as f32);
                for xx in 1..w {
                    let q = xx as f32 * 0.15 + t * 0.4;
                    let yy = (y + h / 2) as f32 + ((q).sin() * 0.6 + (q * 2.3 + 1.0).sin() * 0.4) * art_v * (h / 2 - 1) as f32;
                    px.line(prev.0, prev.1, (x + xx) as f32, yy, INK);
                    prev = ((x + xx) as f32, yy);
                }
            }
            4 => {
                // a sine that turns square
                let k = 1.0 + art_v * 9.0;
                let mut prev: Option<(f32, f32)> = None;
                for xx in 0..w {
                    let s0 = (xx as f32 / w as f32 * std::f32::consts::TAU).sin();
                    let v = (s0 * k).tanh() / k.tanh();
                    let yy = (y + h / 2) as f32 - v * (h / 2 - 1) as f32;
                    if let Some((x0, y0)) = prev {
                        px.line(x0, y0, (x + xx) as f32, yy, if art_v > 0.75 { RED } else { INK });
                    }
                    prev = Some(((x + xx) as f32, yy));
                }
            }
            _ => {
                let bw_ = w / 2 - 3;
                let hd = ((1.0 - art_v) * (h - 2) as f32) as i32;
                let hw = (art_v * (h - 2) as f32) as i32;
                px.tone(x + 1, y + h - 1 - hd, bw_, hd, 0.35, INK);
                px.fill(x + w / 2 + 2, y + h - 1 - hw, bw_, hw, RED);
                tm(px, (x + 1 + bw_ / 2) as f32, (y + 3) as f32, "DRY", F::Micro, TXT2, Al::C);
                tm(px, (x + w / 2 + 2 + bw_ / 2) as f32, (y + 3) as f32, "WET", F::Micro, TXT2, Al::C);
            }
        }) {
            setv(s, j, nv);
        }
    }

    // ---- where it sits
    let (cy, ch) = (ty + th + 6, wy + wh - 4 - (ty + th + 6));
    px.fill(ax, cy, aw, ch, PANEL);
    px.rect(ax, cy, aw, ch, INK);
    let mid = cy + ch / 2;
    match stack {
        None => {
            // IN > PRE > layers > disc (LOOP) > POST > OUT, the chosen place red
            let on = s.filt.on;
            let pos = s.filt.pos as usize;
            let xs = [ax + 30, ax + 120, ax + 230, ax + 340, ax + 470, ax + aw - 40];
            tm(px, xs[0] as f32, mid as f32, "IN", F::Small, INK, Al::C);
            tm(px, xs[5] as f32, mid as f32, "OUT", F::Small, INK, Al::C);
            px.hline(xs[0] + 10, xs[5] - 14, mid, INK);
            // layers block
            px.fill(xs[2] - 30, mid - 9, 60, 18, WHITE);
            px.rect(xs[2] - 30, mid - 9, 60, 18, INK);
            tm(px, xs[2] as f32, mid as f32, "LAYERS", F::Small, INK, Al::C);
            // the disc with its loop
            let (dx, dy) = (xs[3] as f32, mid as f32);
            for q in 0..3 {
                ring(px, dx, dy, 6.0 + q as f32 * 3.0, INK);
            }
            px.line(dx + 14.0, dy - 6.0, dx + 14.0, dy - 12.0, INK);
            px.hline(xs[3] - 14, xs[3] + 14, mid - 12, INK);
            px.line(dx - 14.0, dy - 12.0, dx - 14.0, dy - 6.0, INK);
            for (i, (bx, lab)) in [(xs[1], "PRE"), (xs[3], "LOOP"), (xs[4], "POST")].iter().enumerate() {
                let (bx_, by_) = if i == 1 { (*bx - 16, mid - 20) } else { (*bx - 16, mid - 6) };
                let sel = on && pos == i;
                let r = hit(ui, ("fwh", i), bx_, by_, 32, 12);
                px.fill(bx_, by_, 32, 12, if sel { RED } else if r.hovered() { WHITE } else { CHIP });
                px.rect(bx_, by_, 32, 12, INK);
                tm(px, (bx_ + 16) as f32, (by_ + 6) as f32, *lab, F::Small, if sel { WHITE } else { INK }, Al::C);
                if r.hovered() {
                    st.help = ["PRE: before everything. it shapes what gets onto the discs", "LOOP: inside every disc's echo loop. every repeat goes through it again", "POST: after everything. the classic sweep over all of it"][i].into();
                }
                if r.clicked() {
                    s.filt.pos = i as u8;
                    s.filt.on = true;
                    s.touch();
                }
            }
            tm(px, (ax + aw - 6) as f32, (cy + 6) as f32, "FREQ is automatable: \"Filter Freq\"", F::Micro, TXT2, Al::R);
        }
        Some(stk) => {
            let below_disc = s.stacks()[stk as usize % 3].iter().take_while(|&&lid| Some(lid) != match tgt { FTarget::Layer(id) => Some(id), _ => None }).any(|&lid| s.find(lid).map(|l| l.ty == LType::Disc).unwrap_or(false));
            let txt = if below_disc {
                format!("this PIT sits above a DISC in stack {}: it is inside the disc's echo loop, every repeat passes it again (like the FILTER on LOOP)", stk + 1)
            } else {
                format!("this PIT sits in stack {} with no disc below it: it filters what goes on (like the FILTER on PRE or POST)", stk + 1)
            };
            tm(px, (ax + 8) as f32, mid as f32, &txt, F::Small, INK, Al::L);
        }
    }
}

// ------------------------------------------------------------------ GRAB: the 16 steps big

const GRAB_HELP: [&str; 6] = [
    "SIZE: how much of each repeat sounds. left = clicks, right = gapless (drag)",
    "RATE: the step grid",
    "RANDOM: left = your pattern, right = the dice decide every step",
    "PITCH: every ratchet repeat climbs (right) or falls (left). middle = no pitch (drag)",
    "DECAY: every ratchet repeat gets quieter (drag)",
    "MIX: how much the grabbed hits replace the signal (drag)",
];

#[allow(clippy::too_many_arguments)]
fn grab_page(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, beat: f64, t: f32, id: u32, ab: usize, eps: &HashMap<u32, [f32; 6]>) {
    let Some(l) = s.find(id).copied() else { return };
    let (wx, wy, ww, wh) = (8, 26, 624, 368);
    window(px, wx, wy, ww, wh);
    let pv = l.p[ab];
    let e = eps.get(&id).copied().unwrap_or(pv);
    let mode = l.mode[ab].min(2);
    let setv = |s: &mut State, j: usize, v: f32| {
        if let Some(lm) = s.find_mut(id) {
            lm.p[ab][j] = v.clamp(0.0, 1.0);
        }
        s.touch();
    };
    st.help = "GRAB: catches a hit and plays it on 16 steps. each step: rest, one hit, or a ratchet of 2, 3, 4. click a box to set, drag to paint".into();
    px.fill(wx + 4, wy + 3, 5, 5, lcol(LType::Grab));
    px.rect(wx + 4, wy + 3, 5, 5, WHITE);
    let title = format!("{} GRAB · ADVANCED", short(id));
    tm(px, (wx + 12) as f32, (wy + 6) as f32, &title, F::Label, WHITE, Al::L);
    let cw = bw("× CLOSE", F::Small, 3);
    if btn(px, ui, st, "gclose", wx + ww - 3 - cw, wy + 2, cw, 8, "× CLOSE", Sty::TOn, "back to the layers").clicked() {
        st.adv = false;
    }
    tm(px, (wx + ww - 8 - cw) as f32, (wy + 6) as f32, if ab == 0 { "EDITING CALL A" } else { "EDITING RESPONSE B" }, F::Small, WHITE, Al::R);
    layer_mix(px, ui, st, s, id, wx + ww - 8 - cw - tw("EDITING RESPONSE B", F::Small) - 8, wy + 2);

    let div = GRAB_DIVB[grab_idx(e[1])];
    let stp = (beat / div).floor() as i64;
    let cyc = stp.div_euclid(16);
    let cur = stp.rem_euclid(16) as usize;
    let seed = id as i64;

    // ---- the disc: 16 sectors, the laser on the step that plays
    let (bx, by, bwd, bh) = (wx + 4, wy + 14, 200, 200);
    {
        let mut b = Sub::new(px, bx, by, bwd, bh);
        for y in 0..bh {
            for x in 0..bwd {
                b.seti(x, y, if x % 8 == 4 && y % 8 == 4 { DOT } else { WELL });
            }
        }
        // the coating turns so the playing step sits under the laser (top)
        let rot = -((cur as f32 + 0.5) / 16.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let mut ll = l;
        // the disc shows this cycle as it plays (with the dice)
        for i in 0..16 {
            ll.gp[i] = grab_step(&l.gp, cyc * 16 + i as i64, e[2], seed).0;
        }
        let mut ee = e;
        ee[2] = 0.0;
        view::disc(&mut b, bwd / 2, bh / 2, 92, 92, 0, &ll, view::mode_name(&l, ab), rot, &ee, 0.0, INK, false, true);
        let crack = ((st.depth - 0.7) / 0.3).clamp(0.0, 1.0);
        view::cracks(&mut b, bwd / 2, bh / 2, 92, 92, l.seed, crack, st.hurt_sel, rot, t, WELL);
    }
    px.rect(bx, by, bwd, bh, INK);
    // the laser
    let (lcx, lcy) = (bx + bwd / 2, by + bh / 2);
    px.fill(lcx - 1, by + 2, 3, 14, RED);
    px.fill(lcx - 4, by + 2, 9, 3, INK);
    tm(px, (lcx + 8) as f32, (by + 7) as f32, format!("STEP {}", cur + 1), F::Tiny, RED, Al::L);
    tm(px, (bx + 4) as f32, (by + bh - 6) as f32, GRAB_DIVS[grab_idx(e[1])], F::Tiny, INK, Al::L);
    let _ = lcy;

    // ---- the 16 steps
    let (gx, gy) = (wx + 210, wy + 30);
    let (cwid, gap, ch) = (23, 2, 26);
    let gh = ch * 4;
    tm(px, gx as f32, (wy + 20) as f32, "THE 16 STEPS", F::Tiny, INK, Al::L);
    tm(px, (gx + 16 * (cwid + gap) - gap) as f32, (wy + 20) as f32, "1 hit · 2 3 4 ratchet · top box again = rest", F::Micro, TXT2, Al::R);
    let area = hit(ui, "gpat", gx, gy, 16 * (cwid + gap), gh);
    let pick = |p: Option<Pos2>| -> Option<(usize, u8)> {
        let p = p?;
        let (x, y) = (p.x / 2.0 - gx as f32, p.y / 2.0 - gy as f32);
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let i = (x as i32 / (cwid + gap)) as usize;
        let k = 4 - (y as i32 / ch).clamp(0, 3) as u8;
        (i < 16).then_some((i, k))
    };
    if area.drag_started() || area.clicked() {
        if let Some((i, k)) = pick(area.interact_pointer_pos()) {
            let v = if l.gp[i] == k { k - 1 } else { k };
            st.gpaint = v;
            if let Some(lm) = s.find_mut(id) {
                lm.gp[i] = v;
            }
            s.touch();
        }
    } else if area.dragged() {
        if let Some((i, _)) = pick(area.interact_pointer_pos()) {
            if l.gp[i] != st.gpaint {
                if let Some(lm) = s.find_mut(id) {
                    lm.gp[i] = st.gpaint;
                }
                s.touch();
            }
        }
    }
    let hov = pick(ui.ctx().pointer_hover_pos()).filter(|_| area.hovered());
    for i in 0..16 {
        let x = gx + i as i32 * (cwid + gap);
        let v = l.gp[i];
        let (pl, dice) = grab_step(&l.gp, cyc * 16 + i as i64, e[2], seed);
        let now = i == cur;
        // beat shading every 4 steps
        if (i / 4) % 2 == 1 {
            px.tone(x - 1, gy - 1, cwid + 2, gh + 2, 0.15, INK);
        }
        for k in 1..=4u8 {
            let y = gy + (4 - k as i32) * ch;
            let on = v >= k;
            let hv = hov == Some((i, k));
            px.fill(x, y, cwid, ch - 2, WHITE);
            if on {
                // the ratchet: k strikes in the box, quieter with DECAY
                let lv = (1.0 - e[4] * 0.85).powi(k as i32 - 1);
                let n = v as i32;
                let sub = cwid / n.max(1);
                let len = ((sub as f32) * (0.15 + 0.85 * e[0])).round().max(2.0) as i32;
                for r in 0..n {
                    px.tone(x + r * sub + 1, y + 1, len.min(sub - 1).max(1), ch - 4, 0.25 + lv * 0.75, if k == 1 && r == 0 { RED } else { INK });
                }
            }
            px.rect(x, y, cwid, ch - 2, if hv { RED } else if on { INK } else { LGREY });
        }
        // what really plays this cycle (RANDOM replaces steps)
        let ly = gy + gh + 2;
        px.fill(x, ly, cwid, 10, if now { INK } else { WHITE });
        px.rect(x, ly, cwid, 10, INK);
        if pl > 0 {
            for r in 0..pl as i32 {
                let sx = x + 2 + r * (cwid - 4) / pl as i32;
                px.fill(sx, ly + 2, ((cwid - 4) / pl as i32 - 1).max(1), 6, if now { RED } else if dice { GREY } else { INK });
            }
        }
        if dice {
            px.fill(x + cwid - 5, ly - 4, 4, 4, RED);
            px.set(x + cwid - 4, ly - 3, WHITE);
        }
        tm(px, (x + cwid / 2) as f32, (ly + 16) as f32, format!("{}", i + 1), F::Micro, if now { RED } else if i % 4 == 0 { INK } else { TXT2 }, Al::C);
    }
    let ly = gy + gh + 26;

    // ---- the slider between the pattern and the dice
    let sx0 = gx;
    let sw = 16 * (cwid + gap) - gap;
    tm(px, sx0 as f32, (ly + 4) as f32, "PATTERN", F::Label, if e[2] < 0.5 { RED } else { INK }, Al::L);
    tm(px, (sx0 + sw) as f32, (ly + 4) as f32, "DICE", F::Label, if e[2] >= 0.5 { RED } else { INK }, Al::R);
    let (tx0, tw0) = (sx0 + 52, sw - 52 - 34);
    let r = hit(ui, "grand", tx0 - 4, ly - 2, tw0 + 8, 13);
    for xx in 0..tw0 {
        let u = xx as f32 / tw0 as f32;
        // the track turns from solid steps into scattered dice
        let on = if u < 0.5 { (xx / 6) % 2 == 0 } else { hash(xx as i64, 3, 9) > u * 0.8 };
        px.set(tx0 + xx, ly + 4, if on { INK } else { LGREY });
        px.set(tx0 + xx, ly + 5, if on { INK } else { LGREY });
    }
    let kx = tx0 + (pv[2] * tw0 as f32).round() as i32;
    px.fill(kx - 3, ly - 1, 7, 11, RED);
    px.rect(kx - 3, ly - 1, 7, 11, INK);
    tm(px, kx as f32, (ly + 15) as f32, format!("{}%", (pv[2] * 100.0).round()), F::Tiny, RED, Al::C);
    if r.hovered() || r.dragged() {
        st.help = GRAB_HELP[2].into();
    }
    if r.dragged() || r.clicked() {
        if let Some(p) = r.interact_pointer_pos() {
            setv(s, 2, (p.x / 2.0 - tx0 as f32) / tw0 as f32);
        }
    }

    // ---- tools for the pattern
    let ty = ly + 24;
    let mut x = gx;
    let tools: [(&str, &str); 6] = [
        ("CLEAR", "every step to rest"),
        ("FOUR", "a hit on every beat"),
        ("ROLLS", "a trap style pattern with rolls"),
        ("DICE ▸ PATTERN", "roll a new pattern and keep it"),
        ("◂", "the pattern one step earlier"),
        ("▸", "the pattern one step later"),
    ];
    for (k, (lab, help)) in tools.iter().enumerate() {
        let w = bw(lab, F::Small, 4);
        if btn(px, ui, st, &format!("gt{k}"), x, ty, w, 11, lab, Sty::Chip, help).clicked() {
            let mut g = l.gp;
            match k {
                0 => g = [0; 16],
                1 => g = [1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0],
                2 => g = [1, 0, 2, 0, 1, 0, 4, 0, 1, 0, 2, 0, 3, 0, 4, 4],
                3 => {
                    let mut r = s.next_seed();
                    for v in g.iter_mut() {
                        let f = r.f();
                        *v = if f < 0.5 { 0 } else if f < 0.8 { 1 } else { 2 + (r.f() * 2.99) as u8 };
                    }
                }
                4 => g.rotate_left(1),
                _ => g.rotate_right(1),
            }
            if let Some(lm) = s.find_mut(id) {
                lm.gp = g;
            }
            s.touch();
        }
        x += w + 3;
    }
    // ---- RATE and the mode
    let mut x = gx + sw;
    for (k, lab) in GRAB_DIVS.iter().enumerate().rev() {
        let w = bw(lab, F::Small, 4);
        x -= w;
        let on = grab_idx(pv[1]) == k;
        if btn(px, ui, st, &format!("gd{k}"), x, ty, w, 11, lab, if on { Sty::ChipRed } else { Sty::Chip }, GRAB_HELP[1]).clicked() {
            setv(s, 1, k as f32 / 3.0);
        }
        x -= 2;
    }
    tm(px, (x - 3) as f32, (ty + 6) as f32, "RATE", F::Tiny, INK, Al::R);

    // ---- the mode: where the hit comes from
    let my = wy + 222;
    tm(px, (wx + 6) as f32, (my + 4) as f32, "GRABS", F::Tiny, INK, Al::L);
    let mut x = wx + 40;
    for (k, lab) in LType::Grab.info().modes.iter().enumerate() {
        let w = 52;
        let on = mode as usize == k;
        if btn(px, ui, st, &format!("gm{k}"), x, my, w, 11, lab, if on { Sty::ChipRed } else { Sty::Chip }, mode_help(lab)).clicked() {
            if let Some(lm) = s.find_mut(id) {
                lm.mode[ab] = k as u8;
            }
            s.touch();
        }
        x += w + 3;
    }
    // ---- LOCK (0.5.2): keep one hit for a bar or two
    let lk = s.find(id).map(|l| l.xa[0]).unwrap_or(0.0);
    let li = crate::state::grab_lock_idx(lk);
    let mut x = x + 14;
    tm(px, x as f32, (my + 4) as f32, "LOCK", F::Tiny, INK, Al::L);
    x += 26;
    for (k, lab) in ["OFF", "1 BAR", "2 BARS"].iter().enumerate() {
        let w = 40;
        if btn(px, ui, st, &format!("glock{k}"), x, my, w, 11, lab, if li == k { Sty::ChipRed } else { Sty::Chip }, crate::state::xtra(&l)[0].1).clicked() {
            if let Some(lm) = s.find_mut(id) {
                lm.xa[0] = k as f32 / 2.0;
            }
            s.touch();
        }
        x += w + 3;
    }

    // ---- four drag tiles: SIZE, PITCH, DECAY, MIX
    let (ty0, th) = (wy + 240, 124);
    let tws = (ww - 8 - 3 * 4) / 4;
    for (k, &pi) in [0usize, 3, 4, 5].iter().enumerate() {
        let x0 = wx + 4 + k as i32 * (tws + 4);
        let v = pv[pi];
        let num = match pi {
            3 => {
                let sm = ((v - 0.5) * 12.0).round() as i32;
                if sm == 0 { "0 st".to_string() } else { format!("{:+} st", sm) }
            }
            _ => format!("{}", (v * 100.0).round()),
        };
        let ev = e;
        let mut art = |px: &mut Px, x: i32, y: i32, w: i32, h: i32| {
            let base = y + h - 6;
            match pi {
                0 => {
                    // four strikes, each as long as SIZE
                    let sub = w / 4;
                    let len = ((sub as f32) * (0.08 + 0.92 * ev[0])).round().max(2.0) as i32;
                    for r in 0..4 {
                        let hh = (h - 10) as f32 * (1.0 - 0.12 * r as f32);
                        for xx in 0..len.min(sub - 2) {
                            let a = hh * (1.0 - xx as f32 / len as f32 * 0.6);
                            px.vline(x + r * sub + xx, base - a as i32, base, if r == 0 && xx == 0 { RED } else { INK });
                        }
                    }
                }
                3 => {
                    // the repeats as notes on stairs
                    let mid = y + h / 2;
                    for r in 0..6 {
                        let semis = (ev[3] - 0.5) * (12.0 + 12.0 * r as f32);
                        let yy = mid - (semis * (h as f32 / 2.0 - 4.0) / 36.0).round() as i32;
                        let xx = x + 4 + r * (w - 8) / 6;
                        px.fill(xx, yy - 2, (w - 8) / 6 - 3, 5, if r == 0 { RED } else { INK });
                    }
                    for xx in (x..x + w).step_by(3) {
                        px.set(xx, mid, LGREY);
                    }
                }
                4 => {
                    for r in 0..8 {
                        let lv = (1.0 - ev[4] * 0.85).powi(r);
                        let hh = ((h - 10) as f32 * lv).round() as i32;
                        let xx = x + 2 + r * (w - 4) / 8;
                        px.fill(xx, base - hh, (w - 4) / 8 - 3, hh + 1, if r == 0 { RED } else { INK });
                    }
                }
                _ => {
                    // the live signal (dither) and the grab over it
                    let a = ((h - 10) as f32 * (1.0 - ev[5])).round() as i32;
                    let b = ((h - 10) as f32 * ev[5]).round() as i32;
                    px.tone(x + 4, base - a, w / 2 - 8, a + 1, 0.4, INK);
                    px.rect(x + 4, base - a, w / 2 - 8, a + 1, INK);
                    px.fill(x + w / 2 + 4, base - b, w / 2 - 8, b + 1, RED);
                    tm(px, (x + w / 4) as f32, (base + 4) as f32, "LIVE", F::Micro, TXT2, Al::C);
                    tm(px, (x + 3 * w / 4) as f32, (base + 4) as f32, "GRAB", F::Micro, TXT2, Al::C);
                }
            }
        };
        if let Some(nv) = tile(px, ui, st, &format!("gtile{pi}"), x0, ty0, tws, th, LType::Grab.info().params[pi], &num, v, 0, GRAB_HELP[pi], &mut art) {
            setv(s, pi, nv);
        }
    }
}
