use super::*;

/// Times read as whole milliseconds from 10 ms, one decimal below, and
/// seconds with up to two decimals from 1 s.
#[test]
fn times_read_as_the_readout_shows_them() {
    assert_eq!(time_text(0.375), "375 ms");
    assert_eq!(time_text(0.016), "16 ms");
    assert_eq!(time_text(0.0014), "1.4 ms");
    assert_eq!(time_text(0.00999), "10 ms");
    assert_eq!(time_text(0.9996), "1 s");
    assert_eq!(time_text(1.5), "1.5 s");
    assert_eq!(time_text(1.25), "1.25 s");
    assert_eq!(time_text(8.0), "8 s");
    assert_eq!(time_text(f32::NAN), "--");
}
