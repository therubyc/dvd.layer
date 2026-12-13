//! 0.5.1: every preset renders clean, LAYER MIX works, RES is tamer
//! cargo run --release --example presets  (DVD_WAV=dir writes one wav per new preset)
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{LType, Snap, State, PRESETS};

fn render(s: &State, beats: f64) -> (Vec<f32>, f32, f32) {
    let mut snap = Snap::default();
    snap.copy_from(s);
    let sr = 48000.0;
    let mut e = Engine::new(sr);
    e.load(&snap);
    let spb = 24000.0f64;
    let n = (spb * beats) as usize;
    let mut v = Vec::with_capacity(n * 2);
    let (mut pk, mut sq) = (0f32, 0f64);
    for i in 0..n {
        let beat = i as f64 / spb;
        let x = dvd_layer::demo_beat(beat, 120.0, sr);
        let f = Frame { beat, spb, depth: 0.55, resp_b: false, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.5 };
        let y = e.tick(x, &f, beat);
        assert!(y[0].is_finite() && y[1].is_finite());
        pk = pk.max(y[0].abs()).max(y[1].abs());
        sq += (y[0] * y[0] + y[1] * y[1]) as f64;
        v.push(y[0]);
        v.push(y[1]);
    }
    (v, pk, (sq / (2 * n) as f64).sqrt() as f32)
}

fn wav(path: &str, v: &[f32]) {
    let mut b = Vec::new();
    let n = v.len() as u32 * 2;
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&48000u32.to_le_bytes());
    b.extend_from_slice(&(48000u32 * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&n.to_le_bytes());
    for x in v {
        b.extend_from_slice(&((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, b).unwrap();
}

fn main() {
    let out = std::env::var("DVD_WAV").ok();
    for (i, p) in PRESETS.iter().enumerate() {
        let mut s = State::default();
        s.build_preset(i);
        let (v, pk, rms) = render(&s, 16.0);
        println!("{i:>2} {:<16} peak {pk:.2} rms {rms:.3}", p.name);
        assert!(pk < 3.0, "too loud");
        assert!(rms > 0.01, "silent");
        if let (Some(d), true) = (&out, i >= 29) {
            wav(&format!("{d}/{i:02}-{}.wav", p.name.to_lowercase().replace(' ', "-")), &v);
        }
    }
    // LAYER MIX 0 = the layer is out of the way
    let mut s = State::default();
    let dry = render(&s, 4.0).0;
    let _ = dry;
    let pi = PRESETS.iter().position(|p| p.name == "FOLD DRIVE").unwrap();
    s.build_preset(pi);
    let full = render(&s, 4.0);
    for l in s.layers.iter_mut() {
        l.mix = 0.0;
    }
    let zero = render(&s, 4.0);
    let mut s0 = State::default();
    s0.build_preset(pi);
    s0.layers.clear();
    let clean = render(&s0, 4.0);
    let d = zero.0.iter().zip(&clean.0).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
    println!("LAYER MIX: full rms {:.3}, mix 0 vs no layer: max diff {d:.6}", full.2);
    assert!(d < 1e-3);
    // RES: old curve (0.1.3 project) vs new
    let pi = PRESETS.iter().position(|p| p.name == "WARM COLOR").unwrap();
    for mode in [0u8, 1, 2, 4, 5, 6, 7] {
        let mut s = State::default();
        s.build_preset(pi);
        for l in s.layers.iter_mut().filter(|l| l.ty == LType::Pit) {
            l.mode = [mode, mode];
            l.p[0][0] = 0.45;
            l.p[0][1] = 1.0;
            l.p[0][5] = 1.0;
            l.mods = Default::default();
        }
        let new = render(&s, 8.0);
        s.nocrack = true;
        let old = render(&s, 8.0);
        println!("PIT mode {mode} RES 100: old peak {:.2} rms {:.3} -> new peak {:.2} rms {:.3}", old.1, old.2, new.1, new.2);
    }
    println!("ok");
}
