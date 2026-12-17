//! Behaviour test for the layers that cut, grab and repeat (0.5.2).
//! Measures what "too random" means in numbers, on fixed test sounds:
//!
//!   cargo run --release --example behave            -> the table
//!   cargo run --release --example behave -- wav DIR  -> also writes the test sounds
//!
//! LOOP:  grid  = share of replayed clicks that land on the 1/16 grid (±1 ms)
//!        dip   = how far the level drops at slice edges (dB, steady pad)
//!        rep   = similarity of a slice with the slice before (1 = the same)
//! GRAB:  hit   = share of played strikes that are the kick or the snare
//!        hat   = share that caught a hi-hat instead
//!        cut   = strikes whose attack is cut (starts > 0.5 ms into the hit)
//!        sw    = how often the grabbed sound changes inside a bar
//! Both:  det   = the same input twice gives the same output (bit for bit)
use dvd_layer::fx::{Ctx, Proc};
use dvd_layer::state::{hash, LType};
use std::f32::consts::TAU;
use std::io::Write;

const SR: f32 = 48000.0;
const BPM: f64 = 126.0;

pub fn spb() -> f64 {
    SR as f64 * 60.0 / BPM
}

// ------------------------------------------------------------ test sounds

/// deterministic noise: the same hit always has the same noise
pub fn nz(i: i64, salt: i64) -> f32 {
    hash(i, salt, 7) * 2.0 - 1.0
}

pub fn kick(t: f32) -> f32 {
    if !(0.0..0.35).contains(&t) {
        return 0.0;
    }
    let ph = TAU * (50.0 * t + 70.0 * (1.0 - (-t * 25.0).exp()) / 25.0);
    let click = if t < 0.002 { (1.0 - t / 0.002) * 0.4 } else { 0.0 };
    (ph.sin() * (-t * 8.0).exp() + click) * 0.9
}

pub fn snare(t: f32) -> f32 {
    if !(0.0..0.3).contains(&t) {
        return 0.0;
    }
    let i = (t * SR) as i64;
    (nz(i, 11) * 0.6 + (TAU * 190.0 * t).sin() * 0.35) * (-t * 16.0).exp() * 0.8
}

pub fn hat(t: f32) -> f32 {
    if !(0.0..0.06).contains(&t) {
        return 0.0;
    }
    let i = (t * SR) as i64;
    (nz(i, 23) - nz(i - 1, 23)) * 0.22 * (-t * 70.0).exp()
}

/// the hits of one bar: (beat, which: 0 kick 1 snare 2 hat, gain)
pub fn drum_hits(busy: bool) -> Vec<(f64, u8, f32)> {
    let mut v = vec![(0.0, 0, 1.0), (2.5, 0, 1.0), (1.0, 1, 1.0), (3.0, 1, 1.0)];
    if busy {
        for k in 0..16 {
            v.push((k as f64 * 0.25, 2, if k % 2 == 1 { 1.6 } else { 1.0 }));
        }
    } else {
        for k in 0..8 {
            v.push((k as f64 * 0.5, 2, if k % 2 == 1 { 1.0 } else { 0.6 }));
        }
    }
    v
}

pub fn drums(beat: f64, busy: bool) -> f32 {
    let b = beat.rem_euclid(4.0);
    let mut s = 0.0;
    for (at, w, g) in drum_hits(busy) {
        let t = ((b - at) * 60.0 / BPM) as f32;
        s += g * match w {
            0 => kick(t),
            1 => snare(t),
            _ => hat(t),
        };
    }
    s
}

pub fn saw(ph: f32) -> f32 {
    2.0 * ph.fract() - 1.0
}

/// slow chords, soft attack
pub fn pad(beat: f64) -> f32 {
    let bar = (beat / 4.0).floor() as usize;
    let chords = [[220.0f32, 261.6, 329.6], [196.0, 246.9, 293.7], [174.6, 220.0, 261.6], [196.0, 233.1, 293.7]];
    let c = chords[bar % 4];
    let t = ((beat - bar as f64 * 4.0) * 60.0 / BPM) as f32;
    let tt = (beat * 60.0 / BPM) as f32;
    let env = (t / 0.3).min(1.0);
    let mut s = 0.0;
    for (k, f) in c.iter().enumerate() {
        for d in [-0.003f32, 0.003] {
            s += saw(tt * f * (1.0 + d) + k as f32 * 0.31) * 0.06;
        }
    }
    s * env
}

