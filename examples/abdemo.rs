//! A/B demos for GRAB and LOOP on the behave test sounds (126 BPM, 8 bars):
//!   cargo run --release --example abdemo -- out_dir [tag]
//! Writes <tag>-<name>.wav (mono, the left channel). Variants with HOLD or
//! LOCK only mean something from 0.5.2 on.
#[path = "behave.rs"]
#[allow(dead_code)]
mod b;
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{LType, Snap, State, PRESETS};

fn render(st: &State, sig: &dyn Fn(f64) -> f32) -> Vec<f32> {
    let spb = b::spb();
    let len = (spb * 32.0) as usize;
    let mut snap = Snap::default();
    snap.copy_from(st);
    let mut e = Engine::new(48000.0);
    e.load(&snap);
    (0..len)
        .map(|i| {
            let beat = i as f64 / spb;
            let x = sig(beat);
            let f = Frame { beat, spb, depth: 0.35, resp_b: false, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.5 };
            e.tick([x, x], &f, beat)[0]
        })
        .collect()
}

fn preset(name: &str) -> State {
    let mut s = State::default();
    s.build_preset(PRESETS.iter().position(|p| p.name == name).unwrap());
    s
}

fn one(ty: LType, mode: u8, p: [f32; 6], xa: [f32; 4]) -> State {
    let mut s = State::default();
    s.layers.clear();
    let id = s.mk(ty, 0, Some(&p), mode).unwrap();
    let l = s.find_mut(id).unwrap();
    l.p = [p, p];
    l.mode = [mode, mode];
    l.xa = xa;
    s.sel = id;
    s
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "ab".into());
    let tag = std::env::args().nth(2).unwrap_or_else(|| "new".into());
    std::fs::create_dir_all(&out).unwrap();
    let drums = |bt: f64| b::drums(bt, false) * 0.7;
    let vocal = |bt: f64| b::vocal(bt) * 1.4;
    let bass = |bt: f64| b::bass(bt) + b::drums(bt, false) * 0.4;
    let mut go = |name: &str, st: State, sig: &dyn Fn(f64) -> f32| {
        let v = render(&st, sig);
        b::write_wav(&format!("{out}/{tag}-{name}.wav"), &v);
    };
    go("grab-ratchet-hits-drums", preset("RATCHET HITS"), &drums);
    go("grab-trap-rolls-drums", preset("TRAP ROLLS"), &drums);
    go("grab-ratchet-hits-bass", preset("RATCHET HITS"), &bass);
    let mut lk = preset("RATCHET HITS");
    lk.layers.iter_mut().filter(|l| l.ty == LType::Grab).for_each(|l| l.xa[0] = 0.5);
    go("grab-ratchet-hits-drums-LOCK-1BAR", lk, &drums);
    go("loop-pitch-steps-drums", preset("PITCH STEPS"), &drums);
    go("loop-octave-drop-vocal", preset("OCTAVE DROP"), &vocal);
    let lp = [0.5, 0.4, 0.3, 0.0, 0.1, 0.0];
    go("loop-1-16-jitter-drums", one(LType::Loop, 3, lp, [0.0; 4]), &drums);
    go("loop-1-16-jitter-drums-HOLD-4", one(LType::Loop, 3, lp, [0.0, 0.0, 0.5, 0.0]), &drums);
    go("loop-1-16-jitter-vocal-HOLD-4", one(LType::Loop, 3, lp, [0.0, 0.0, 0.5, 0.0]), &vocal);
    go("input-drums", one(LType::Loop, 0, [0.0; 6], [0.0; 4]).with_dry(), &drums);
}

trait Dry {
    fn with_dry(self) -> Self;
}
impl Dry for State {
    /// no layers: the input as it is
    fn with_dry(mut self) -> Self {
        self.layers.clear();
        self
    }
}
