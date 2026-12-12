//! feedback stress test: does anything run away? beat plays 8 bars, then 4 bars silence.
//! prints in-rms, out-rms, the loudest bar vs the input, the tail at the very end.
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{LType, Snap, State, PRESETS};
const SR: f32 = 48000.0;
fn run(st: &State) -> (f32, f32, f32, f32, f32) {
    run_to(st, None)
}
fn run_to(st: &State, wav: Option<&str>) -> (f32, f32, f32, f32, f32) {
    let mut buf: Vec<f32> = Vec::new();
    let mut s = Snap::default();
    s.copy_from(st);
    let mut e = Engine::new(SR);
    e.load(&s);
    let spb = SR as f64 * 0.5;
    let bars = 12;
    let n = (spb * 4.0 * bars as f64) as usize;
    let mut bar_in = vec![0f64; bars];
    let mut bar_out = vec![0f64; bars];
    let mut pk = 0f32;
    let depth = std::env::var("DEPTH").ok().and_then(|v| v.parse().ok()).unwrap_or(0.55);
    for i in 0..n {
        let beat = i as f64 / spb;
        let b = (beat / 4.0) as usize;
        let x = if b < 8 { dvd_layer::demo_beat(beat, 120.0, SR) } else { [0.0; 2] };
        let y = e.tick(x, &Frame { beat, spb, depth, resp_b: false, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.5 }, beat);
        let y0 = if y[0].is_finite() { y[0] } else { 9.0 };
        pk = pk.max(y0.abs());
        if wav.is_some() { buf.push(y[0].clamp(-1.0, 1.0)); buf.push(y[1].clamp(-1.0, 1.0)); }
        bar_in[b] += (x[0] * x[0]) as f64;
        bar_out[b] += (y0 * y0) as f64;
    }
    if let Some(path) = wav {
        let mut b: Vec<u8> = Vec::new();
        let n = (buf.len() * 2) as u32;
        b.extend_from_slice(b"RIFF"); b.extend_from_slice(&(36 + n).to_le_bytes()); b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes()); b.extend_from_slice(&1u16.to_le_bytes()); b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&48000u32.to_le_bytes()); b.extend_from_slice(&(48000u32 * 4).to_le_bytes()); b.extend_from_slice(&4u16.to_le_bytes()); b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data"); b.extend_from_slice(&n.to_le_bytes());
        for v in buf { b.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes()); }
        std::fs::write(path, b).unwrap();
    }
    let per = spb * 4.0;
    let r = |v: f64| ((v / per).sqrt()) as f32;
    let rin = r(bar_in[2..8].iter().sum::<f64>() / 6.0);
    let rout = r(bar_out[2..8].iter().sum::<f64>() / 6.0);
    let loud = (0..8).map(|b| r(bar_out[b])).fold(0.0, f32::max);
    let tail = r(bar_out[11]);
    (rin, rout, loud / rin.max(1e-6), tail, pk)
}
fn flag(o: (f32, f32, f32, f32, f32)) -> &'static str {
    if o.2 > 2.5 || o.3 > 0.08 || o.4 > 0.95 { "  <<< RUNAWAY" } else if o.2 > 1.6 || o.3 > 0.03 { "  < hot" } else { "" }
}
fn pr(name: &str, o: (f32, f32, f32, f32, f32)) {
    println!("{:34} in {:.3} out {:.3} loud x{:4.2} tail {:.4} peak {:.2}{}", name, o.0, o.1, o.2, o.3, o.4, flag(o));
}
fn main() {
    let which = std::env::var("T").unwrap_or("all".into());
    if let Ok(dir) = std::env::var("WAV") {
        // the cases David hears: RING on a preset, CLASSIC delay + PIT, SPIRAL + PIT
        let mut st = State::default();
        st.build_preset(0);
        st.route = 2;
        st.touch();
        pr("disc echo + RING", run_to(&st, Some(&format!("{dir}/1-ring.wav"))));
        for (k, spiral, m) in [(2, false, 5u8), (3, true, 0u8)] {
            let mut st = State::default();
            st.layers.clear();
            st.links.clear();
            st.mk(LType::Disc, 0, Some(&[0.5, 0.6, 0.1, 0.05, 0.2, 0.5]), 0);
            st.mk(LType::Pit, 0, Some(&[0.5, 0.7, 0.3, 0.2, 0.5, 0.8]), m);
            for l in st.layers.iter_mut() { l.p[1] = l.p[0]; l.mode[1] = l.mode[0]; l.mods = Default::default(); }
            if spiral { st.layers[0].dk = dvd_layer::state::DiscP::default(); } else { st.layers[0].dk.on = false; }
            st.touch();
            let name = if spiral { "3-spiral-disc-fb60-pit-lp" } else { "2-classic-disc-fb60-pit-ladder" };
            pr(name, run_to(&st, Some(&format!("{dir}/{k}-{}.wav", &name[2..]))));
        }
        return;
    }
    let routes = ["PAR", "SER", "RING", "BANDS", "SWITCH"];
    if which == "all" || which == "presets" {
        for i in 0..PRESETS.len() {
            for r in 0..5u8 {
                let mut st = State::default();
                st.build_preset(i);
                st.route = r;
                st.touch();
                pr(&format!("{} {}", PRESETS[i].name, routes[r as usize]), run(&st));
            }
        }
    }
    if which == "all" || which == "pit" {
        for spiral in [false, true] {
            for fb in [0.5f32, 0.7, 0.85, 0.95] {
                for m in 0..8u8 {
                    for (res, drv) in [(0.3f32, 0.2f32), (0.7, 0.5), (0.95, 0.9)] {
                        let mut st = State::default();
                        st.layers.clear();
                        st.links.clear();
                        st.mk(LType::Disc, 0, Some(&[0.5, fb, 0.1, 0.05, 0.2, 0.5]), 0);
                        st.mk(LType::Pit, 0, Some(&[0.5, res, 0.3, 0.2, drv, 0.8]), m);
                        for l in st.layers.iter_mut() { l.p[1] = l.p[0]; l.mode[1] = l.mode[0]; l.mods = Default::default(); }
                        if spiral { st.layers[0].dk = dvd_layer::state::DiscP::default(); } else { st.layers[0].dk.on = false; }
                        st.touch();
                        pr(&format!("{} fb{:.2} PIT m{} res{:.2} drv{:.1}", if spiral { "SPIRAL" } else { "CLASSIC" }, fb, m, res, drv), run(&st));
                    }
                }
            }
        }
    }
    if which == "all" || which == "disc" {
        for spiral in [false, true] {
            for fb in [0.3f32, 0.5, 0.6, 0.7, 0.8, 0.85, 0.9, 0.95, 1.0] {
                for m in 0..4u8 {
                    let mut st = State::default();
                    st.layers.clear();
                    st.links.clear();
                    st.mk(LType::Disc, 0, Some(&[0.5, fb, 0.1, 0.05, 0.2, 0.5]), m);
                    for l in st.layers.iter_mut() { l.p[1] = l.p[0]; l.mode[1] = l.mode[0]; l.mods = Default::default(); }
                    if spiral { st.layers[0].dk = dvd_layer::state::DiscP::default(); } else { st.layers[0].dk.on = false; }
                    st.touch();
                    pr(&format!("{} DISC m{} fb{:.2}", if spiral { "SPIRAL" } else { "CLASSIC" }, m, fb), run(&st));
                }
            }
        }
    }
}
