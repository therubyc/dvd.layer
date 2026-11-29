//! Preview 3 sound examples: cargo run --release --example demos3 -- out_dir
//! interference ops, routes, DEPTH cracks, morph loop. 4 bars each at 120 BPM.
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{Link, State, Snap, PRESETS};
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

fn preset(name: &str) -> State {
    let mut s = State::default();
    s.build_preset(PRESETS.iter().position(|p| p.name == name).unwrap());
    s
}

fn run(out: &str, name: &str, st: &State, bars: usize, depth: f32, morph: bool) {
    let sr = 48000.0f32;
    let spb = sr as f64 * 0.5;
    let len = (spb * 4.0 * bars as f64) as usize;
    let mut snap = Snap::default();
    snap.copy_from(st);
    let mut e = Engine::new(sr);
    e.load(&snap);
    let mut o = Vec::with_capacity(len);
    let (mut pk, mut sq, mut bad) = (0.0f32, 0.0f64, 0);
    for i in 0..len {
        let beat = i as f64 / spb;
        let x = dvd_layer::demo_beat(beat, 120.0, sr);
        let _ = morph;
        let f = Frame { beat, spb, depth, resp_b: false, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.5 };
        let y = e.tick(x, &f, beat);
        if !y[0].is_finite() {
            bad += 1;
        }
        pk = pk.max(y[0].abs()).max(y[1].abs());
        sq += (y[0] * y[0]) as f64;
        o.push(y);
    }
    write_wav(&format!("{out}/{name}.wav"), sr as u32, &o);
    println!("{name:28} peak {pk:5.2} rms {:5.3} nan {bad}", (sq / len as f64).sqrt());
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or("demos3".into());
    std::fs::create_dir_all(&out).unwrap();
    // 1. interference: the same two discs, the same link, five operations
    for (op, n) in [(0u8, "follow"), (1, "ring"), (2, "duck"), (3, "bits"), (4, "bend"), (5, "vocode"), (6, "catch")] {
        // a dotted echo in stack 1 plays a phaser in stack 2, wired in series: you hear the whole result
        let mut s = preset("DISC ECHO");
        s.fill_every = 0;
        s.layers.clear();
        s.links.clear();
        let a = s.mk(dvd_layer::state::LType::Disc, 0, Some(&[0.7, 0.55, 0.1, 0.05, 0.3, 0.6]), 0).unwrap();
        let b = s.mk(dvd_layer::state::LType::Phase, 1, Some(&[0.3, 0.5, 0.4, 0.3, 0.4, 0.5]), 0).unwrap();
        for l in s.layers.iter_mut() {
            l.mods = Default::default();
            l.p[1] = l.p[0];
        }
        s.links = vec![Link { src: a, op, dst: b, pi: 1, amt: 0.9 }];
        s.route = 1;
        run(&out, &format!("1-interference-{n}"), &s, 4, 0.6, false);
    }
    // 2. routes: GLASS ECHO wired five ways
    for (r, n) in ["parallel", "serial", "ring", "bands", "switch"].iter().enumerate() {
        let mut s = preset("GLASS ECHO");
        s.fill_every = 0;
        s.route = r as u8;
        run(&out, &format!("2-route-{n}"), &s, 4, 0.55, false);
    }
    // 3. DEPTH: whole, cracking, broken
    for (d, n) in [(0.55f32, "55-whole"), (0.85, "85-cracking"), (1.0, "100-broken")] {
        let mut s = preset("DIRTY DOTTED");
        s.fill_every = 0;
        run(&out, &format!("3-depth-{n}"), &s, 4, d, false);
    }
    // 4. morph: the pad runs a circle, then a figure eight, through all four corners
    for (k, n) in [(0u8, "circle"), (1, "eight"), (3, "walk")] {
        let mut s = preset("PIT CHOIR");
        s.fill_every = 0;
        s.morph.shape(k, 4, 7);
        run(&out, &format!("4-morph-{n}"), &s, 4, 0.55, true);
    }
}
