//! null test: OLD=1 writes state json + output; else reads json and compares
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{Snap, State, PRESETS};
use std::io::Write;
fn render(s: &State) -> Vec<f32> {
    let mut snap = Snap::default();
    snap.copy_from(s);
    let sr = 48000.0;
    let mut e = Engine::new(sr);
    e.load(&snap);
    let spb = 24000.0f64;
    let n = (spb * 16.0) as usize;
    let mut v = Vec::with_capacity(n * 2);
    for i in 0..n {
        let beat = i as f64 / spb;
        let x = dvd_layer::demo_beat(beat, 120.0, sr);
        let f = Frame { beat, spb, depth: std::env::var("DEPTH").ok().and_then(|v| v.parse().ok()).unwrap_or(0.55), resp_b: std::env::var("RB").is_ok(), fill_hold: std::env::var("FILL").is_ok(), mx: std::env::var("MX").ok().and_then(|v| v.parse().ok()).unwrap_or(0.3), my: std::env::var("MY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.7), ff: 0.5 };
        let y = e.tick(x, &f, beat);
        v.push(y[0]); v.push(y[1]);
    }
    v
}
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let old = std::env::var("OLD").is_ok();
    for i in 0..16 {
        let jp = format!("{dir}/{i}.json");
        let bp = format!("{dir}/{i}.raw");
        if old {
            let mut s = State::default();
            s.build_preset(i);
            // tweak knobs so not only defaults are tested
            for l in s.layers.iter_mut() { for ab in 0..2 { for k in 0..6 { l.p[ab][k] = (l.p[ab][k] * 0.7 + 0.15 * ((k + i) % 3) as f32).clamp(0.0, 1.0); } } }
            std::fs::write(&jp, serde_json::to_string(&s).unwrap()).unwrap();
            let v = render(&s);
            let mut f = std::fs::File::create(&bp).unwrap();
            for x in v { f.write_all(&x.to_le_bytes()).unwrap(); }
            println!("{i} {} written", PRESETS[i].name);
        } else {
            let mut s: State = serde_json::from_str(&std::fs::read_to_string(&jp).unwrap()).unwrap();
            s.sanitize();
            let v = render(&s);
            let b = std::fs::read(&bp).unwrap();
            let mut md = 0f32; let mut rms = 0f64; let mut dr = 0f64;
            for (k, c) in b.chunks(4).enumerate() { let o = f32::from_le_bytes(c.try_into().unwrap()); md = md.max((o - v[k]).abs()); rms += (o as f64).powi(2); dr += ((o - v[k]) as f64).powi(2); }
            println!("{i} {:<16} max diff {:.2e}  (rms {:.3}, diff rms {:.4})", PRESETS[i].name, md, (rms / v.len() as f64).sqrt(), (dr / v.len() as f64).sqrt());
        }
    }
}
