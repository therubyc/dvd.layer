//! ADVANCED pages for SCRAMBLE, LOOP, BURN, PHASE, SMEAR and the CLASSIC disc
//! (0.5). Every page has the same parts: the title band, one big artwork you
//! play in, the modes as picture chips, the extras that only live here, the
//! six values as drag tiles, and HOW IT WORKS (numbered steps, the same
//! numbers on the artwork and on the controls of that step).
//!
//! The extras are stored in Layer.xa / Layer.xp. All of them at 0 = the
//! layer sounds exactly as before 0.5.

use super::*;
use crate::fx::lfo_shape;
use std::f32::consts::TAU;

const WX: i32 = 8;
const WY: i32 = 26;
const WW: i32 = 624;
const WH: i32 = 368;
/// the artwork
const AX: i32 = WX + 4;
const AY: i32 = WY + 14;
const AW: i32 = 324;
const AH: i32 = 290;
/// the right column
const RX0: i32 = WX + 332;
const RW: i32 = 288;
/// the six tiles
const TY: i32 = WY + 308;
const THT: i32 = 56;

/// the types that have their page here
pub(super) fn here(l: &Layer) -> bool {
    matches!(l.ty, LType::Scramble | LType::Loop | LType::Burn | LType::Phase | LType::Smear) || (l.ty == LType::Disc && !l.dk.on)
}

/// what the big red ADVANCED button says when you point at it
pub(super) fn adv_help(l: &Layer) -> &'static str {
    match l.ty {
        LType::Grab => "ADVANCED: the 16 steps big. paint hits and ratchets, slide from your pattern to the dice",
        LType::Pit => "ADVANCED: the filter big. drag its curve, pick one of eight characters",
        LType::Disc if l.dk.on => "ADVANCED: the spiral disc big. the three lasers, the disc type, groove and feedback",
        LType::Disc => "ADVANCED: the classic delay big. its echoes, the glide, digital grit and ping-pong",
        LType::Scramble => "ADVANCED: the slices big. paint your own 16 step scramble pattern",
        LType::Loop => "ADVANCED: the loop big. paint 8 notes, reach further back",
        LType::Burn => "ADVANCED: the burn curve big. draw your own distortion, cut the lows before",
        LType::Phase => "ADVANCED: the notches big. the shape of the sweep and sync to the bar",
        LType::Smear => "ADVANCED: the bands big. draw each band's delay, freeze single bands",
    }
}

