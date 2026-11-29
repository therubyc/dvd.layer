use dvd_layer::smear::Smear;
fn main() {
    let mut s = Smear::new();
    s.reset(3);
    let e = [0.9f32, 0.5, 0.0, 0.8, 0.0, 0.5];
    let mut en = vec![0.0f64; 40];
    for i in 0..48000 {
        let x = if i % 24000 < 2400 { ((i as f32) * 0.3).sin() * 0.5 } else { 0.0 };
        let y = s.process([x, x], &e, 0);
        en[i / 1200] += (y[0] * y[0]) as f64;
    }
    for (k, v) in en.iter().enumerate() { println!("{:3} {:.4}", k, (v / 1200.0).sqrt()); }
}
