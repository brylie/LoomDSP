use super::*;

/// A time given as `f32`, as a parameter holds it.
fn text(seconds: f32) -> String {
    seconds_text(f64::from(seconds), None)
}

/// Each band has its own decimals (module-faces.md, rule 8).
#[test]
fn each_band_has_its_decimals() {
    assert_eq!(text(0.000_04), "0.04 ms");
    assert_eq!(text(0.000_1), "0.10 ms");
    assert_eq!(text(0.012_4), "12.4 ms");
    assert_eq!(text(0.375), "375 ms");
    assert_eq!(text(1.5), "1.5 s");
    assert_eq!(text(8.0), "8.0 s");
}

/// A value is rounded in its band, and one that rounding takes to the next
/// band is written there; one that stays below keeps its band.
#[test]
fn rounding_comes_before_the_band() {
    assert_eq!(text(0.000_996), "1.0 ms");
    assert_eq!(text(0.099_96), "100 ms");
    assert_eq!(text(0.999_6), "1.0 s");
    assert_eq!(text(0.96), "960 ms");
    assert_eq!(text(0.099_4), "99.4 ms");
}

/// A band's edge, as an `f32` holds it, starts that band.
#[test]
fn the_edges_start_their_band() {
    assert_eq!(text(0.001), "1.0 ms");
    assert_eq!(text(0.1), "100 ms");
    assert_eq!(text(1.0), "1.0 s");
    assert_eq!(text(0.0001), "0.10 ms");
    assert_eq!(text(2.0), "2.0 s");
}

/// Zero, a time that is not a number, and a negative time.
#[test]
fn zero_and_the_odd_values() {
    assert_eq!(text(0.0), "0 ms");
    assert_eq!(text(-0.0), "0 ms");
    assert_eq!(text(f32::NAN), "--");
    assert_eq!(text(f32::INFINITY), "--");
    assert_eq!(text(-0.375), "\u{2212}375 ms");
}

/// A linear time's span adds the decimals that make one 1% step change the
/// text, in each band, and never takes any away (control-ranges.md).
#[test]
fn a_linear_span_adds_decimals() {
    // 0 to 2 s: a step is 20 ms.
    let step = Some(0.02);
    assert_eq!(seconds_text(1.5, step), "1.50 s");
    assert_eq!(seconds_text(0.5, step), "500 ms");
    assert_eq!(seconds_text(0.012, step), "12.0 ms");
    // 0 to 0.1 s: a step is 1 ms, which whole milliseconds show.
    assert_eq!(seconds_text(0.05, Some(0.001)), "50.0 ms");
    // 0 to 10 ms: a step is 0.1 ms.
    assert_eq!(seconds_text(0.005, Some(0.000_1)), "5.0 ms");
    // A step finer than the format can show is cut at its most decimals.
    assert_eq!(seconds_text(1.0, Some(1e-12)), "1.000000 s");
    // A step that is no step is ignored.
    assert_eq!(seconds_text(1.5, Some(0.0)), "1.5 s");
    assert_eq!(seconds_text(1.5, Some(f64::NAN)), "1.5 s");
}

/// On a linear span, each 1% step from the bottom to the top changes the
/// text, at every span a time parameter of ours has.
#[test]
fn every_step_of_a_linear_span_changes_the_text() {
    for top in [0.1, 0.5, 1.0, 2.0, 5.0, 10.0] {
        let step = top / 100.0;
        let texts: Vec<String> = (0..=100)
            .map(|i| seconds_text(f64::from(i) * step, Some(step)))
            .collect();
        for pair in texts.windows(2) {
            assert_ne!(pair[0], pair[1], "0 to {top} s");
        }
    }
}