/// plucked 1/8 bass line
pub fn bass(beat: f64) -> f32 {
    let notes = [55.0f32, 55.0, 65.4, 55.0, 73.4, 55.0, 49.0, 55.0];
    let k = (beat * 2.0).floor() as i64;
    let f = notes[k.rem_euclid(8) as usize];
    let t = ((beat * 2.0 - k as f64) * 30.0 / BPM) as f32;
    let tt = (beat * 60.0 / BPM) as f32;
    let env = (t / 0.004).min(1.0) * (-t * 9.0).exp();
    // a saw with its top rolled off: sum of 6 partials
    let mut s = 0.0;
    for h in 1..7 {
        s += (TAU * f * h as f32 * tt).sin() / h as f32 * (-(h as f32) * 0.25).exp();
    }
    s * env * 0.5
}

/// a sung line: buzz through two formants, syllables with soft starts
pub fn vocal(beat: f64) -> f32 {
    let syl = (beat * 2.0).floor() as i64; // a syllable per 1/8
    let on = hash(syl, 41, 5) < 0.7;
    let t = ((beat * 2.0 - syl as f64) * 30.0 / BPM) as f32;
    let tt = (beat * 60.0 / BPM) as f32;
    let f0 = [196.0f32, 220.0, 246.9, 220.0][(syl.rem_euclid(16) / 4) as usize] * (1.0 + 0.01 * (TAU * 5.0 * tt).sin());
    let env = if on { (t / 0.04).min(1.0) * (1.0 - (t / 0.23).min(1.0)).sqrt() } else { 0.0 };
    let vow = [(700.0f32, 1200.0f32), (400.0, 2000.0), (300.0, 900.0), (600.0, 1700.0)][(syl.rem_euclid(4)) as usize];
    // formants as a sum of harmonics weighted by their distance to F1/F2
    let mut s = 0.0;
    for h in 1..30 {
        let fh = f0 * h as f32;
        let w = (-((fh - vow.0) / 120.0).powi(2)).exp() + 0.5 * (-((fh - vow.1) / 180.0).powi(2)).exp();
        s += (TAU * fh * tt).sin() * w;
    }
    s * env * 0.25
}

/// a click on every 1/16, louder towards the end of the bar
fn clicks(i: usize) -> f32 {
    let st = spb() / 4.0;
    let k = (i as f64 / st).floor();
    if i == 0 || ((i - 1) as f64 / st).floor() != k {
        0.3 + 0.7 * (k as i64).rem_euclid(16) as f32 / 15.0
    } else {
        0.0
    }
}

// ------------------------------------------------------------ helpers

pub fn write_wav(path: &str, data: &[f32]) {
    let mut f = std::fs::File::create(path).unwrap();
    let n = data.len() as u32 * 2;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + n).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&(SR as u32).to_le_bytes()).unwrap();
    f.write_all(&(SR as u32 * 2).to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&n.to_le_bytes()).unwrap();
    for s in data {
        f.write_all(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).unwrap();
    }
}

struct Run {
    inp: Vec<f32>,
    out: Vec<f32>,
}

/// one layer, fed sample by sample (like the plugin, with the extras set)
fn run(ty: LType, mode: u8, e: [f32; 6], xa: [f32; 4], bars: usize, sig: &dyn Fn(usize, f64) -> f32) -> Run {
    let spb = spb();
    let len = (spb * 4.0 * bars as f64) as usize;
    let mut p = Proc::new(SR);
    p.reset(ty, 1, 1);
    p.xa = xa;
    let mut inp = Vec::with_capacity(len);
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let beat = i as f64 / spb;
        let x = sig(i, beat);
        let c = Ctx { sr: SR, beat, spb, t: i as f64 / SR as f64 };
        let y = p.process([x, x], &e, mode, &c);
        if std::env::var("DBGSRC").is_ok() && ty == LType::Grab && (beat * 4.0).fract() < 1.0 / spb * 4.0 * 0.99 && beat > 4.0 && beat < 8.0 {
            println!("      beat {:5.2}: src at beat {:6.3}", beat, (p.grab_src() + 1.0) / spb);
        }
        inp.push(x);
        out.push(y[0]);
    }
    Run { inp, out }
}

