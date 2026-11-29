//! Every layer type and mode alone over the demo beat: level, NaN, timing.
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{LType, Snap, State, TYPES};
fn main() {
    let sr = 48000.0f32;
    let spb = sr as f64 * 0.5;
    let len = (spb * 16.0) as usize;
    for &t in TYPES.iter() {
        for m in 0..t.nmodes() as u8 {
            for pset in [[0.5f32; 6], [0.9, 0.9, 0.9, 0.9, 0.9, 0.9], [0.1, 0.1, 0.1, 0.1, 0.1, 0.1]] {
                let mut st = State::default();
                st.layers.clear();
                st.links.clear();
                st.mk(t, 0, Some(&pset), m);
                st.layers[0].p[1] = pset;
                st.layers[0].mode = [m, m];
                st.layers[0].mods = Default::default();
                st.touch();
                let mut s = Snap::default();
                s.copy_from(&st);
                let mut e = Engine::new(sr);
                e.load(&s);
                let (mut pk, mut sq, mut nan) = (0.0f32, 0.0f64, 0);
                let mut late = 0.0f64; // energy after the input stops (last 4 beats silent)
                for i in 0..len {
                    let beat = i as f64 / spb;
                    let x = if beat < 12.0 { dvd_layer::demo_beat(beat, 120.0, sr) } else { [0.0; 2] };
                    let y = e.tick(x, &Frame { beat, spb, depth: 0.55, resp_b: false, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.5 }, beat);
                    if !y[0].is_finite() { nan += 1; }
                    pk = pk.max(y[0].abs());
                    sq += (y[0] * y[0]) as f64;
                    if beat >= 12.5 { late += (y[0] * y[0]) as f64; }
                }
                println!("{:9} {:8} p{:.1}  peak {:5.2} rms {:.3} tail {:.4} nan {}", t.info().name, t.info().modes[m as usize], pset[0], pk, (sq / len as f64).sqrt(), (late / (spb * 3.5)).sqrt(), nan);
            }
        }
    }
    let _ = LType::Disc;
}
