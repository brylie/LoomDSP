use super::*;

/// The diffuser keeps an impulse's energy, as its all-passes keep every
/// frequency's level, and spreads it over many samples.
#[test]
fn diffusion_keeps_energy_and_smears() {
    let mut diffuser = Diffuser::new([100, 150, 200, 300]);
    let lengths = [63.0, 101.0, 158.0, 254.0];
    let out: Vec<f32> = (0..200_000)
        .map(|n| diffuser.tick(if n == 0 { 1.0 } else { 0.0 }, &lengths, 0.7))
        .collect();
    let energy: f64 = out.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    assert!((energy - 1.0).abs() < 1e-4, "{energy}");
    let peak = out.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
    assert!(peak < 0.5, "an impulse is smeared: peak {peak}");
}

/// A copy plays on as the original does, a reset is a new diffuser, and a
/// diffuser of other lengths refuses a copy.
#[test]
fn copy_and_reset() {
    let lengths = [63.0, 101.0, 158.0, 254.0];
    let mut a = Diffuser::new([100, 150, 200, 300]);
    for n in 0..500 {
        a.tick((n as f32 * 0.1).sin(), &lengths, 0.6);
    }
    let mut b = Diffuser::new([100, 150, 200, 300]);
    assert!(b.copy_from(&a));
    for _ in 0..500 {
        assert_eq!(
            a.tick(0.0, &lengths, 0.6).to_bits(),
            b.tick(0.0, &lengths, 0.6).to_bits()
        );
    }
    a.reset();
    assert_eq!(a, Diffuser::new([100, 150, 200, 300]));
    assert!(!a.copy_from(&Diffuser::new([100, 150, 200, 301])));
    // The same total in another order is refused too, before any stage is
    // copied, so `a` keeps its own memory.
    let mut played = Diffuser::new([100, 150, 300, 200]);
    for n in 0..500 {
        played.tick((n as f32 * 0.1).sin(), &[63.0, 101.0, 158.0, 154.0], 0.6);
    }
    assert!(!a.copy_from(&played));
    assert_eq!(a, Diffuser::new([100, 150, 200, 300]));
    assert_eq!(a.heap_bytes(), (100 + 150 + 200 + 300 + 16) * 4);
}
