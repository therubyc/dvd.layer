//! 0.5 ADVANCED extras: each one changes the sound, nothing runs away
//! cargo run --release --example extras
use dvd_layer::engine::{Engine, Frame};
use dvd_layer::state::{LType, Snap, State, PRESETS};

fn render(s: &State) -> (Vec<f32>, f32) {
    let mut snap = Snap::default();
    snap.copy_from(s);
    let sr = 48000.0;
    let mut e = Engine::new(sr);
    e.load(&snap);
    let spb = 24000.0f64;
    let n = (spb * 16.0) as usize;
    let mut v = Vec::with_capacity(n * 2);
    let mut pk = 0f32;
    for i in 0..n {
        let beat = i as f64 / spb;
        let x = dvd_layer::demo_beat(beat, 120.0, sr);
        let f = Frame { beat, spb, depth: 0.55, resp_b: false, fill_hold: false, mx: 0.5, my: 0.5, ff: 0.5 };
        let y = e.tick(x, &f, beat);
        assert!(y[0].is_finite() && y[1].is_finite());
        pk = pk.max(y[0].abs()).max(y[1].abs());
        v.push(y[0]);
        v.push(y[1]);
    }
    (v, pk)
}

fn main() {
    let find = |n: &str| PRESETS.iter().position(|p| p.name == n).unwrap();
    let cases: [(&str, LType, bool, [f32; 4], &[(usize, i8)]); 9] = [
        ("STUTTER READ", LType::Scramble, false, [1.0, 0.0, 0.0, 0.0], &[(0, 1), (2, 2), (4, 3), (6, 4), (8, 1), (11, 2), (13, 3), (15, 4)]),
        ("STUTTER READ", LType::Scramble, false, [0.0, 1.0, 0.0, 0.0], &[]),
        ("OTP MIRROR", LType::Loop, false, [1.0, 0.0, 0.0, 0.0], &[(0, 12), (1, 7), (2, -5), (3, 0), (4, 24), (5, -12), (6, 3), (7, 5)]),
        ("OTP MIRROR", LType::Loop, false, [0.0, 1.0, 0.0, 0.0], &[]),
        ("1-BIT RAIN", LType::Burn, false, [1.0, 0.7, 0.0, 0.0], &[(0, 70), (1, 120), (2, 110), (3, 60), (4, 20), (5, 60), (6, 110), (7, 127)]),
        ("FLANGE SPIN", LType::Phase, false, [0.66, 0.0, 0.0, 0.0], &[]),
        ("FLANGE SPIN", LType::Phase, false, [1.0, 0.66, 0.0, 0.0], &[]),
        ("SPECTRAL HALL", LType::Smear, false, [1.0, 0.0, 0.0, 0.0], &[(0, 46), (3, 30), (8, 5), (15, 40), (16 + 4, 1), (16 + 10, 1)]),
        ("DISC ECHO", LType::Disc, true, [1.0, 1.0, 1.0, 0.0], &[]),
    ];
    for (name, ty, classic, xa, xp) in cases {
        let mut s = State::default();
        s.build_preset(find(name));
        for l in s.layers.iter_mut().filter(|l| l.ty == ty) {
            if classic {
                l.dk.on = false;
                l.mode = [1, 1];
            }
        }
        let (a, pa) = render(&s);
        for l in s.layers.iter_mut().filter(|l| l.ty == ty) {
            l.xa = xa;
            for &(i, v) in xp {
                l.xp[i] = v;
            }
        }
        let (b, pb) = render(&s);
        let d = (a.iter().zip(&b).map(|(x, y)| ((x - y) as f64).powi(2)).sum::<f64>() / a.len() as f64).sqrt();
        println!("{name:<14} {ty:?} xa {xa:?}: diff rms {d:.4}, peak {pa:.2} -> {pb:.2}");
        assert!(d > 1e-4, "the extra does nothing");
        assert!(pb < 4.0, "runs away");
    }
    println!("ok");
}
