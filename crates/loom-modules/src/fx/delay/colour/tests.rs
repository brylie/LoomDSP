use super::*;

/// The cutoff is a third of the clock, held between 1.5 kHz and the lower of
/// 16 kHz and 0.45 f_s (rule 21).
#[test]
fn the_cutoff_follows_the_clock_inside_its_holds() {
    assert!((chain_cutoff(0.1, 48_000.0) - 4096.0 / 0.6).abs() < 0.01);
    assert_eq!(chain_cutoff(1.0, 48_000.0), 1_500.0);
    assert_eq!(chain_cutoff(0.01, 48_000.0), 16_000.0);
    assert_eq!(chain_cutoff(0.01, 44_100.0), 16_000.0);
    assert_eq!(chain_cutoff(0.01, 32_000.0), 14_400.0);
    assert_eq!(chain_cutoff(0.001, 8_000.0), 3_600.0);
}