fn same(a: &Run, b: &Run) -> bool {
    a.out.iter().zip(&b.out).all(|(x, y)| x.to_bits() == y.to_bits())
}

// ------------------------------------------------------------ LOOP

/// share of output clicks within ±1 ms of the 1/16 grid
fn loop_grid(e: [f32; 6], xa: [f32; 4]) -> f32 {
    let r = run(LType::Loop, 0, e, xa, 8, &|i, _| clicks(i));
    let st = spb() / 4.0;
    let (mut on, mut all) = (0, 0);
    let skip = (spb() * 4.0) as usize; // the first bar fills the disc
    let mut last = 0usize;
    for i in skip + 1..r.out.len() - 1 {
        let v = r.out[i].abs();
        if v > 0.12 && v >= r.out[i - 1].abs() && v >= r.out[i + 1].abs() && i - last > 96 {
            last = i;
            all += 1;
            let k = (i as f64 / st).round() * st;
            if (i as f64 - k).abs() <= 48.0 {
                on += 1;
            } else if std::env::var("DBGL").is_ok() {
                println!("      off grid: {:.1} samples at 1/16 #{}", i as f64 - k, ((k / st).round() as i64).rem_euclid(16));
            }
        }
    }
    // every 1/16 should bring a click back (a lost attack counts as a miss)
    let want = ((r.out.len() - skip) as f64 / st).floor() as usize;
    if std::env::var("DBGL").is_ok() {
        println!("      found {all} on {on} want {want}");
        let mut seen = vec![false; want + 2];
        let mut last = 0usize;
        for i in skip + 1..r.out.len() - 1 {
            let v = r.out[i].abs();
            if v > 0.12 && v >= r.out[i - 1].abs() && v >= r.out[i + 1].abs() && i - last > 96 {
                last = i;
                let k = ((i - skip) as f64 / st).round() as usize;
                if k < seen.len() { seen[k] = true; }
            }
        }
        let miss: Vec<usize> = (0..want).filter(|&k| !seen[k]).collect();
        println!("      missing {:?}", miss);
        if let Some(&k) = miss.first() {
            let c = skip + (k as f64 * st) as usize;
            let seg_b = 2f64.powi((e[1] * 5.0).round() as i32 - 4) * spb();
            println!("      around {c} (seg starts at {:.1}): in {:?}", ((c as f64) / seg_b).floor() * seg_b, &r.inp[c - 2..c + 3]);
            let mx = (c - 200..c + 200).map(|i| (i, r.out[i].abs())).fold((0, 0.0f32), |a, b| if b.1 > a.1 { b } else { a });
            println!("      out max near: {:?} ; slice before has click? {:?}", mx, (c - 6000..c - 5400).map(|i| (i, r.out[i].abs())).fold((0, 0.0f32), |a, b| if b.1 > a.1 { b } else { a }));
        }
    }
    on.min(want) as f32 / want.max(1) as f32
}

/// level drop at slice edges on a steady tone, against the same measure on the input (dB, 0 = none)
fn loop_dip(e: [f32; 6], xa: [f32; 4]) -> f32 {
    let tone = |b: f64| {
        let tt = (b * 60.0 / BPM) as f32;
        let mut v = 0.0;
        for k in 0..12 {
            let f = 180.0 * 1.37f32.powi(k);
            v += (TAU * f * tt + hash(k as i64, 5, 5) * TAU).sin() * 0.05;
        }
        v
    };
    let r = run(LType::Loop, 0, e, xa, 6, &|_, b| tone(b));
    let w = 240; // 5 ms
    let skip = (spb() * 4.0) as usize;
    let worst = |v: &[f32]| {
        let mut s: Vec<f32> = v.chunks(w).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        20.0 * (s[s.len() / 100].max(1e-9) / s[s.len() / 2].max(1e-9)).log10()
    };
    worst(&r.out[skip..]) - worst(&r.inp[skip..])
}

