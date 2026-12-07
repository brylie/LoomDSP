use super::*;

/// Times read in the one format for seconds: two decimals below 1 ms, one to
/// 100 ms, whole milliseconds to 1 s, and one decimal from 1 s.
#[test]
fn times_read_as_the_readout_shows_them() {
    assert_eq!(time_text(0.375), "375 ms");
    assert_eq!(time_text(0.016), "16.0 ms");
    assert_eq!(time_text(0.0014), "1.4 ms");
    assert_eq!(time_text(0.00004), "0.04 ms");
    assert_eq!(time_text(0.00999), "10.0 ms");
    assert_eq!(time_text(0.9996), "1.0 s");
    assert_eq!(time_text(1.5), "1.5 s");
    assert_eq!(time_text(8.0), "8.0 s");
    assert_eq!(time_text(f32::NAN), "--");
}
