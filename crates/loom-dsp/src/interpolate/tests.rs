use super::*;

/// Each of the four samples gets the weight the Catmull-Rom formula gives it,
/// at several fractions.
#[test]
fn each_sample_gets_its_catmull_rom_weight() {
    for t in [0.0_f32, 0.125, 0.375, 0.5, 0.875] {
        let weights = [
            -0.5 * t + t * t - 0.5 * t * t * t,
            1.0 - 2.5 * t * t + 1.5 * t * t * t,
            0.5 * t + 2.0 * t * t - 1.5 * t * t * t,
            -0.5 * t * t + 0.5 * t * t * t,
        ];
        for (i, weight) in weights.iter().enumerate() {
            let mut y = [0.0; 4];
            y[i] = 1.0;
            let got = catmull_rom(y[0], y[1], y[2], y[3], t);
            assert!((got - weight).abs() < 1e-6, "sample {i} at {t}: {got}, not {weight}");
        }
    }
}