/// similarity of each slice with the one before (drum loop)
fn loop_rep(e: [f32; 6], xa: [f32; 4]) -> f32 {
    let r = run(LType::Loop, 0, e, xa, 8, &|_, b| drums(b, false));
    let len_b = 2f64.powi((e[1] * 5.0).round() as i32 - 4);
    let sl = len_b * spb();
    let (mut sum, mut n) = (0.0, 0);
    let mut k = (spb() * 4.0 / sl).ceil() as usize + 1;
    while ((k + 1) as f64 * sl) < r.out.len() as f64 {
        let a0 = ((k - 1) as f64 * sl).round() as usize;
        let b0 = (k as f64 * sl).round() as usize;
        let m = (sl as usize).saturating_sub(10);
        let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
        for j in 5..m {
            let (x, y) = (r.out[a0 + j] as f64, r.out[b0 + j] as f64);
            ab += x * y;
            aa += x * x;
            bb += y * y;
        }
        if aa > 1e-6 && bb > 1e-6 {
            sum += ab / (aa * bb).sqrt();
            n += 1;
        }
        k += 1;
    }
    if n == 0 { 0.0 } else { (sum / n as f64) as f32 }
}

// ------------------------------------------------------------ GRAB

struct GrabStat {
    hit: f32,
    hat: f32,
    cut: f32,
    sw: f32,
    n: usize,
}

/// which sound the strike at `s0` is, and how far into the hit it starts (samples)
fn classify(out: &[f32], s0: usize) -> (i32, f32) {
    let w = (0.02 * SR) as usize;
    let tmpl: [Vec<f32>; 3] = [
        (0..2000).map(|i| kick(i as f32 / SR)).collect(),
        (0..2000).map(|i| snare(i as f32 / SR)).collect(),
        (0..2000).map(|i| hat(i as f32 / SR)).collect(),
    ];
    let mut best = (-1i32, 0.0f32, 0.0f32);
    for (c, t) in tmpl.iter().enumerate() {
        for lag in -480i32..=720 {
            let (mut ab, mut aa, mut bb) = (0.0f32, 0.0f32, 0.0f32);
            for j in 0..w {
                let ti = j as i32 + lag;
                let tv = if ti >= 0 && (ti as usize) < t.len() { t[ti as usize] } else { 0.0 };
                let x = out[s0 + j];
                ab += x * tv;
                aa += x * x;
                bb += tv * tv;
            }
            if aa > 1e-8 && bb > 1e-8 {
                let r = ab / (aa * bb).sqrt();
                if r > best.2 {
                    best = (c as i32, lag as f32, r);
                }
            }
        }
    }
    if std::env::var("DBG").is_ok() && best.2 < 0.5 {
        println!("      unclassified: best class {} r {:.2} lag {}", best.0, best.2, best.1);
    }
    if best.2 < 0.5 { (-1, 0.0) } else { (best.0, best.1) }
}

fn grab_stat(mode: u8, e: [f32; 6], xa: [f32; 4], gain: f32, busy: bool) -> (GrabStat, Run) {
    let r = run(LType::Grab, mode, e, xa, 6, &|_, b| drums(b, busy) * gain);
    let pat = dvd_layer::state::grab_pat0();
    let div = dvd_layer::state::GRAB_DIVB[dvd_layer::state::grab_idx(e[1])];
    let spb = spb();
    let (mut hit, mut hat, mut cut, mut n, mut sw, mut pairs) = (0, 0, 0, 0, 0, 0);
    let mut prev: Option<(i64, i32)> = None;
    let norm: Vec<f32> = r.out.iter().map(|v| v / gain).collect();
    let mut st = (4.0 / div) as i64 + 1;
    while ((st + 1) as f64 * div * spb) < r.out.len() as f64 - 2000.0 {
        if pat[st.rem_euclid(16) as usize] > 0 {
            let s0 = (st as f64 * div * spb).ceil() as usize;
            let (c, lag) = classify(&norm, s0);
            n += 1;
            if std::env::var("DBG").is_ok() {
                println!("    step {:3} ({:5.2} in bar) cnt {} -> class {c} lag {lag:.0}", st, (st as f64 * div).rem_euclid(4.0), pat[st.rem_euclid(16) as usize]);
            }
            match c {
                0 | 1 => hit += 1,
                2 => hat += 1,
                _ => {}
            }
            if c >= 0 && lag > 24.0 {
                cut += 1;
            }
            let bar = (st as f64 * div / 4.0).floor() as i64;
            if let Some((pb, pc)) = prev {
                if pb == bar {
                    pairs += 1;
                    if pc != c {
                        sw += 1;
                    }
                }
            }
            prev = Some((bar, c));
        }
        st += 1;
    }
    let f = |k: i32| k as f32 / n.max(1) as f32;
    (GrabStat { hit: f(hit), hat: f(hat), cut: f(cut), sw: sw as f32 / pairs.max(1) as f32, n }, r)
}