struct Story {
    steps: [(&'static str, String); 4],
    /// which step each of the six values belongs to (1..4)
    tiles: [usize; 6],
    /// numbers on the artwork and the right column: x, y, step
    marks: Vec<(i32, i32, usize)>,
}

fn set_x(s: &mut State, id: u32, j: usize, v: f32) {
    if let Some(l) = s.find_mut(id) {
        l.xa[j] = v.clamp(0.0, 1.0);
    }
    s.touch();
}

fn set_xp(s: &mut State, id: u32, f: &dyn Fn(&mut [i8; 32])) {
    if let Some(l) = s.find_mut(id) {
        f(&mut l.xp);
    }
    s.touch();
}

fn pct(v: f32) -> String {
    format!("{}", (v * 100.0).round())
}

/// the number a value shows in its tile
fn num_txt(l: &Layer, pi: usize, v: f32, ab: usize) -> String {
    match (l.ty, pi) {
        (LType::Disc, 0) => super::time_label(l, v),
        (LType::Scramble, 0) => SCR_SLICE_N[((v * 5.0).round() as usize).min(5)].to_string(),
        (LType::Scramble, 4) => format!("×{:.2}", 2f32.powf((v - 0.5) * 2.0)),
        (LType::Loop, 1) => {
            let b = 2f32.powi((v * 5.0).round() as i32 - 4);
            if b >= 1.0 { format!("{b} BEAT") } else { format!("1/{}", (4.0 / b).round()) }
        }
        (LType::Loop, 0) => {
            let s = match l.mode[ab] {
                0 => (v * 24.0).round(),
                1 => -(v * 24.0).round(),
                2 => ((v - 0.5) * 24.0).round(),
                _ => (v * 24.0).round(),
            };
            if l.mode[ab] == 3 { format!("±{s} st") } else { format!("{s:+} st") }
        }
        (LType::Burn, 1) => {
            let bits = if l.mode[ab] == 2 { 1.0 + v * 11.0 } else { 1.0 + v * 15.0 };
            format!("{:.0} BIT", bits)
        }
        (LType::Burn, 2) => {
            let hz = 400.0 * 110f32.powf(v);
            if hz >= 1000.0 { format!("{:.1}k", hz / 1000.0) } else { format!("{hz:.0}") }
        }
        (LType::Phase, 0) => format!("{:.2}Hz", 0.03 * 2f32.powf(v * 8.0)),
        (LType::Smear, 5) => format!("{:+}", ((v - 0.5) * 48.0).round()),
        _ => pct(v),
    }
}

/// the page
#[allow(clippy::too_many_arguments)]
pub(super) fn page(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, vis: &Vis, beat: f64, t: f32, id: u32, ab: usize, eps: &HashMap<u32, [f32; 6]>) {
    let Some(l) = s.find(id).copied() else { return };
    window(px, WX, WY, WW, WH);
    let name = if l.ty == LType::Disc { "CLASSIC DISC" } else { l.ty.info().name };
    st.help = format!("{}: {}", name, l.ty.info().help.split_once(": ").map(|x| x.1).unwrap_or(""));
    if l.ty == LType::Disc {
        st.help = "CLASSIC DISC: the first delay of dvd.layer. what you play is written on the disc, one TIME later the laser reads it back".into();
    }
    px.fill(WX + 4, WY + 3, 5, 5, lcol(l.ty));
    px.rect(WX + 4, WY + 3, 5, 5, WHITE);
    let title = format!("{} {} · ADVANCED", short(id), name);
    tm(px, (WX + 12) as f32, (WY + 6) as f32, &title, F::Label, WHITE, Al::L);
    let cw = bw("× CLOSE", F::Small, 3);
    if btn(px, ui, st, "xclose", WX + WW - 3 - cw, WY + 2, cw, 8, "× CLOSE", Sty::TOn, "back to the layers").clicked() {
        st.adv = false;
    }
    tm(px, (WX + WW - 8 - cw) as f32, (WY + 6) as f32, if ab == 0 { "EDITING CALL A" } else { "EDITING RESPONSE B" }, F::Small, WHITE, Al::R);
    how_button(px, ui, st, WX + WW - 8 - cw - tw("EDITING RESPONSE B", F::Small) - 8, WY + 2);
    layer_mix(px, ui, st, s, id, WX + WW - 8 - cw - tw("EDITING RESPONSE B", F::Small) - 8 - bw("? HOW IT WORKS", F::Small, 3) - 8, WY + 2);

    let e = eps.get(&id).copied().unwrap_or(l.p[ab]);
    // the artwork's ground: the dotted well
    {
        let mut b = Sub::new(px, AX, AY, AW, AH);
        for y in 0..AH {
            for x in 0..AW {
                b.seti(x, y, if x % 8 == 4 && y % 8 == 4 { DOT } else { WELL });
            }
        }
    }
    modes(px, ui, st, s, &l, ab);
    let story = match l.ty {
        LType::Scramble => scramble(px, ui, st, s, &l, &e, ab, beat, t),
        LType::Loop => looper(px, ui, st, s, &l, &e, ab, beat, t),
        LType::Burn => burn(px, ui, st, s, &l, &e, ab, vis, t),
        LType::Phase => phase(px, ui, st, s, &l, &e, ab, beat, t),
        LType::Smear => smear(px, ui, st, s, &l, &e, ab, vis, t),
        _ => classic(px, ui, st, s, &l, &e, ab, vis, beat, t),
    };
    px.rect(AX, AY, AW, AH, INK);
    tiles(px, ui, st, s, &l, &e, ab, t);
    if st.how && st.menu == Menu::None {
        how(px, st, &story, t);
    }
}

/// the modes as chips with their pictures
fn modes(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, ab: usize) {
    let ms = l.modes();
    let n = ms.len() as i32;
    let w = (RW - (n - 1) * 3) / n;
    let cur = l.mode[ab] as usize;
    for (k, m) in ms.iter().enumerate() {
        let x = RX0 + k as i32 * (w + 3);
        let on = k == cur;
        let r = hit(ui, ("xm", k), x, AY, w, 24);
        let hov = r.hovered();
        px.fill(x, AY, w, 24, if on { INK } else if hov { WHITE } else { CHIP });
        px.rect(x, AY, w, 24, if hov { RED } else { INK });
        view::icon(px, mode_icon(m), (x + w / 2 - 12) as f32, (AY + 2) as f32, 24.0, 12.0, if on { WHITE } else { INK });
        tm(px, (x + w / 2) as f32, (AY + 19) as f32, *m, F::Micro, if on { WHITE } else { INK }, Al::C);
        if hov {
            st.help = mode_help(m).to_string();
        }
        if r.clicked() {
            let id = l.id;
            if let Some(lm) = s.find_mut(id) {
                lm.mode[ab] = k as u8;
            }
            s.touch();
        }
    }
}

/// the six values along the bottom, each with its display from the main window
#[allow(clippy::too_many_arguments)]
fn tiles(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, e: &[f32; 6], ab: usize, t: f32) {
    let info = l.ty.info();
    let tws = (WW - 8 - 5 * 4) / 6;
    let (names, phelp): ([&str; 6], [&str; 6]) = if l.ty == LType::Disc {
        (["TIME", "FEEDBACK", "WOBBLE", "WEAR", "SPREAD", "TONE"], ["TIME: how long until the laser reads it back (synced, or free ms)", "FEEDBACK: how much of every echo is written again", "WOBBLE: wow and flutter of the spindle", "WEAR: the laser loses whole chunks of the repeat", "SPREAD: the right side reads later", "TONE: how dark each repeat gets"])
    } else {
        (info.params, info.phelp)
    };
    for pi in 0..6 {
        let x0 = WX + 4 + pi as i32 * (tws + 4);
        let v = l.p[ab][pi];
        let num = num_txt(l, pi, v, ab);
        let (ev, ll) = (e[pi], *l);
        let kd = info.kinds[pi];
        let mut art = |px: &mut Px, x: i32, y: i32, w: i32, h: i32| {
            let mut b = Sub::new(px, 0, 0, LW as i32, LH as i32);
            let mut c = Cell { b: &mut b, px: x - 2, cvy: y + (h - 32) / 2, cw: w + 4, cvh: 32 };
            kind(&mut c, kd, ev, t, &ll);
        };
        if let Some(nv) = tile(px, ui, st, &format!("xt{pi}"), x0, TY, tws, THT, names[pi], &num, v, 0, phelp[pi], &mut art) {
            let id = l.id;
            if let Some(lm) = s.find_mut(id) {
                lm.p[ab][pi] = nv;
            }
            s.touch();
        }
    }
}

/// a slider between two words (the extras that blend the old way with yours)
#[allow(clippy::too_many_arguments)]
fn xslider(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, j: usize, y: i32, left: &str, right: &str) {
    let v = l.xa[j];
    let help = xtra(l).get(j).map(|x| x.1).unwrap_or("");
    let (x0, w) = (RX0, RW);
    px.fill(x0, y, w, 22, WHITE);
    px.rect(x0, y, w, 22, INK);
    tm(px, (x0 + 4) as f32, (y + 6) as f32, xtra(l).get(j).map(|x| x.0).unwrap_or(""), F::Tiny, INK, Al::L);
    tm(px, (x0 + w - 4) as f32, (y + 6) as f32, format!("{}%", (v * 100.0).round()), F::Small, if v > 0.0 { RED } else { INK }, Al::R);
    tm(px, (x0 + 4) as f32, (y + 16) as f32, left, F::Micro, if v < 0.5 { RED } else { TXT2 }, Al::L);
    tm(px, (x0 + w - 4) as f32, (y + 16) as f32, right, F::Micro, if v >= 0.5 { RED } else { TXT2 }, Al::R);
    let (tx, tww) = (x0 + 8 + tw(left, F::Micro), w - 16 - tw(left, F::Micro) - tw(right, F::Micro));
    let r = hit(ui, ("xsl", j), tx - 4, y + 10, tww + 8, 12);
    px.hline(tx, tx + tww, y + 16, LGREY);
    px.hline(tx, tx + (v * tww as f32) as i32, y + 16, RED);
    let kx = tx + (v * tww as f32).round() as i32;
    px.fill(kx - 2, y + 12, 5, 9, RED);
    px.rect(kx - 2, y + 12, 5, 9, INK);
    if r.hovered() || r.dragged() {
        st.help = format!("{help} · double click: 0");
    }
    if r.double_clicked() {
        set_x(s, l.id, j, 0.0);
    } else if r.dragged() || r.clicked() {
        if let Some(p) = r.interact_pointer_pos() {
            set_x(s, l.id, j, (p.x / 2.0 - tx as f32) / tww as f32);
        }
    }
}

/// an extra as a drag tile
#[allow(clippy::too_many_arguments)]
fn xtile(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, j: usize, x: i32, y: i32, w: i32, h: i32, num: &str, art: &mut dyn FnMut(&mut Px, i32, i32, i32, i32)) {
    let (nm, help) = xtra(l).get(j).copied().unwrap_or(("", ""));
    if let Some(v) = tile(px, ui, st, &format!("xx{j}"), x, y, w, h, nm, num, l.xa[j], 0, help, art) {
        set_x(s, l.id, j, v);
    }
    if l.xa[j] > 0.0 {
        px.fill(x + w - 3, y + 2, 2, 2, RED);
    }
}

/// a row of small tool buttons; returns the one clicked
fn tools(px: &mut Px, ui: &egui::Ui, st: &mut Ui, y: i32, list: &[(&str, &str)]) -> Option<usize> {
    let mut x = RX0;
    let mut got = None;
    for (k, (lab, help)) in list.iter().enumerate() {
        let w = bw(lab, F::Small, 4);
        if btn(px, ui, st, &format!("xtool{k}"), x, y, w, 11, lab, Sty::Chip, help).clicked() {
            got = Some(k);
        }
        x += w + 3;
    }
    got
}

/// HOW IT WORKS: the story card and the numbers, one step after another
fn how(px: &mut Px, st: &mut Ui, sto: &Story, t: f32) {
    let now = ((t / 2.2) as usize) % 4;
    // the story sits at the bottom of the right column, over the plain words
    let (cx0, cy0, cw0) = (RX0, AY + AH - (4 * 12 + 6), RW);
    px.fill(cx0, cy0, cw0, 4 * 12 + 6, WHITE);
    px.rect(cx0, cy0, cw0, 4 * 12 + 6, INK);
    for (i, (nm, txt)) in sto.steps.iter().enumerate() {
        let yy = cy0 + 4 + i as i32 * 12;
        let on = i == now;
        if on {
            px.fill(cx0 + 2, yy - 1, cw0 - 4, 11, RED);
        }
        how_badge(px, cx0 + 8, yy + 4, i + 1, !on);
        tm(px, (cx0 + 15) as f32, (yy + 5) as f32, *nm, F::Tiny, if on { WHITE } else { INK }, Al::L);
        tm(px, (cx0 + 58) as f32, (yy + 5) as f32, txt, F::Micro, if on { WHITE } else { TXT2 }, Al::L);
    }
    for &(x, y, n) in &sto.marks {
        how_badge(px, x, y, n, n - 1 != now);
    }
    let tws = (WW - 8 - 5 * 4) / 6;
    for (pi, &n) in sto.tiles.iter().enumerate() {
        let x0 = WX + 4 + pi as i32 * (tws + 4);
        how_badge(px, x0 + tws - 34, TY + 5, n, n - 1 != now);
    }
    if !st.help.contains(": drag") && !st.help.contains("click") {
        st.help = format!("{} {}: {}", ["①", "②", "③", "④"][now], sto.steps[now].0, sto.steps[now].1);
    }
}

/// a grey panel with a few lines of plain words
fn info(px: &mut Px, y: i32, lines: &[&str]) {
    let ih = AY + AH - y;
    if ih < 12 {
        return;
    }
    px.fill(RX0, y, RW, ih, PANEL);
    px.rect(RX0, y, RW, ih, INK);
    for (k, ln) in lines.iter().enumerate() {
        if 8 + k as i32 * 11 > ih - 4 {
            break;
        }
        tm(px, (RX0 + 6) as f32, (y + 8 + k as i32 * 11) as f32, *ln, F::Micro, INK, Al::L);
    }
}

/// a little waveform of slice `k` (the same picture for the same slice)
fn mini_wave(px: &mut Px, x: i32, y: i32, w: i32, h: i32, k: i64, c: u8) {
    let mid = y + h / 2;
    for xx in 0..w {
        let env = (1.0 - xx as f32 / w as f32 * 0.7) * (0.4 + 0.6 * hash(k, 51, 1));
        let a = ((hash(k * 97 + xx as i64, 52, 2) - 0.5) * 2.0 * env * (h as f32 / 2.0 - 1.0)) as i32;
        px.vline(x + xx, mid - a.abs(), mid + a.abs(), c);
    }
}

// ------------------------------------------------------------------ SCRAMBLE

const SCR_WAYS: [&str; 4] = ["STUT", "SWAP", "XOR", "HOLD"];

#[allow(clippy::too_many_arguments)]
fn scramble(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, e: &[f32; 6], ab: usize, beat: f64, _t: f32) -> Story {
    let id = l.id;
    let mode = l.mode[ab];
    let sb = SCR_SLICES[((e[0] * 5.0).round() as usize).min(5)];
    let sl = (beat.max(0.0) / sb).floor() as i64;
    let cyc = sl.div_euclid(16);
    let cur = sl.rem_euclid(16) as usize;
    let sd = id as i64 * 17 + 3;

    // ---- the artwork: the 16 slices of this cycle as data blocks
    tm(px, (AX + 6) as f32, (AY + 7) as f32, format!("THE 16 SLICES · {} EACH · NOW {}", SCR_SLICE_N[((e[0] * 5.0).round() as usize).min(5)], cur + 1), F::Tiny, INK, Al::L);
    let (gx, gy) = (AX + 6, AY + 16);
    let (cw, ch, gap) = (74, 57, 5);
    let reps = 1 + (e[2] * 3.0).floor() as i32;
    for i in 0..16usize {
        let (cx, cy) = (gx + (i % 4) as i32 * (cw + gap), gy + (i / 4) as i32 * (ch + gap));
        let si = cyc * 16 + i as i64;
        let (sw, way, gate, pat) = scr_step(si, e, mode, &l.xa, &l.xp, id);
        let now = i == cur;
        px.fill(cx, cy, cw, ch, WHITE);
        let (ix, iy, iw, ih) = (cx + 3, cy + 10, cw - 6, ch - 14);
        if gate {
            px.fill(ix, iy, iw, ih, INK);
            tm(px, (cx + cw / 2) as f32, (iy + ih / 2) as f32, "GATE", F::Micro, WHITE, Al::C);
        } else if !sw {
            mini_wave(px, ix, iy, iw, ih, si, GREY);
        } else {
            match way {
                0 => {
                    // STUTTER: the start of the slice again and again
                    let n = (1 + (e[2] * 7.0).floor() as i32).min(6);
                    let sub = iw / n;
                    for q in 0..n {
                        mini_wave(px, ix + q * sub, iy, sub - 1, ih, si, if q == 0 { INK } else { RED });
                    }
                }
                1 => {
                    // SWAP: a slice from further back
                    let back = 1 + (hash(si, 2, sd) * (1.0 + e[3] * 15.0)).floor() as i64;
                    let sub = iw / reps;
                    for q in 0..reps {
                        mini_wave(px, ix + q * sub, iy, sub - 1, ih, si - back, if q == 0 { INK } else { RED });
                    }
                    tm(px, (cx + cw - 4) as f32, (cy + 5) as f32, format!("◂{back}"), F::Micro, RED, Al::R);
                }
                2 => {
                    // XOR: the live bits against old bits
                    mini_wave(px, ix, iy, iw, ih, si, INK);
                    for yy in 0..ih {
                        for xx in 0..iw {
                            if (xx / 2 + yy / 2) % 2 == 0 && hash(si * 13 + (xx / 4) as i64, yy as i64 / 3, 7) < 0.5 {
                                px.set(ix + xx, iy + yy, RED);
                            }
                        }
                    }
                }
                _ => {
                    // HOLD: one tiny grain held
                    for q in 0..ih / 3 {
                        px.hline(ix, ix + iw - 1, iy + q * 3 + 1, if q % 2 == 0 { RED } else { INK });
                    }
                }
            }
            if l.xa[1] > 0.0 && hash(si, 33, sd) < l.xa[1] {
                tm(px, (cx + 3) as f32, (cy + 5) as f32, "◂◂", F::Micro, RED, Al::L);
            }
        }
        // where the decision came from: your pattern (P) or the dice (a die)
        let tag = if pat { "YOU" } else { "DICE" };
        tm(px, (cx + cw / 2) as f32, (cy + 5) as f32, if sw && !gate { format!("{tag} {}", SCR_WAYS[way as usize & 3]) } else { format!("{tag} {}", i + 1) }, F::Micro, if sw { INK } else { TXT2 }, Al::C);
        px.rect(cx, cy, cw, ch, if now { RED } else { INK });
        if now {
            px.rect(cx - 1, cy - 1, cw + 2, ch + 2, RED);
            px.rect(cx - 2, cy - 2, cw + 4, ch + 4, RED);
        }
    }
    let ly = gy + 4 * (ch + gap) + 4;
    tm(px, (AX + 6) as f32, ly as f32, "grey = live · red = scrambled · YOU = your pattern · DICE = the dice", F::Micro, TXT2, Al::L);

    // ---- the right column: your 16 steps
    let (px0, py0) = (RX0, AY + 30);
    tm(px, px0 as f32, (py0 + 4) as f32, "YOUR 16 STEPS", F::Tiny, INK, Al::L);
    tm(px, (px0 + RW) as f32, (py0 + 4) as f32, "click: way · again: live", F::Micro, TXT2, Al::R);
    let (ex, ey) = (px0 + 26, py0 + 10);
    let colw = (RW - 26) / 16;
    let rowh = 13;
    let rows: [(&str, i8); 5] = [("HOLD", 4), ("XOR", 3), ("SWAP", 2), ("STUT", 1), ("LIVE", 0)];
    let area = hit(ui, "xspat", ex, ey, colw * 16, rowh * 5);
    let pick = |p: Option<Pos2>| -> Option<(usize, i8)> {
        let p = p?;
        let (x, y) = (p.x / 2.0 - ex as f32, p.y / 2.0 - ey as f32);
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let i = (x as i32 / colw) as usize;
        let r = (y as i32 / rowh).clamp(0, 4) as usize;
        (i < 16).then_some((i, rows[r].1))
    };
    if area.drag_started() || area.clicked() {
        if let Some((i, v)) = pick(area.interact_pointer_pos()) {
            let nv = if l.xp[i] == v { 0 } else { v };
            st.gpaint = nv as u8;
            set_xp(s, id, &|xp| xp[i] = nv);
            if l.xa[0] <= 0.0 {
                set_x(s, id, 0, 1.0);
            }
        }
    } else if area.dragged() {
        if let Some((i, _)) = pick(area.interact_pointer_pos()) {
            let v = st.gpaint as i8;
            if l.xp[i] != v {
                set_xp(s, id, &|xp| xp[i] = v);
            }
        }
    }
    if area.hovered() {
        st.help = "YOUR 16 STEPS: click a box to choose what that slice does (STUTTER, SWAP, XOR, HOLD or LIVE), drag to paint. painting turns PATTERN up".into();
    }
    let hov = pick(ui.ctx().pointer_hover_pos()).filter(|_| area.hovered());
    for (r, (nm, _)) in rows.iter().enumerate() {
        tm(px, px0 as f32, (ey + r as i32 * rowh + 6) as f32, *nm, F::Micro, INK, Al::L);
    }
    for i in 0..16usize {
        let x = ex + i as i32 * colw;
        if i % 4 == 0 && i > 0 {
            px.vline(x, ey - 2, ey + rowh * 5 + 1, GREY);
        }
        for (r, &(_, v)) in rows.iter().enumerate() {
            let y = ey + r as i32 * rowh;
            let on = l.xp[i].clamp(0, 4) == v;
            px.fill(x + 1, y + 1, colw - 2, rowh - 2, if on { if v == 0 { GREY } else { INK } } else { WHITE });
            px.rect(x + 1, y + 1, colw - 2, rowh - 2, if hov == Some((i, v)) { RED } else if on { INK } else { LGREY });
        }
        let y = ey + 5 * rowh + 1;
        px.fill(x + 1, y, colw - 2, 3, if i == cur { RED } else { LGREY });
    }
    let sy = ey + 5 * rowh + 8;
    xslider(px, ui, st, s, l, 0, sy, "THE DICE", "YOUR PATTERN");
    let ty = sy + 26;
    if let Some(k) = tools(px, ui, st, ty, &[("CLEAR", "every step live"), ("KEEP DICE", "copy what the dice do in this cycle into your pattern"), ("ROLLS", "a stutter on every 4th"), ("◂", "one step earlier"), ("▸", "one step later")]) {
        let mut p = l.xp;
        match k {
            0 => p[..16].iter_mut().for_each(|v| *v = 0),
            1 => {
                for i in 0..16 {
                    let (sw, way, _, _) = scr_step(cyc * 16 + i as i64, e, mode, &[0.0; 4], &l.xp, id);
                    p[i] = if sw { way as i8 + 1 } else { 0 };
                }
            }
            2 => {
                for i in 0..16 {
                    p[i] = if i % 4 == 3 { 1 } else if i == 14 { 2 } else { 0 };
                }
            }
            3 => p[..16].rotate_left(1),
            _ => p[..16].rotate_right(1),
        }
        set_xp(s, id, &|xp| *xp = p);
        if k > 0 && k < 3 && l.xa[0] <= 0.0 {
            set_x(s, id, 0, 1.0);
        }
    }
    let ry = ty + 16;
    let rh = 56;
    let rv = l.xa[1];
    info(px, ry + rh + 4, &[
        "the sound is cut into slices (SLICE). for every slice:",
        "the dice decide (CHANCE) if it is scrambled, and how",
        "(the mode), or your 16 steps decide. PATTERN slides",
        "between the two. GATE drops a slice to silence.",
        "STUTTER repeats its start (REPEATS), SWAP plays an",
        "older slice (SPREAD: how old), XOR mixes the bits of",
        "old and live, HOLD freezes a tiny grain. PITCH = speed",
    ]);
    xtile(px, ui, st, s, l, 1, RX0, ry, RW, rh, &pct(rv), &mut |px, x, y, w, h| {
        // a slice and how often it turns round
        let n = 6;
        let sub = w / n;
        for q in 0..n {
            let back = hash(q as i64, 33, 5) < rv;
            let (xx, ww) = (x + q * sub + 1, sub - 3);
            mini_wave(px, xx, y + 2, ww, h - 4, if back { 99 - q as i64 } else { q as i64 }, if back { RED } else { GREY });
            if back {
                tm(px, (xx + ww / 2) as f32, (y + h / 2) as f32, "◂◂", F::Micro, INK, Al::C);
            }
        }
    });

    Story {
        steps: [
            ("SLICE", format!("the sound is cut in {} pieces", SCR_SLICE_N[((e[0] * 5.0).round() as usize).min(5)])),
            ("DECIDE", "every slice: the dice or your pattern".into()),
            ("SCRAMBLE", "stutter, swap, xor or hold it".into()),
            ("BACK", "then the live sound returns (GATE drops it)".into()),
        ],
        tiles: [1, 2, 3, 3, 3, 4],
        marks: vec![(gx + 2, gy + 2, 1), (RX0 + 80, AY + 34, 2), (RX0 + RW / 2, sy + 5, 2), (RX0 + 8, AY + 4, 3), (gx + cw - 4, gy + ch + gap + 2, 3)],
    }
}

// ------------------------------------------------------------------ LOOP

#[allow(clippy::too_many_arguments)]
fn looper(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, e: &[f32; 6], ab: usize, beat: f64, _t: f32) -> Story {
    let id = l.id;
    let mode = l.mode[ab];
    let len_b = 2f64.powi((e[1] * 5.0).round() as i32 - 4);
    let b = beat.max(0.0);
    let seg = (b / len_b).floor() as i64;
    let ph = ((b - seg as f64 * len_b) / len_b) as f32;
    let sd = id as i64 * 31 + 7;
    let (semis, from_pat) = loop_semis(seg, e, mode, &l.xa, &l.xp, id);
    let rate = 2f32.powf(semis / 12.0);
    // the same group and grid steps as the sound (HOLD, JITTER on the grid)
    let hn = crate::state::LOOP_HOLD[crate::state::loop_hold_idx(l.xa[2])] as i64;
    let grp = seg.div_euclid(hn);
    let rev = (mode == 2) ^ (hash(grp, 4, sd) < e[3] * 0.8);
    let q = len_b.min(0.25);
    let jit_b = ((hash(grp, 3, sd) as f64 * e[2] as f64 * len_b * 2.0 + l.xa[1] as f64 * 2.0) / q).round() * q + (seg - grp * hn) as f64 * len_b;

    // ---- the artwork, top: the track of the last two bars, the slice grabbed from it
    let (tx, ty, tww, th) = (AX + 6, AY + 22, AW - 12, 104);
    // how much of the past to show: enough for the slice and where it comes from
    let span = ((len_b * rate as f64 + jit_b + len_b) * 2.5).clamp(1.0, 8.0).ceil();
    tm(px, tx as f32, (AY + 8) as f32, format!("THE PAST · {} BEAT{}", span, if span > 1.0 { "S" } else { "" }), F::Tiny, INK, Al::L);
    tm(px, (tx + tww) as f32, (AY + 8) as f32, "NOW · IN ▸", F::Tiny, RED, Al::R);
    px.fill(tx, ty, tww, th, WHITE);
    px.rect(tx, ty, tww, th, INK);
    let xb = |ago: f64| -> i32 { tx + tww - 1 - (ago / span * (tww - 2) as f64).round() as i32 };
    for bt in 0..=span as i64 {
        px.vline(xb(bt as f64 + b.fract()), ty + 1, ty + th - 2, if (b.floor() as i64 - bt) % 4 == 0 { GREY } else { LGREY });
    }
    // a pseudo signal, it scrolls with time
    let mid = ty + th / 2;
    for xx in 1..tww - 1 {
        let ago = (tww - 1 - xx) as f64 / (tww - 2) as f64 * span;
        let k = ((b - ago) * 32.0).floor() as i64;
        let a = (hash(k, 61, 3) * (th as f32 / 2.0 - 6.0)) as i32;
        px.vline(tx + xx, mid - a / 2, mid + a / 2, LGREY);
    }
    // the slice: grabbed at its start, it ends where the slice began (minus jitter and reach)
    let into = ph as f64 * len_b;
    let a_ago = into + jit_b + if rev { 0.0 } else { len_b * rate as f64 };
    let z_ago = into + jit_b + if rev { len_b * rate as f64 } else { 0.0 };
    let (xa_, xz) = (xb(a_ago.max(z_ago)).max(tx + 1), xb(a_ago.min(z_ago)).min(tx + tww - 2));
    if xz > xa_ {
        px.tone(xa_, ty + 4, xz - xa_, th - 8, 0.35, RED);
        px.rect(xa_, ty + 3, xz - xa_, th - 6, RED);
    }
    // the read head
    let head_ago = if rev { a_ago + len_b * rate as f64 * ph as f64 - into } else { a_ago - len_b * rate as f64 * ph as f64 };
    let head_ago = head_ago.max(0.0);
    let hx = xb(head_ago).clamp(tx + 1, tx + tww - 2);
    px.fill(hx - 1, ty - 4, 3, th + 8, INK);
    px.fill(hx - 3, ty - 6, 7, 3, RED);
    tm(px, (hx + 4).min(tx + tww - 50) as f32, (ty + th + 4) as f32, format!("READ {}{:+} st", if rev { "◂ " } else { "" }, semis), F::Micro, RED, Al::L);

    // ---- the artwork, bottom: eight slices, their notes
    let (nx, ny, nw, nh) = (AX + 6, ty + th + 22, AW - 12, AH - (th + 22 + 22) - 30);
    tm(px, nx as f32, (ny - 6) as f32, "EVERY SLICE A NOTE · 8 SLICES", F::Tiny, INK, Al::L);
    px.fill(nx, ny, nw, nh, WHITE);
    px.rect(nx, ny, nw, nh, INK);
    let g0 = seg.div_euclid(8) * 8;
    let colw = nw / 8;
    let ymid = ny + nh / 2;
    for st_ in (-24..=24).step_by(12) {
        let yy = ymid - (st_ as f32 / 24.0 * (nh as f32 / 2.0 - 4.0)) as i32;
        px.hline(nx + 1, nx + nw - 2, yy, if st_ == 0 { GREY } else { LGREY });
    }
    for i in 0..8 {
        let sg = g0 + i;
        let (sm, fp) = loop_semis(sg, e, mode, &l.xa, &l.xp, id);
        let x = nx + 2 + i as i32 * colw;
        let yy = ymid - (sm / 24.0 * (nh as f32 / 2.0 - 4.0)) as i32;
        let now = sg == seg;
        if fp {
            px.fill(x + 2, yy - 3, colw - 6, 6, if now { RED } else { INK });
        } else {
            px.tone(x + 2, yy - 3, colw - 6, 6, 0.5, if now { RED } else { INK });
            px.rect(x + 2, yy - 3, colw - 6, 6, if now { RED } else { INK });
        }
        let back = (mode == 2) ^ (hash(sg.div_euclid(hn), 4, sd) < e[3] * 0.8);
        tm(px, (x + colw / 2 - 2) as f32, (ny + nh - 6) as f32, format!("{}{:+}", if back { "◂" } else { "" }, sm), F::Micro, if now { RED } else { TXT2 }, Al::C);
        if now {
            px.rect(x, ny + 2, colw - 2, nh - 4, RED);
        }
    }
    tm(px, (nx + nw) as f32, (ny - 6) as f32, if from_pat { "your notes" } else { "the mode picks" }, F::Micro, RED, Al::R);

    // ---- right column: your 8 notes
    let (ex, ey, ew, eh) = (RX0, AY + 40, RW, 92);
    tm(px, ex as f32, (AY + 34) as f32, "YOUR 8 NOTES", F::Tiny, INK, Al::L);
    tm(px, (ex + ew) as f32, (AY + 34) as f32, "drag up / down · double click: 0", F::Micro, TXT2, Al::R);
    px.fill(ex, ey, ew, eh, WHITE);
    px.rect(ex, ey, ew, eh, INK);
    let cwn = (ew - 4) / 8;
    let emid = ey + eh / 2;
    let sc = (eh as f32 / 2.0 - 4.0) / 24.0;
    for st_ in (-24..=24).step_by(12) {
        let yy = emid - (st_ as f32 * sc) as i32;
        px.hline(ex + 1, ex + ew - 2, yy, if st_ == 0 { GREY } else { LGREY });
        tm(px, (ex + ew - 3) as f32, yy as f32 - 3.0, format!("{st_:+}"), F::Micro, TXT2, Al::R);
    }
    let area = hit(ui, "xnotes", ex, ey, ew, eh);
    let pick = |p: Option<Pos2>| -> Option<(usize, i8)> {
        let p = p?;
        let (x, y) = (p.x / 2.0 - (ex + 2) as f32, p.y / 2.0);
        if x < 0.0 {
            return None;
        }
        let i = (x as i32 / cwn) as usize;
        let v = (((emid as f32 - y) / sc).round() as i32).clamp(-24, 24) as i8;
        (i < 8).then_some((i, v))
    };
    if area.double_clicked() {
        if let Some((i, _)) = pick(area.interact_pointer_pos()) {
            set_xp(s, id, &|xp| xp[i] = 0);
        }
    } else if area.dragged() || area.clicked() {
        if let Some((i, v)) = pick(area.interact_pointer_pos()) {
            if l.xp[i] != v {
                set_xp(s, id, &|xp| xp[i] = v);
            }
            if l.xa[0] <= 0.0 {
                set_x(s, id, 0, 1.0);
            }
        }
    }
    if area.hovered() {
        st.help = "YOUR 8 NOTES: one note per slice, in semitones. drag to set, double click: 0. drawing turns NOTES up".into();
    }
    let cur8 = seg.rem_euclid(8) as usize;
    for i in 0..8usize {
        let x = ex + 2 + i as i32 * cwn;
        let v = l.xp[i].clamp(-24, 24) as f32;
        let yy = emid - (v * sc) as i32;
        let (y0, y1) = (yy.min(emid), yy.max(emid));
        px.tone(x + 3, y0, cwn - 6, (y1 - y0).max(1), 0.6, if i == cur8 { RED } else { INK });
        px.fill(x + 2, yy - 1, cwn - 4, 3, if i == cur8 { RED } else { INK });
        tm(px, (x + cwn / 2) as f32, (ey + eh + 5) as f32, format!("{}", i + 1), F::Micro, if i == cur8 { RED } else { TXT2 }, Al::C);
    }
    let sy = ey + eh + 12;
    xslider(px, ui, st, s, l, 0, sy, "THE MODE", "YOUR NOTES");
    let ty2 = sy + 26;
    if let Some(k) = tools(px, ui, st, ty2, &[("CLEAR", "all notes 0"), ("OCTAVES", "0 +12 0 -12 ..."), ("MINOR", "a minor arpeggio up"), ("DICE", "roll 8 notes"), ("◂", "one slice earlier"), ("▸", "one slice later")]) {
        let mut p = l.xp;
        match k {
            0 => p[..8].iter_mut().for_each(|v| *v = 0),
            1 => p[..8].copy_from_slice(&[0, 12, 0, -12, 0, 12, 24, -12]),
            2 => p[..8].copy_from_slice(&[0, 3, 7, 12, 15, 12, 7, 3]),
            3 => {
                let mut r = s.next_seed();
                for v in p[..8].iter_mut() {
                    *v = [0i8, 0, 3, 5, 7, 12, -5, -12, 10][(r.f() * 8.99) as usize];
                }
            }
            4 => p[..8].rotate_left(1),
            _ => p[..8].rotate_right(1),
        }
        set_xp(s, id, &|xp| *xp = p);
        if (1..4).contains(&k) && l.xa[0] <= 0.0 {
            set_x(s, id, 0, 1.0);
        }
    }
    let ry = ty2 + 16;
    let rv = l.xa[1];
    info(px, ry + 60, &[
        "LOOP grabs a slice of what just played (LENGTH) and",
        "reads it again, faster (higher) or slower (lower).",
        "UP, DOWN and OTP use PITCH, STEP picks a new interval",
        "every slice, or your 8 notes play one per slice.",
        "DIR reads slices backwards, JITTER and REACH grab",
        "them from further back (on the grid). HOLD replays",
        "one grab for 2..16 slices. FADE and GRAIN shape them",
    ]);
    let hw = (RW - 4) / 2;
    let hv = l.xa[2];
    let hn = crate::state::LOOP_HOLD[crate::state::loop_hold_idx(hv)];
    xtile(px, ui, st, s, l, 2, RX0 + hw + 4, ry, hw, 56, &if hn <= 1 { "OFF".to_string() } else { format!("×{hn}") }, &mut |px, x, y, w, h| {
        // one grab (red) and the slices that replay it
        let n = hn.max(1) as i32;
        let cw = ((w - 4) / 16).max(2);
        for i in 0..16 {
            let xx = x + 2 + i * cw;
            let first = i % n == 0;
            if first {
                px.fill(xx, y + 4, cw - 1, h - 8, RED);
            } else {
                px.tone(xx, y + 4, cw - 1, h - 8, 0.5, RED);
                px.rect(xx, y + 4, cw - 1, h - 8, RED);
            }
        }
    });
    xtile(px, ui, st, s, l, 1, RX0, ry, hw, 56, &format!("+{:.2} BEAT", rv * 2.0), &mut |px, x, y, w, h| {
        // how far back the slice is grabbed: a bracket moving left from NOW
        px.hline(x, x + w - 1, y + h / 2, LGREY);
        let back = (rv * (w as f32 * 0.7)) as i32;
        let sw_ = (w / 6).max(8);
        px.tone(x + w - 4 - back - sw_, y + 3, sw_, h - 6, 0.5, RED);
        px.rect(x + w - 4 - back - sw_, y + 3, sw_, h - 6, RED);
        px.fill(x + w - 3, y + 1, 2, h - 2, INK);
        if back > 2 {
            px.line((x + w - 4 - back) as f32, (y + h / 2) as f32, (x + w - 5) as f32, (y + h / 2) as f32, RED);
        }
    });

    Story {
        steps: [
            ("GRAB", "a slice of the past (LENGTH, REACH)".into()),
            ("READ", "read again, pitched: faster = higher".into()),
            ("NEXT", "every slice a new note (the mode or yours)".into()),
            ("SHAPE", "FADE lets it die, GRAIN chops it".into()),
        ],
        tiles: [2, 1, 1, 2, 4, 4],
        marks: vec![(xa_ + 4, ty + 8, 1), (hx, ty - 9, 2), (RX0 + 70, AY + 34, 3), (nx + nw - 8, ny + 6, 3)],
    }
}

// ------------------------------------------------------------------ BURN

/// what the mode's curve makes of a driven input (before BITS)
fn burn_mode_y(mode: u8, xd: f32) -> f32 {
    match mode {
        0 => (xd * 1.2).sin(),
        1 => 0.8f32.copysign(xd) * (xd.abs() * 8.0).min(1.0),
        2 => (xd * 0.7).tanh(),
        _ => xd.clamp(-0.9, 0.9),
    }
}

#[allow(clippy::too_many_arguments)]
fn burn(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, e: &[f32; 6], ab: usize, vis: &Vis, t: f32) -> Story {
    let id = l.id;
    let mode = l.mode[ab];
    let g = 1.0 + e[0] * 24.0;
    let comp = 1.0 / (1.0 + e[0] * 0.8);
    let lv = if mode == 2 { 2f32.powf(1.0 + e[1] * 11.0) } else { 2f32.powf(1.0 + e[1] * 15.0) } * 0.5;
    let own = l.xa[0];
    let out = |x: f32| -> f32 {
        let xd = x * g;
        let mut y = burn_mode_y(mode, xd) * comp;
        if own > 0.0 {
            y += (burn_curve(&l.xp, xd.clamp(-1.0, 1.0)) * comp - y) * own;
        }
        if mode != 1 {
            y = (y * lv).round() / lv;
        }
        y
    };
    // ---- the curve: input left to right, what comes out bottom to top
    let (cx0, cy0, cs) = (AX + 8, AY + 18, 236);
    tm(px, cx0 as f32, (AY + 8) as f32, "THE BURN CURVE · in ▸ out", F::Tiny, INK, Al::L);
    px.fill(cx0, cy0, cs, cs, WHITE);
    px.rect(cx0, cy0, cs, cs, INK);
    let (mx, my) = (cx0 + cs / 2, cy0 + cs / 2);
    px.hline(cx0 + 1, cx0 + cs - 2, my, LGREY);
    px.vline(mx, cy0 + 1, cy0 + cs - 2, LGREY);
    px.line_d((cx0 + 1) as f32, (cy0 + cs - 2) as f32, (cx0 + cs - 2) as f32, (cy0 + 1) as f32, LGREY, 3, 0);
    let half = (cs / 2 - 3) as f32;
    let to = |x: f32, y: f32| -> (f32, f32) { (mx as f32 + x * half, my as f32 - y * half) };
    // the mode alone (grey), the drawn one (red dashes), what you hear (black)
    let mut prev: [Option<(f32, f32)>; 3] = [None; 3];
    for i in 0..=cs * 2 {
        let x = i as f32 / (cs * 2) as f32 * 2.0 - 1.0;
        let xd = x * g;
        let ys = [burn_mode_y(mode, xd) * comp, burn_curve(&l.xp, xd.clamp(-1.0, 1.0)) * comp, out(x)];
        for k in 0..3 {
            let p = to(x, ys[k].clamp(-1.0, 1.0));
            if let Some(q) = prev[k] {
                match k {
                    0 => px.line(q.0, q.1, p.0, p.1, GREY),
                    1 => {
                        if own > 0.0 && i % 6 < 3 {
                            px.line(q.0, q.1, p.0, p.1, RED);
                        }
                    }
                    _ => px.ln([q.0, q.1], [p.0, p.1], INK, 2.0),
                }
            }
            prev[k] = Some(p);
        }
    }
    // the live level on the curve
    let lvl = vis.lvl_of(id).clamp(0.0, 1.0);
    let lx = (lvl * 0.9).min(1.0);
    let (ax_, ay_) = to(lx, out(lx).clamp(-1.0, 1.0));
    if lvl > 0.01 {
        px.vline(ax_ as i32, cy0 + 1, cy0 + cs - 2, RED);
        px.fill(ax_ as i32 - 2, ay_ as i32 - 2, 5, 5, RED);
    }
    // your 8 points: drag them (the curve is mirrored for the negative half)
    let area = hit(ui, "xcurve", mx, cy0, cs / 2, cs);
    let ptx = |i: usize| -> f32 { (i + 1) as f32 / 8.0 / g.max(1.0) };
    let _ = ptx;
    if area.dragged() || area.clicked() {
        if let Some(p) = area.interact_pointer_pos() {
            let (x, y) = ((p.x / 2.0 - mx as f32) / half, (my as f32 - p.y / 2.0) / half);
            // the point under the pointer, on the drawn curve's own axis (driven input)
            let xd = (x * g).clamp(0.0, 1.0);
            let i = ((xd * 8.0).round() as usize).clamp(1, 8) - 1;
            let v = ((y / comp).clamp(0.0, 1.0) * 127.0).round() as i8;
            if l.xp[i] != v {
                set_xp(s, id, &|xp| xp[i] = v);
            }
            if own <= 0.0 {
                set_x(s, id, 0, 1.0);
            }
        }
    }
    if area.hovered() || area.dragged() {
        st.help = "the burn curve: drag in the right half to draw your own (mirrored below). drawing turns OWN CURVE up".into();
    }
    if own > 0.0 {
        for i in 0..8 {
            let xd = (i + 1) as f32 / 8.0;
            let x = xd / g;
            if x <= 1.0 {
                let (hx, hy) = to(x, (l.xp[i].max(0) as f32 / 127.0 * comp).min(1.0));
                px.fill(hx as i32 - 2, hy as i32 - 2, 5, 5, WHITE);
                px.rect(hx as i32 - 2, hy as i32 - 2, 5, 5, RED);
            }
        }
    }
    // ---- next to it: a sine through the curve
    let (wx0, wy0, ww0) = (cx0 + cs + 6, cy0, AW - cs - 20);
    for (k, lab) in ["IN", "OUT"].iter().enumerate() {
        let y = wy0 + k as i32 * (cs / 2 + 2);
        let h = cs / 2 - 2;
        px.fill(wx0, y, ww0, h, WHITE);
        px.rect(wx0, y, ww0, h, INK);
        tm(px, (wx0 + 3) as f32, (y + 5) as f32, *lab, F::Micro, TXT2, Al::L);
        let ym = y + h / 2;
        let mut prev = None;
        for xx in 0..ww0 - 2 {
            let ph = xx as f32 / (ww0 - 2) as f32 * 2.0 + t * 0.3;
            let x = 0.85 * (TAU * ph).sin();
            // RATE: the burn holds every sample a while
            let hold = 1.0 + (1.0 - e[2]) * 6.0;
            let phh = if k == 0 { ph } else { ((xx as f32 / hold).floor() * hold) / (ww0 - 2) as f32 * 2.0 + t * 0.3 };
            let x = if k == 0 { x } else { 0.85 * (TAU * phh).sin() };
            let v = if k == 0 { x } else { out(x).clamp(-1.0, 1.0) };
            let yy = ym as f32 - v * (h as f32 / 2.0 - 3.0);
            if let Some(p) = prev {
                px.line((wx0 + xx) as f32, p, (wx0 + xx + 1) as f32, yy, if k == 0 { GREY } else { INK });
            }
            prev = Some(yy);
        }
    }
    tm(px, (AX + 8) as f32, (cy0 + cs + 8) as f32, "grey = the mode · red = your curve · black = what you hear", F::Micro, TXT2, Al::L);

    // ---- right column
    let sy = AY + 32;
    xslider(px, ui, st, s, l, 0, sy, "THE MODE", "YOUR CURVE");
    let ty2 = sy + 26;
    if let Some(k) = tools(px, ui, st, ty2, &[("SOFT", "a soft knee"), ("HARD", "hard and loud"), ("FOLD", "it folds back over"), ("STAIRS", "four big steps"), ("BREAK", "a gap in the middle, crackle"), ("LINE", "straight: no change")]) {
        let c: [i8; 8] = match k {
            0 => [40, 72, 94, 108, 116, 121, 124, 126],
            1 => [80, 120, 127, 127, 127, 127, 127, 127],
            2 => [70, 120, 110, 60, 20, 60, 110, 127],
            3 => [0, 40, 40, 80, 80, 110, 110, 127],
            4 => [0, 0, 60, 30, 100, 50, 127, 90],
            _ => [16, 32, 48, 64, 79, 95, 111, 127],
        };
        set_xp(s, id, &|xp| xp[..8].copy_from_slice(&c));
        if own <= 0.0 && k < 5 {
            set_x(s, id, 0, 1.0);
        }
    }
    let ry = ty2 + 16;
    let rv = l.xa[1];
    xtile(px, ui, st, s, l, 1, RX0, ry, RW, 56, &if rv > 0.0 { format!("{:.0} Hz", 30.0 * 15f32.powf(rv)) } else { "OFF".into() }, &mut |px, x, y, w, h| {
        // a highpass curve before the flame
        let fc = 0.05 + rv * 0.5;
        let mut prev = None;
        for xx in 0..w {
            let q = xx as f32 / w as f32;
            let gg = if rv <= 0.0 { 1.0 } else { (q / fc).min(1.0).powf(1.5) };
            let yy = (y + h - 2) as f32 - gg * (h - 6) as f32;
            if let Some(p) = prev {
                px.line((x + xx - 1) as f32, p, (x + xx) as f32, yy, INK);
            }
            prev = Some(yy);
            if q < fc && rv > 0.0 {
                px.shade(x + xx, y + h - 3, 0.7, RED);
            }
        }
    });
    info(px, ry + 60, &[
        "the louder you hit (and the more DRIVE), the further",
        "right you are on the curve. the curve decides what",
        "comes out: round (SP), folded back (FOLD), cut flat",
        "(CLIP) or only on/off (1-BIT). or draw your own.",
        "BITS turn the curve into stairs, RATE holds every",
        "sample. NOISE follows the signal, TONE darkens,",
        "MIX blends the burn with the dry sound",
    ]);

    Story {
        steps: [
            ("HIT", "the louder, the further right".into()),
            ("BEND", "the curve bends it (the mode or yours)".into()),
            ("STAIRS", "BITS and RATE make it digital".into()),
            ("OUT", "NOISE, TONE and MIX".into()),
        ],
        tiles: [1, 3, 3, 4, 4, 4],
        marks: vec![(ax_ as i32 + 6, cy0 + 8, 1), (cx0 + 12, cy0 + 12, 2), (RX0 + RW / 2, sy + 5, 2)],
    }
}

// ------------------------------------------------------------------ PHASE

#[allow(clippy::too_many_arguments)]
fn phase(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, e: &[f32; 6], ab: usize, beat: f64, t: f32) -> Story {
    let id = l.id;
    let mode = l.mode[ab];
    let shape = qidx(l.xa[0], 4);
    let sync = qidx(l.xa[1], PHASE_SYNC.len());
    let rate = 0.03 * 2f64.powf(e[0] as f64 * 8.0);
    // where the sweep is (the page runs its own clock when it is free)
    let (lph, ln) = if sync > 0 {
        let bb = beat.max(0.0) / PHASE_SYNCB[sync];
        (bb.rem_euclid(1.0) as f32, bb.floor() as i64)
    } else {
        let tt = t as f64 * rate;
        (tt.rem_euclid(1.0) as f32, tt.floor() as i64)
    };
    let wave = |ph: f32, n: i64| lfo_shape(shape, ph, n, id as i64);

    // ---- the artwork, top: the spectrum with the notches where they are now
    let (sx, sy, sw, sh) = (AX + 6, AY + 20, AW - 12, 146);
    tm(px, sx as f32, (AY + 8) as f32, "THE NOTCHES · where the copy cancels your sound", F::Tiny, INK, Al::L);
    px.fill(sx, sy, sw, sh, WHITE);
    px.rect(sx, sy, sw, sh, INK);
    let fx = |q: f32| -> f32 { 20.0 * 1000f32.powf(q) };
    for (f, lab) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] {
        let q = (f / 20.0f32).ln() / 1000f32.ln();
        let x = sx + (q * sw as f32) as i32;
        px.vline(x, sy + 1, sy + sh - 2, LGREY);
        tm(px, (x + 2) as f32, (sy + sh - 5) as f32, lab, F::Micro, TXT2, Al::L);
    }
    for ch in 0..2 {
        let ph = lph + ch as f32 * e[4] * 0.5;
        let mut prev = None;
        for xx in 0..sw - 2 {
            let f = fx(xx as f32 / (sw - 2) as f32);
            let m = match mode {
                1 | 3 => {
                    let base = if mode == 1 { 0.0003 * 25f32.powf(e[5]) } else { 0.003 + e[5] * 0.02 };
                    let dep = if mode == 1 { e[1] * 0.95 } else { e[1] * 0.8 };
                    let d = base * (1.0 + dep * wave(ph, ln));
                    (std::f32::consts::PI * f * d).cos().abs()
                }
                2 => {
                    let mut acc = 0.0;
                    for k in 0..3 {
                        let p = (ph + k as f32 / 3.0).fract();
                        let fc = 100.0 * 40f32.powf(e[5]) * 2f32.powf((0.3 + e[1]) * 4.0 * (p - 0.5));
                        let n = 2.0 + 2.0 * (e[2] * 4.0).floor();
                        let phi = 2.0 * (f / fc).atan() * n;
                        let w = (std::f32::consts::PI * p).sin();
                        acc += w * w * (phi / 2.0).cos().abs();
                    }
                    acc / 1.5
                }
                _ => {
                    let fc = 100.0 * 40f32.powf(e[5]) * 2f32.powf(e[1] * 3.0 * wave(ph, ln));
                    let n = 2.0 + 2.0 * (e[2] * 5.0).floor().min(4.0);
                    let phi = 2.0 * (f / fc).atan() * n;
                    (phi / 2.0).cos().abs()
                }
            };
            let m = (m * (1.0 + e[3] * 0.4)).min(1.0);
            let yy = (sy + sh - 10) as f32 - m * (sh - 18) as f32;
            if let Some(p) = prev {
                px.line((sx + xx) as f32, p, (sx + xx + 1) as f32, yy, if ch == 0 { INK } else { RED });
            }
            prev = Some(yy);
            if ch == 0 && m < 0.12 {
                px.vline(sx + xx + 1, sy + 1, sy + sh - 11, LGREY);
            }
        }
        if e[4] < 0.02 {
            break;
        }
    }
    // ---- the artwork, middle: the sweep over time
    let (lx, ly, lw, lh) = (AX + 6, sy + sh + 20, AW - 12, 96);
    let cycles = if sync > 0 { (8.0 / PHASE_SYNCB[sync]).clamp(0.5, 8.0) as f32 } else { 3.0 };
    tm(px, lx as f32, (ly - 7) as f32, if sync > 0 { format!("THE SWEEP · {} · SYNCED, TWO BARS", PHASE_SHAPES[shape]) } else { format!("THE SWEEP · {} · {:.2} Hz", PHASE_SHAPES[shape], rate) }, F::Tiny, INK, Al::L);
    px.fill(lx, ly, lw, lh, WHITE);
    px.rect(lx, ly, lw, lh, INK);
    let lmid = ly + lh / 2;
    px.hline(lx + 1, lx + lw - 2, lmid, LGREY);
    let mut prev = None;
    for xx in 0..lw - 2 {
        let p = xx as f32 / (lw - 2) as f32 * cycles;
        let v = wave(p.fract(), p.floor() as i64);
        let yy = lmid as f32 - v * (lh as f32 / 2.0 - 4.0);
        if let Some(q) = prev {
            px.line((lx + xx) as f32, q, (lx + xx + 1) as f32, yy, INK);
        }
        prev = Some(yy);
    }
    let pos = (if sync > 0 { ((beat.max(0.0) / PHASE_SYNCB[sync]) as f32).rem_euclid(cycles) } else { (t as f64 * rate).rem_euclid(cycles as f64) as f32 }) / cycles;
    let px_ = lx + 1 + (pos * (lw - 2) as f32) as i32;
    let pv = wave((pos * cycles).fract(), (pos * cycles).floor() as i64);
    px.vline(px_, ly + 1, ly + lh - 2, RED);
    px.fill(px_ - 2, (lmid as f32 - pv * (lh as f32 / 2.0 - 4.0)) as i32 - 2, 5, 5, RED);
    let _ = mode == 2;

    // ---- right column: SHAPE and SYNC
    let y0 = AY + 32;
    tm(px, RX0 as f32, (y0 + 4) as f32, "SHAPE OF THE SWEEP", F::Tiny, INK, Al::L);
    let cw = (RW - 9) / 4;
    for k in 0..4usize {
        let x = RX0 + k as i32 * (cw + 3);
        let on = shape == k;
        let r = hit(ui, ("xsh", k), x, y0 + 10, cw, 30);
        px.fill(x, y0 + 10, cw, 30, if on { INK } else if r.hovered() { WHITE } else { CHIP });
        px.rect(x, y0 + 10, cw, 30, if r.hovered() { RED } else { INK });
        let mut prev = None;
        for xx in 0..cw - 8 {
            let p = xx as f32 / (cw - 8) as f32 * 2.0;
            let v = lfo_shape(k, p.fract(), p.floor() as i64, 7);
            let yy = (y0 + 21) as f32 - v * 7.0;
            if let Some(q) = prev {
                px.line((x + 4 + xx) as f32, q, (x + 5 + xx) as f32, yy, if on { WHITE } else { INK });
            }
            prev = Some(yy);
        }
        tm(px, (x + cw / 2) as f32, (y0 + 35) as f32, PHASE_SHAPES[k], F::Micro, if on { WHITE } else { INK }, Al::C);
        if r.hovered() {
            st.help = xtra(l)[0].1.into();
        }
        if r.clicked() {
            set_x(s, id, 0, k as f32 / 3.0);
        }
    }
    let y1 = y0 + 50;
    tm(px, RX0 as f32, (y1 + 4) as f32, "SYNC TO THE BAR", F::Tiny, INK, Al::L);
    let n = PHASE_SYNC.len() as i32;
    let cw2 = (RW - (n - 1) * 2) / n;
    for k in 0..PHASE_SYNC.len() {
        let x = RX0 + k as i32 * (cw2 + 2);
        if btn(px, ui, st, &format!("xsy{k}"), x, y1 + 10, cw2, 12, PHASE_SYNC[k], if sync == k { Sty::ChipRed } else { Sty::Chip }, xtra(l)[1].1).clicked() {
            set_x(s, id, 1, k as f32 / (PHASE_SYNC.len() - 1) as f32);
        }
    }
    let iy = y1 + 30;
    let ih = AY + AH - iy;
    px.fill(RX0, iy, RW, ih, PANEL);
    px.rect(RX0, iy, RW, ih, INK);
    let lines: [&str; 6] = [
        "a copy of your sound is shifted a little:",
        if mode == 1 || mode == 3 { "by a tiny delay (FLANGE, WOBBLE)" } else { "by allpass stages (PHASER, BARBER)" },
        "where copy and sound cancel: a notch",
        "STAGES makes more notches, CENTER moves them",
        "the sweep moves them: RATE, DEPTH, SHAPE, SYNC",
        "FEEDBACK rings, SPREAD splits left (black) / right (red)",
    ];
    for (k, ln) in lines.iter().enumerate() {
        tm(px, (RX0 + 6) as f32, (iy + 8 + k as i32 * 11) as f32, *ln, F::Micro, INK, Al::L);
    }

    Story {
        steps: [
            ("COPY", "your sound and a shifted copy".into()),
            ("NOTCH", "where they cancel: notches".into()),
            ("SWEEP", "the sweep moves them (SHAPE, SYNC)".into()),
            ("RING", "FEEDBACK sharpens, SPREAD splits L/R".into()),
        ],
        tiles: [3, 3, 2, 4, 4, 2],
        marks: vec![(sx + sw - 10, sy + 8, 2), (lx + lw - 10, ly + 8, 3), (RX0 + RW - 8, y0 + 4, 3), (RX0 + RW - 8, y1 + 4, 3)],
    }
}

// ------------------------------------------------------------------ SMEAR

#[allow(clippy::too_many_arguments)]
fn smear(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, e: &[f32; 6], _ab: usize, vis: &Vis, t: f32) -> Story {
    let id = l.id;
    let nb = crate::smear::NB;
    let slope = (e[0] - 0.5) * 2.0;
    let drawn = l.xa[0];
    let ms_per = crate::smear::HOP as f32 / 48.0;
    // a band's delay in frames: TILT (+ a stand-in for SPREAD), blended with yours
    let delay = |b: usize| -> f32 {
        let frac = (b as f32 + 0.5) / 16.0;
        // band centre on the bins, as a fraction of the spectrum
        let k = (nb as f32).powf(frac);
        let fr = k / nb as f32;
        let tilt = if slope > 0.0 { slope * fr } else { -slope * (1.0 - fr) };
        let mut d = 46.0 * tilt + hash(b as i64, 71, l.seed as i64) * e[1] * 40.0;
        if drawn > 0.0 {
            d += (l.xp[b].clamp(0, 46) as f32 - d) * drawn;
        }
        (1.0 + d.round()).clamp(1.0, 63.0)
    };
    let (bx, by, bwd, bh) = (AX + 6, AY + 20, AW - 12, AH - 20 - 34);
    tm(px, bx as f32, (AY + 8) as f32, "THE BANDS · lows at the bottom · bar = how late it comes", F::Tiny, INK, Al::L);
    px.fill(bx, by, bwd, bh, WHITE);
    px.rect(bx, by, bwd, bh, INK);
    let rowh = (bh - 4) / 16;
    let lab_w = 34;
    let (gx, gw) = (bx + lab_w + 4, bwd - lab_w - 8);
    for q in 0..=5 {
        let x = gx + q * gw / 5;
        px.vline(x, by + 1, by + bh - 2, LGREY);
    }
    let area = hit(ui, "xbands", gx, by, gw, bh);
    let labs = hit(ui, "xbfreeze", bx, by, lab_w + 2, bh);
    let band_at = |y: f32| -> Option<usize> {
        let r = ((y - (by + 2) as f32) / rowh as f32).floor() as i32;
        (0..16).contains(&r).then(|| 15 - r as usize)
    };
    if area.dragged() || area.clicked() {
        if let Some(p) = area.interact_pointer_pos() {
            if let Some(b) = band_at(p.y / 2.0) {
                let v = (((p.x / 2.0 - gx as f32) / gw as f32) * 46.0).round().clamp(0.0, 46.0) as i8;
                if l.xp[b] != v {
                    set_xp(s, id, &|xp| xp[b] = v);
                }
                if drawn <= 0.0 {
                    set_x(s, id, 0, 1.0);
                }
            }
        }
    }
    if labs.clicked() {
        if let Some(p) = labs.interact_pointer_pos() {
            if let Some(b) = band_at(p.y / 2.0) {
                set_xp(s, id, &|xp| xp[16 + b] = if xp[16 + b] != 0 { 0 } else { 1 });
            }
        }
    }
    if area.hovered() {
        st.help = "THE BANDS: drag a bar to draw how late that band comes (up to 250 ms). drawing turns DRAWN up".into();
    }
    if labs.hovered() {
        st.help = "click a band's name to freeze it: it hangs forever, the others keep moving".into();
    }
    let live: [f32; 16] = std::array::from_fn(|k| vis.bands.get(k).map(|b| b.load(Ordering::Relaxed)).unwrap_or(0.0));
    for b in 0..16usize {
        let y = by + 2 + (15 - b as i32) * rowh;
        let d = delay(b);
        let len = ((d / 47.0) * gw as f32) as i32;
        let frozen = l.xp[16 + b] != 0;
        let lv = (0.25 + live[b] * 2.0).min(1.0);
        // the band's colour: a dither that gets denser with its energy, and moves
        for xx in 0..len.max(1) {
            for yy in 1..rowh - 1 {
                let shift = (t * 30.0) as i32;
                if bay(gx + xx - shift, y + yy) < lv * (1.0 - xx as f32 / (len as f32 + 20.0) * 0.6) {
                    px.set(gx + xx, y + yy, if frozen { RED } else { INK });
                }
            }
        }
        if drawn > 0.0 {
            let dx = gx + (l.xp[b].clamp(0, 46) as f32 / 47.0 * gw as f32) as i32;
            px.fill(dx - 1, y, 3, rowh, RED);
        }
        let hz = 48000.0 / 1024.0 * (nb as f32).powf((b as f32 + 0.5) / 16.0);
        let lab = if hz >= 1000.0 { format!("{:.1}k", hz / 1000.0) } else { format!("{hz:.0}") };
        px.fill(bx + 2, y + 1, lab_w, rowh - 2, if frozen { RED } else { CHIP });
        tm(px, (bx + 4) as f32, (y + rowh / 2) as f32, if frozen { format!("❄ {lab}") } else { lab }, F::Micro, if frozen { WHITE } else { INK }, Al::L);
    }
    for q in 0..=5 {
        tm(px, (gx + q * gw / 5) as f32, (by + bh + 5) as f32, format!("{:.0}ms", q as f32 * 47.0 / 5.0 * ms_per), F::Micro, TXT2, Al::C);
    }
    tm(px, bx as f32, (by + bh + 14) as f32, "red marks = your drawn delays · click a name: freeze that band", F::Micro, TXT2, Al::L);

    // ---- right column
    let sy = AY + 32;
    xslider(px, ui, st, s, l, 0, sy, "TILT + SPREAD", "YOUR BANDS");
    let ty2 = sy + 26;
    if let Some(k) = tools(px, ui, st, ty2, &[("FLAT", "every band the same"), ("LOWS LATE", "the lows come last"), ("HIGHS LATE", "the highs come last"), ("V", "middle first, the edges late"), ("DICE", "roll the delays"), ("UNFREEZE", "no band frozen")]) {
        let mut p = l.xp;
        match k {
            0 => p[..16].iter_mut().for_each(|v| *v = 12),
            1 => (0..16).for_each(|b| p[b] = (46 - b * 3) as i8),
            2 => (0..16).for_each(|b| p[b] = (b * 3) as i8),
            3 => (0..16).for_each(|b| p[b] = ((b as i32 - 8).abs() * 5).min(46) as i8),
            4 => {
                let mut r = s.next_seed();
                p[..16].iter_mut().for_each(|v| *v = (r.f() * 46.0) as i8);
            }
            _ => p[16..].iter_mut().for_each(|v| *v = 0),
        }
        set_xp(s, id, &|xp| *xp = p);
        if k < 5 && drawn <= 0.0 {
            set_x(s, id, 0, 1.0);
        }
    }
    let iy = ty2 + 18;
    let ih = AY + AH - iy;
    px.fill(RX0, iy, RW, ih, PANEL);
    px.rect(RX0, iy, RW, ih, INK);
    let lines = [
        "the sound is split into frequency bands (BINS: coarse or fine)",
        "every band waits its own time before it comes out:",
        "TILT makes the lows or the highs late, SPREAD scatters,",
        "or draw each band yourself on the left",
        "",
        "a frozen band hangs forever (FREEZE: by chance,",
        "or click a band's name to freeze just that one)",
        "",
        "FEEDBACK sends the late bands round again,",
        "SHIFT slides them up or down the spectrum",
    ];
    for (k, ln) in lines.iter().enumerate() {
        tm(px, (RX0 + 6) as f32, (iy + 8 + k as i32 * 11) as f32, *ln, F::Micro, INK, Al::L);
    }

    Story {
        steps: [
            ("SPLIT", "the sound is split into bands".into()),
            ("WAIT", "each band waits its own time".into()),
            ("FREEZE", "frozen bands hang (click a name)".into()),
            ("AGAIN", "FEEDBACK repeats, SHIFT slides".into()),
        ],
        tiles: [2, 2, 3, 4, 1, 4],
        marks: vec![(gx + 8, by + bh - 8, 1), (gx + gw - 8, by + 6, 2), (bx + lab_w - 2, by + bh - 8, 3), (RX0 + RW / 2, sy + 5, 2)],
    }
}

// ------------------------------------------------------------------ CLASSIC DISC

#[allow(clippy::too_many_arguments)]
fn classic(px: &mut Px, ui: &egui::Ui, st: &mut Ui, s: &mut State, l: &Layer, e: &[f32; 6], ab: usize, vis: &Vis, beat: f64, t: f32) -> Story {
    let id = l.id;
    let mode = l.mode[ab].min(3);
    let tempo = vis.tempo.load(Ordering::Relaxed).max(20.0);
    let time_b = if l.sync { DIVB[div_idx(e[0])] as f32 } else { free_ms(e[0]) / 1000.0 * tempo / 60.0 };
    // ---- the disc with its one laser
    let (dx, dy, dw, dh) = (AX + 4, AY + 16, AW - 8, 186);
    let (cx, cy) = (dx + dw / 2, dy + dh / 2);
    let rr = 84;
    tm(px, (AX + 6) as f32, (AY + 8) as f32, format!("THE DISC · {} · ONE LASER", OLD_DISC_MODES[mode as usize]), F::Tiny, INK, Al::L);
    {
        let mut b = Sub::new(px, dx, dy, dw, dh);
        let lrot = st.rot.get(&id).copied().unwrap_or(0.0);
        view::disc(&mut b, dw / 2, dh / 2, rr, rr, 0, l, mode_name(l, ab), lrot, e, t, INK, false, true);
    }
    // the laser sits further out the longer TIME is
    let lr_ = 28.0 + (e[0].clamp(0.0, 1.0)) * (rr as f32 - 34.0);
    let a = -std::f32::consts::FRAC_PI_2 + 0.6;
    let (lx, ly) = (cx as f32 + lr_ * a.cos(), cy as f32 + lr_ * a.sin());
    tm(px, (dx + dw - 4) as f32, (dy + 6) as f32, format!("THE LASER READS {} LATER", super::time_label(l, e[0])), F::Tiny, RED, Al::R);

    // ---- the echoes: what one hit becomes, left and right
    let (gx, gy, gw, gh) = (AX + 6, dy + dh + 18, AW - 12, AH - dh - 16 - 18 - 6);
    tm(px, gx as f32, (gy - 6) as f32, "ECHOES · what one hit becomes over two bars · L above, R below", F::Tiny, INK, Al::L);
    px.fill(gx, gy, gw, gh, WHITE);
    px.rect(gx, gy, gw, gh, INK);
    for bt in 1..8 {
        let x = gx + (bt as f32 / 8.0 * gw as f32) as i32;
        px.vline(x, gy + 1, gy + gh - 2, if bt == 4 { GREY } else { LGREY });
    }
    let lmid = gy + gh / 2;
    px.hline(gx + 1, gx + gw - 2, lmid, LGREY);
    let fb = e[1] * 1.05;
    let mut cross = e[4] * 0.5;
    cross += (1.0 - cross) * l.xa[2];
    let sp = 1.0 + e[4] * 0.5;
    let mut lv = [1.0f32, 0.0f32];
    let mut lvr = [0.0f32, 1.0f32];
    let _ = (&mut lvr, beat);
    // a hit on the left: each repeat feeds back with the cross mix
    for n in 1..40 {
        for ch in 0..2usize {
            let tb = time_b * if ch == 1 { sp } else { 1.0 } * n as f32;
            if tb > 8.0 {
                continue;
            }
            let v = lv[ch].min(1.0);
            if v > 0.02 {
                let x = gx + (tb / 8.0 * gw as f32) as i32;
                let hh = ((gh / 2 - 3) as f32 * v.sqrt()).round().max(1.0) as i32;
                let c = if n > 1 || ch == 1 { RED } else { INK };
                if ch == 0 {
                    px.fill(x - 1, lmid - hh, 3, hh, c);
                } else {
                    px.fill(x - 1, lmid + 1, 3, hh, c);
                }
            }
        }
        let nl = (lv[0] * (1.0 - cross) + lv[1] * cross) * fb;
        let nr = (lv[1] * (1.0 - cross) + lv[0] * cross) * fb;
        lv = [nl * (0.98 - e[3] * 0.1), nr * (0.98 - e[3] * 0.1)];
    }
    px.fill(gx + 1, lmid - gh / 2 + 3, 2, gh / 2 - 3, INK);

    // ---- right column: three extras
    let mut y = AY + 32;
    let h = 54;
    let g = l.xa[0];
    let gt = if g > 0.0 { format!("{:.0} ms", 5.0 * 400f32.powf(g)) } else { ["60 ms", "JUMP", "160 ms", "800 ms"][mode as usize].to_string() };
    xtile(px, ui, st, s, l, 0, RX0, y, RW, h, &gt, &mut |px, x, yy, w, hh| {
        // a jump to a new time: the glide as a curve
        let tau = if g > 0.0 { 0.005 * 400f32.powf(g) } else { [0.06, 0.0, 0.16, 0.8][mode as usize] };
        let mut prev = None;
        for xx in 0..w {
            let ts = xx as f32 / w as f32 * 2.0;
            let v = if tau <= 0.0 { 1.0 } else { 1.0 - (-ts / tau).exp() };
            let py = (yy + hh - 3) as f32 - v * (hh - 6) as f32;
            if let Some(p) = prev {
                px.line((x + xx - 1) as f32, p, (x + xx) as f32, py, INK);
            }
            prev = Some(py);
        }
        tm(px, (x + w - 2) as f32, (yy + hh - 4) as f32, "2 s", F::Micro, TXT2, Al::R);
    });
    y += h + 4;
    let gr = l.xa[1];
    xtile(px, ui, st, s, l, 1, RX0, y, RW, h, &format!("{:.0} BIT · {:.1}k", 9.0 - 7.0 * gr + 1.0, 16.0 * (1.0 - 0.85 * gr)), &mut |px, x, yy, w, hh| {
        let steps = 2f32.powf(4.0 - 3.0 * gr).max(2.0);
        let hold = (2.0 + gr * 10.0) as i32;
        let mid = yy + hh / 2;
        let mut last = 0;
        for xx in 0..w {
            if xx % hold == 0 {
                let v = (TAU * xx as f32 / w as f32 * 2.0).sin();
                last = ((v * steps).round() / steps * (hh as f32 / 2.0 - 3.0)) as i32;
            }
            px.set(x + xx, mid - last, if mode == 1 { INK } else { GREY });
        }
        if mode != 1 {
            tm(px, (x + w / 2) as f32, mid as f32, "only in DIGI", F::Micro, TXT2, Al::C);
        }
    });
    y += h + 4;
    let pg = l.xa[2];
    xtile(px, ui, st, s, l, 2, RX0, y, RW, h, &pct(pg), &mut |px, x, yy, w, hh| {
        // echoes jumping between the two sides
        for n in 0..8 {
            let xx = x + 4 + n * (w - 8) / 8;
            let side = if pg > 0.5 { n % 2 } else { 0 };
            let a = 1.0 - n as f32 * 0.1;
            let y0 = if side == 0 { yy + 2 } else { yy + hh / 2 + 1 };
            px.fill(xx, y0, 4, ((hh / 2 - 4) as f32 * a) as i32, if side == 1 { RED } else { INK });
        }
        tm(px, (x + 1) as f32, (yy + 5) as f32, "L", F::Micro, TXT2, Al::L);
        tm(px, (x + 1) as f32, (yy + hh / 2 + 4) as f32, "R", F::Micro, TXT2, Al::L);
    });
    y += h + 4;
    let ih = AY + AH - y;
    px.fill(RX0, y, RW, ih, PANEL);
    px.rect(RX0, y, RW, ih, INK);
    let lines = [
        "CLEAN glides a little, DIGI jumps, DIRTY drags like tape,",
        "SEEK slides the pitch. GLIDE sets your own speed",
        "SPIRAL (three lasers) is on the layer's band in the main view",
    ];
    for (k, ln) in lines.iter().enumerate() {
        tm(px, (RX0 + 6) as f32, (y + 8 + k as i32 * 11) as f32, *ln, F::Micro, INK, Al::L);
    }

    Story {
        steps: [
            ("WRITE", "your sound is written on the disc".into()),
            ("READ", format!("{} later the laser reads it: an echo", super::time_label(l, e[0]))),
            ("AGAIN", "FEEDBACK writes the echo again".into()),
            ("COLOUR", "WOBBLE, WEAR, SPREAD, PING colour it".into()),
        ],
        tiles: [2, 3, 4, 4, 4, 3],
        marks: vec![(cx - rr - 12, cy - rr + 14, 1), (lx as i32 + 8, ly as i32 + 6, 2), (gx + 6, gy + 6, 3), (RX0 + RW - 8, y - h - 2, 4)],
    }
}
