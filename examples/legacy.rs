//! compare a preset on the old delay and on the spiral: cargo run --release --example legacy -- "GLASS ECHO"
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{LType, Snap, State, PRESETS};

fn main() {
    let name = std::env::args().nth(1).unwrap_or("GLASS ECHO".into());
    for legacy in [true, false] {
        let mut s = State::default();
        s.build_preset(PRESETS.iter().position(|p| p.name == name).unwrap());
        for l in s.layers.iter_mut() {
            if l.ty == LType::Disc && legacy {
                l.dk.on = false;
            }
        }
        let mut snap = Snap::default();
        snap.copy_from(&s);
        let sr = 48000.0;
        let mut e = Engine::new(sr);
        e.load(&snap);
        let spb = 24000.0f64;
        let (mut sq, mut sx, n) = (0.0f64, 0.0f64, (spb * 16.0) as usize);
        for i in 0..n {
            let beat = i as f64 / spb;
            let x = dvd_layer::demo_beat(beat, 120.0, sr);
            let f = Frame { beat, spb, depth: 0.55, resp_b: false, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.5 };
            let y = e.tick(x, &f, beat);
            sq += (y[0] * y[0]) as f64;
            sx += (x[0] * x[0]) as f64;
        }
        println!("{name} legacy={legacy}: out rms {:.3} in rms {:.3}", (sq / n as f64).sqrt(), (sx / n as f64).sqrt());
    }
}