fn pc(v: f32) -> String {
    format!("{:>4.0}%", v * 100.0)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s == "wav").unwrap_or(false) {
        let dir = args.get(2).cloned().unwrap_or_else(|| "testsounds".into());
        std::fs::create_dir_all(&dir).unwrap();
        let len = (spb() * 16.0) as usize;
        let mk = |f: &dyn Fn(usize, f64) -> f32| -> Vec<f32> { (0..len).map(|i| f(i, i as f64 / spb())).collect() };
        write_wav(&format!("{dir}/drums.wav"), &mk(&|_, b| drums(b, false)));
        write_wav(&format!("{dir}/drums-busy.wav"), &mk(&|_, b| drums(b, true) * 0.8));
        write_wav(&format!("{dir}/vocal.wav"), &mk(&|_, b| vocal(b)));
        write_wav(&format!("{dir}/pad.wav"), &mk(&|_, b| pad(b)));
        write_wav(&format!("{dir}/bass.wav"), &mk(&|_, b| bass(b)));
        write_wav(&format!("{dir}/clicks.wav"), &mk(&|i, _| clicks(i)));
        println!("test sounds in {dir} (126 BPM, 4 bars each)");
    }
    let hold = std::env::var("HOLD").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let lock = std::env::var("LOCK").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);

    println!("LOOP (UP, pitch 0)                      grid    dip     rep   det");
    for (name, len, jit) in [("1/16, jitter 0", 0.4f32, 0.0f32), ("1/16, jitter 50", 0.4, 0.5), ("1/8, jitter 0", 0.6, 0.0), ("1/8, jitter 100", 0.6, 1.0)] {
        let e = [0.0, len, jit, 0.0, 0.0, 0.0];
        let xa = [0.0, 0.0, hold, 0.0];
        let a = run(LType::Loop, 0, e, xa, 2, &|_, b| drums(b, false));
        let b = run(LType::Loop, 0, e, xa, 2, &|_, b| drums(b, false));
        println!("  {name:36} {}  {:5.1}dB  {:5.2}  {}", pc(loop_grid(e, xa)), loop_dip(e, xa), loop_rep(e, xa), if same(&a, &b) { "yes" } else { "NO" });
    }
    println!();
    println!("GRAB (HIT, 1/16, default pattern)       hit    hat    cut     sw   det");
    for (name, md, gain, busy, rnd) in [
        ("drums -6 dB", 0u8, 0.5f32, false, 0.0f32),
        ("drums -24 dB", 0, 0.063, false, 0.0),
        ("busy hats -6 dB", 0, 0.5, true, 0.0),
        ("drums, RANDOM 50", 0, 0.5, false, 0.5),
        ("LOUD, busy hats", 2, 0.5, true, 0.0),
    ] {
        let e = [0.9, 0.33, rnd, 0.5, 0.0, 1.0];
        let xa = [lock, 0.0, 0.0, 0.0];
        let (g, r1) = grab_stat(md, e, xa, gain, busy);
        let (_, r2) = grab_stat(md, e, xa, gain, busy);
        println!("  {name:36} {}  {}  {}  {}  {}   ({} strikes)", pc(g.hit), pc(g.hat), pc(g.cut), pc(g.sw), if same(&r1, &r2) { "yes" } else { "NO" }, g.n);
    }
}
