//! Click hunt: a smooth input (sines with soft envelopes) through DISC in every
//! mode and situation; counts samples whose 2nd difference jumps far above
//! what the smooth input can produce.
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{LType, Route, Snap, State, PRESETS, TYPES};

fn inp(i: usize, sr: f32) -> [f32; 2] {
    let t = i as f32 / sr;
    let notes = [220.0, 277.2, 329.6, 440.0, 164.8, 246.9];
    let beat = t * 2.0;
    let n = notes[(beat as usize) % notes.len()];
    let ph = beat.fract();
    let env = (ph * 40.0).min(1.0) * (1.0 - ph).powf(0.5);
    let s = (std::f32::consts::TAU * n * t).sin() * env * 0.4 + (std::f32::consts::TAU * 110.0 * t).sin() * 0.15;
    [s, s]
}

fn run(st: &State, label: &str, resp_b: bool) {
    let sr = 48000.0f32;
    let spb = sr as f64 * 0.5;
    let len = (spb * 32.0) as usize;
    let mut s = Snap::default();
    s.copy_from(st);
    let mut e = Engine::new(sr);
    e.load(&s);
    let (mut y1, mut y2) = (0.0f32, 0.0f32);
    let mut hits = Vec::new();
    let mut worst = 0.0f32;
    for i in 0..len {
        let beat = i as f64 / spb;
        let depth: f32 = std::env::var("DVD_DEPTH").ok().and_then(|v| v.parse().ok()).unwrap_or(0.55);
        let y = e.tick(inp(i, sr), &Frame { beat, spb, depth, resp_b, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.5 }, beat)[0];
        let d2 = (y - 2.0 * y1 + y2).abs();
        if i > 2 && d2 > 0.04 {
            if hits.last().map_or(true, |&(j, _): &(usize, f32)| i - j > 200) {
                hits.push((i, d2));
            }
        }
        worst = worst.max(d2);
        y2 = y1;
        y1 = y;
    }
    let at: Vec<String> = hits.iter().take(6).map(|(i, d)| format!("{:.2}b:{:.2}", *i as f64 / spb, d)).collect();
    println!("{:34} clicks {:4} worst {:.3}  {}", label, hits.len(), worst, at.join(" "));
}

fn disc(m: u8, sync: bool, p: [f32; 6]) -> State {
    let mut st = State::default();
    st.layers.clear();
    st.links.clear();
    st.mk(LType::Disc, 0, Some(&p), m);
    let l = &mut st.layers[0];
    l.p = [p, p];
    l.mode = [m, m];
    l.mods = Default::default();
    l.sync = sync;
    st.pat_on = false;
    st.fill_every = 0;
    st.touch();
    st
}

fn main() {
    if std::env::var("DVD_P3").is_ok() {
        for r in 0..5u8 {
            let mut st = disc(0, true, [0.5, 0.6, 0.15, 0.0, 0.2, 0.6]);
            st.mk(LType::Pit, 1, Some(&[0.6, 0.3, 0.2, 0.2, 0.2, 0.8]), 0);
            st.mk(LType::Phase, 2, Some(&[0.3, 0.5, 0.4, 0.3, 0.3, 0.5]), 0);
            for l in st.layers.iter_mut() {
                l.mods = Default::default();
                l.p[1] = l.p[0];
                l.mode[1] = l.mode[0];
            }
            st.route = r;
            st.touch();
            run(&st, &format!("route {}", dvd_layer::state::ROUTES[r as usize]), false);
        }
        for op in 0..7u8 {
            let mut st = disc(0, true, [0.5, 0.6, 0.15, 0.0, 0.2, 0.6]);
            st.mk(LType::Pit, 1, Some(&[0.6, 0.3, 0.2, 0.2, 0.2, 0.8]), 0);
            for l in st.layers.iter_mut() {
                l.mods = Default::default();
                l.p[1] = l.p[0];
            }
            let (a, b) = (st.layers[0].id, st.layers[1].id);
            st.links.push(dvd_layer::state::Link { src: a, op, dst: b, pi: 0, amt: 0.8 });
            st.touch();
            run(&st, &format!("op {}", dvd_layer::state::OPS[op as usize]), false);
        }
        return;
    }
    let modes = ["CLEAN", "DIGI", "DIRTY", "SEEK"];
    let base = [0.5, 0.6, 0.15, 0.0, 0.2, 0.6];
    for m in 0..4u8 {
        for sync in [true, false] {
            let n = format!("{} {}", modes[m as usize], if sync { "sync" } else { "ms" });
            run(&disc(m, sync, base), &format!("{n} static"), false);
            let mut w = base;
            w[3] = 0.6;
            run(&disc(m, sync, w), &format!("{n} wear"), false);
            for (src, nm) in [(1u8, "lfo1"), (3, "step"), (5, "dice")] {
                let mut st = disc(m, sync, base);
                st.layers[0].mods[0] = Route { src, d: 0.5 };
                st.touch();
                run(&st, &format!("{n} {nm}>time"), false);
            }
            let mut st = disc(m, sync, base);
            st.layers[0].p[1] = [0.8, 0.4, 0.3, 0.1, 0.5, 0.3];
            st.layers[0].mode[1] = (m + 1) & 3;
            st.pat_on = true;
            st.pat = [1, 2, 1, 2, 1, 2, 1, 2];
            st.touch();
            run(&st, &format!("{n} A/B"), false);
            let mut st = disc(m, sync, base);
            st.fill_every = 1;
            st.touch();
            run(&st, &format!("{n} fill"), false);
        }
    }
    println!("-- every layer alone");
    for &t in TYPES.iter() {
        if t == LType::Disc { continue; }
        for m in 0..t.nmodes() as u8 {
            for pv in [0.3f32, 0.7] {
                let mut st = disc(0, true, base);
                st.layers.clear();
                st.mk(t, 0, Some(&[pv; 6]), m);
                st.layers[0].p = [[pv; 6]; 2];
                st.layers[0].mode = [m, m];
                st.layers[0].mods = Default::default();
                st.touch();
                run(&st, &format!("{} {} {}", t.info().name, t.info().modes[m as usize], pv), false);
            }
        }
    }
    println!("-- isolate (DVD_ISO=preset index)");
    if let Ok(v) = std::env::var("DVD_ISO") {
        let i: usize = v.parse().unwrap();
        dump(i);
        for (nl, nm, nab) in [(false, false, false), (true, false, false), (false, true, false), (true, true, false), (true, true, true)] {
            let mut st = State::default();
            st.build_preset(i);
            if nl { st.links.clear(); }
            if nm { for l in st.layers.iter_mut() { l.mods = Default::default(); } }
            if nab { st.pat_on = false; st.fill_every = 0; }
            st.touch();
            run(&st, &format!("{} nolinks{} nomods{} noab{}", PRESETS[i].name, nl as u8, nm as u8, nab as u8), false);
        }
        return;
    }
    println!("-- presets");
    for (i, p) in PRESETS.iter().enumerate() {
        let mut st = State::default();
        st.build_preset(i);
        st.touch();
        run(&st, p.name, false);
    }
}
#[allow(dead_code)]
pub fn dump(i: usize) {
    let mut st = State::default();
    st.build_preset(i);
    for l in &st.layers {
        println!("{:?} m{:?} p{:?} mods {:?} sync {}", l.ty, l.mode, l.p[0], l.mods.iter().map(|r| (r.src, r.d)).collect::<Vec<_>>(), l.sync);
    }
    println!("{:?}", st.links);
}
