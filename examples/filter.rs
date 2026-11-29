//! 0.3 sound examples for the FILTER: cargo run --release --example filter -- out_dir [name filter]
//! A sparse phrase (pluck chord, snare, three notes) so the echoes can be heard.
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{apply_disc, DiscP, FiltP, LType, Snap, State, DISC_PRESETS, PRESETS};
use std::f32::consts::TAU;
use std::io::Write;

fn write_wav(path: &str, sr: u32, data: &[[f32; 2]]) {
    let mut f = std::fs::File::create(path).unwrap();
    let n = data.len() as u32 * 4;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + n).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&sr.to_le_bytes()).unwrap();
    f.write_all(&(sr * 4).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&n.to_le_bytes()).unwrap();
    for s in data {
        for c in s {
            f.write_all(&((c.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).unwrap();
        }
    }
}

fn pluck(f0: f32, t: f32) -> f32 {
    if t < 0.0 || t > 2.0 {
        return 0.0;
    }
    let mut v = 0.0;
    for h in 1..9 {
        let hf = h as f32;
        v += (TAU * f0 * hf * t).sin() * (-t * (2.5 + hf * 1.6)).exp() / hf;
    }
    v * (1.0 - (-t * 400.0).exp())
}

fn snare(t: f32, n: f32) -> f32 {
    if !(0.0..0.35).contains(&t) {
        return 0.0;
    }
    (n * 0.55 + (TAU * 185.0 * t).sin() * 0.35) * (-t * 16.0).exp()
}

/// bar 1: chord + snare, bar 3: three notes, bars 2 and 4 empty (twice)
fn phrase(beat: f64, spb: f64) -> [f32; 2] {
    let b = beat.rem_euclid(16.0);
    let sec = |at: f64| ((b - at) * spb / 48000.0) as f32;
    let mut s = 0.0;
    for f in [146.8f32, 220.0, 293.7, 370.0] {
        s += pluck(f, sec(0.0)) * 0.16;
    }
    let n = dvd_layer::state::hash((beat * 9600.0) as i64, 1, 2) * 2.0 - 1.0;
    s += snare(sec(1.0), n) * 0.5;
    for (at, f) in [(8.0, 440.0f32), (8.5, 554.4), (9.5, 659.3)] {
        s += pluck(f, sec(at)) * 0.3;
    }
    s += snare(sec(11.0), n) * 0.4;
    [s, s]
}


/// `ff`: the FILTER FREQ over the 0..1 of the render
fn run(out: &str, name: &str, st: &State, bars: usize, drums: bool, ff: &dyn Fn(f32) -> f32) {
    let sr = 48000.0f32;
    let bpm = 100.0;
    let spb = sr as f64 * 60.0 / bpm;
    let len = (spb * 4.0 * bars as f64) as usize;
    let mut snap = Snap::default();
    snap.copy_from(st);
    let mut e = Engine::new(sr);
    e.load(&snap);
    let mut o = Vec::with_capacity(len);
    let (mut pk, mut sq, mut bad) = (0.0f32, 0.0f64, 0);
    for i in 0..len {
        let beat = i as f64 / spb;
        let x = if drums { dvd_layer::demo_beat(beat, bpm, sr) } else { phrase(beat, spb) };
        let f = Frame { beat, spb, depth: 0.35, resp_b: false, fill_hold: false, mx: 0.5, my: 0.5, ff: ff(i as f32 / len as f32) };
        let y = e.tick(x, &f, beat);
        if !y[0].is_finite() || !y[1].is_finite() {
            bad += 1;
        }
        pk = pk.max(y[0].abs()).max(y[1].abs());
        sq += (y[0] * y[0]) as f64;
        o.push(y);
    }
    write_wav(&format!("{out}/{name}.wav"), sr as u32, &o);
    println!("{name:28} peak {pk:5.2} rms {:5.3} nan {bad}", (sq / len as f64).sqrt());
}

fn layers(name: &str) -> State {
    let mut s = State::default();
    s.build_preset(PRESETS.iter().position(|p| p.name == name).unwrap());
    s
}

fn disc_state(dp: &DiscP) -> State {
    let mut s = layers("DISC ECHO");
    let l = s.layers.iter_mut().find(|l| l.ty == LType::Disc).unwrap();
    apply_disc(l, dp);
    s
}

fn with_filter(mut s: State, pos: u8, mode: u8, p: [f32; 6]) -> State {
    s.filt = FiltP { on: true, pos, mode, p };
    s
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "renders".into());
    std::fs::create_dir_all(&out).unwrap();
    let only = std::env::args().nth(2);
    let dp = |n: &str| DISC_PRESETS.iter().find(|p| p.0 == n).unwrap().1;
    let mut k = 0;
    let mut go = |name: &str, st: &State, drums: bool, ff: &dyn Fn(f32) -> f32| {
        k += 1;
        let nm = format!("{k:02}-{name}");
        if only.as_deref().map(|o| nm.contains(o)).unwrap_or(true) {
            run(&out, &nm, st, 8, drums, ff);
        }
    };
    let tape = disc_state(&dp("CD-R TAPE"));
    let dub = disc_state(&dp("DUB SPACE"));
    go("disc-no-filter", &tape, false, &|_| 0.5);
    go("dub-no-filter", &dub, false, &|_| 0.5);
    let mut howl = dp("CD-R TAPE");
    howl.turns = 0.96;
    go("feedback-howl", &disc_state(&howl), false, &|_| 0.5);
    let mut howl2 = dp("DUB SPACE");
    howl2.turns = 1.0;
    go("feedback-howl-loop-ladder", &with_filter(disc_state(&howl2), 1, 5, [0.0, 0.6, 0.1, 0.2, 0.3, 1.0]), false, &|t| 0.3 + 0.5 * t);
    // LOOP: every echo goes through the filter again
    go("loop-ladder-sings", &with_filter(tape.clone(), 1, 5, [0.0, 0.82, 0.1, 0.1, 0.3, 1.0]), false, &|_| 0.52);
    go("loop-hp-thins-out", &with_filter(tape.clone(), 1, 4, [0.0, 0.35, 0.0, 0.0, 0.1, 1.0]), false, &|_| 0.42);
    go("loop-vowel-talks", &with_filter(dub.clone(), 1, 6, [0.0, 0.7, 0.4, 0.5, 0.2, 0.9]), false, &|t| 0.15 + 0.7 * t);
    go("loop-comb-metal", &with_filter(tape.clone(), 1, 2, [0.0, 0.75, 0.0, 0.2, 0.1, 0.8]), false, &|_| 0.55);
    // PRE and POST with a sweep, on drums
    go("pre-ladder-sweep", &with_filter(tape.clone(), 0, 5, [0.0, 0.7, 0.0, 0.0, 0.4, 1.0]), true, &|t| 0.2 + 0.7 * t);
    go("post-ladder-sweep", &with_filter(tape.clone(), 2, 5, [0.0, 0.7, 0.0, 0.0, 0.4, 1.0]), true, &|t| 0.2 + 0.7 * t);
    go("post-morph-drums", &with_filter(dub.clone(), 2, 7, [0.0, 0.6, 0.8, 0.3, 0.2, 1.0]), true, &|_| 0.55);
    // the FILTER laser: every turn one step further
    let mut dark = dp("CD-R TAPE");
    dark.las[1].kind = 6;
    dark.las[1].amt = 0.12;
    dark.las[1].lvl = 0.85;
    dark.turns = 0.7;
    go("laser-filter-darker", &disc_state(&dark), false, &|_| 0.5);
    let mut thin = dark;
    thin.las[1].amt = 0.9;
    go("laser-filter-thinner", &disc_state(&thin), false, &|_| 0.5);
    // PIT layer with the new modes
    for (m, n) in [(4u8, "hp"), (5, "ladder"), (6, "vowel"), (7, "morph")] {
        let mut s = layers("WARM COLOR");
        for l in s.layers.iter_mut().filter(|l| l.ty == LType::Pit) {
            l.mode = [m, m];
            l.p[0] = [0.45, 0.75, 0.6, 0.4, 0.3, 1.0];
            l.p[1] = l.p[0];
        }
        go(&format!("pit-{n}"), &s, true, &|_| 0.5);
    }
}
