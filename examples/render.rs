//! Offline render: cargo run --release --example render -- out_dir [in.wav]
//! Plays every factory preset over a loop (the built-in demo beat or a wav)
//! for 8 bars at 120 BPM, A for 4 bars and B for 4 bars, with the fills on.
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{Snap, State, PRESETS};
use std::io::{Read, Write};

fn read_wav(path: &str) -> Vec<[f32; 2]> {
    let mut b = Vec::new();
    std::fs::File::open(path).unwrap().read_to_end(&mut b).unwrap();
    let mut i = 12;
    let mut ch = 2usize;
    let mut out = Vec::new();
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let n = u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
        let d = &b[i + 8..(i + 8 + n).min(b.len())];
        if id == b"fmt " {
            ch = u16::from_le_bytes([d[2], d[3]]) as usize;
        } else if id == b"data" {
            for f in d.chunks_exact(2 * ch) {
                let l = i16::from_le_bytes([f[0], f[1]]) as f32 / 32768.0;
                let r = if ch > 1 { i16::from_le_bytes([f[2], f[3]]) as f32 / 32768.0 } else { l };
                out.push([l, r]);
            }
        }
        i += 8 + n + (n & 1);
    }
    out
}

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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or("renders".into());
    std::fs::create_dir_all(&out).unwrap();
    let sr = 48000.0f32;
    let tempo = 120.0f64;
    let spb = sr as f64 * 60.0 / tempo;
    let bars = 8;
    let len = (spb * 4.0 * bars as f64) as usize;
    let input: Vec<[f32; 2]> = match args.get(2) {
        Some(p) => {
            let w = read_wav(p);
            (0..len).map(|i| w[i % w.len()]).collect()
        }
        None => (0..len).map(|i| dvd_layer::demo_beat(i as f64 / spb, tempo, sr)).collect(),
    };
    write_wav(&format!("{out}/input.wav"), sr as u32, &input);
    for (pi, pr) in PRESETS.iter().enumerate() {
        let mut st = State::default();
        st.build_preset(pi);
        let mut snap = Snap::default();
        snap.copy_from(&st);
        let mut e = Engine::new(sr);
        e.load(&snap);
        let t0 = std::time::Instant::now();
        let mut o = Vec::with_capacity(len);
        let (mut pk, mut sq) = (0.0f32, 0.0f64);
        for (i, x) in input.iter().enumerate() {
            let beat = i as f64 / spb;
            let f = Frame { beat, spb, depth: 0.55, resp_b: beat >= 16.0, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.5 };
            let y = e.tick(*x, &f, beat);
            pk = pk.max(y[0].abs()).max(y[1].abs());
            sq += (y[0] * y[0]) as f64;
            o.push(y);
        }
        let dt = t0.elapsed().as_secs_f64();
        let rms = (sq / len as f64).sqrt();
        let name = pr.name.to_lowercase().replace([' ', '-'], "_");
        write_wav(&format!("{out}/{:02}_{name}.wav", pi), sr as u32, &o);
        println!("{:16} peak {:5.2} rms {:5.3}  {:4.1}x realtime  {} layers", pr.name, pk, rms, (len as f64 / sr as f64) / dt, st.layers.len());
    }
}
