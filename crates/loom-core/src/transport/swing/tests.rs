use super::*;
use crate::{TimeSignature, TransportSettings};

const SAMPLE_RATE: f32 = 48_000.0;
/// Frames per quarter note at 120 BPM and 48 kHz.
const QUARTER: usize = 24_000;
/// A swing of two thirds: 2:1, the triplet feel.
const TWO_THIRDS: f64 = 2.0 / 3.0;

/// A running transport at `position` quarter notes in `numerator`/`denominator`.
fn at(position: f64, numerator: u32, denominator: u32) -> TransportInfo {
    let settings = TransportSettings {
        time_signature: TimeSignature::new(numerator, denominator),
        ..TransportSettings::default()
    };
    TransportInfo::new(SAMPLE_RATE, settings, position)
}

/// The swung phase and its pair at `position` quarter notes.
fn swung(position: f64, beats: f64, share: f64, numerator: u32, denominator: u32) -> (i64, f32) {
    let place = at(position, numerator, denominator).swing_at(0, beats);
    (place.pair(), place.phase(share))
}

/// A share of exactly two thirds starts the second eighth of each pair at
/// two thirds of the pair, and each cycle's phase runs evenly within it.
#[test]
fn a_swing_of_two_thirds_is_two_to_one() {
    let info = at(0.0, 4, 4);
    let phase = |frame: usize| info.swing_at(frame, 0.5).phase(TWO_THIRDS);
    assert_eq!(phase(0), 0.0);
    // Half of the first cycle, a third of the way through the pair.
    assert_eq!(phase(QUARTER / 3), 0.5);
    assert!(phase(2 * QUARTER / 3 - 1) > 0.999);
    // The second cycle starts at two thirds of the pair.
    assert_eq!(phase(2 * QUARTER / 3), 0.0);
    assert!((phase(5 * QUARTER / 6) - 0.5).abs() < 1e-6);
    // The next pair starts on the next quarter note.
    assert_eq!(phase(QUARTER), 0.0);
    assert_eq!(info.swing_at(QUARTER, 0.5).pair(), 2);
    assert_eq!(info.swing_at(QUARTER - 1, 0.5).pair(), 0);
}

/// Pairs are counted from each bar line, and a cycle with no partner in
/// its bar plays straight: the third beat of 3/4, the seventh eighth of 7/8,
/// and a dotted quarter whose partner starts in the next bar.
#[test]
fn swing_pairs_restart_at_each_bar_line() {
    // 3/4 at 1/4: beats 1 and 2 are a pair, beat 3 is straight.
    assert_eq!(swung(1.0 + 1.0 / 3.0, 1.0, TWO_THIRDS, 3, 4), (0, 0.0));
    assert_eq!(swung(2.5, 1.0, TWO_THIRDS, 3, 4), (2, 0.5));
    // Bar 2 starts a new pair on its bar line.
    assert_eq!(swung(3.0, 1.0, TWO_THIRDS, 3, 4), (3, 0.0));
    assert_eq!(swung(4.0 + 1.0 / 3.0, 1.0, TWO_THIRDS, 3, 4), (3, 0.0));
    assert_eq!(swung(5.5, 1.0, TWO_THIRDS, 3, 4), (5, 0.5));
    // 7/8 at 1/8: the seventh eighth is straight, and bar 2 starts at 3.5.
    assert_eq!(swung(3.25, 0.5, TWO_THIRDS, 7, 8), (6, 0.5));
    assert_eq!(swung(3.5, 0.5, TWO_THIRDS, 7, 8), (7, 0.0));
    // The pair's second eighth starts here; the typed position rounds.
    let (pair, phase) = swung(3.5 + 2.0 / 3.0, 0.5, TWO_THIRDS, 7, 8);
    assert_eq!(pair, 7);
    assert!(phase < 1e-6, "{phase}");
    // A quarter triplet in 4/4: six to the bar, three pairs, and bar 2 on
    // its bar line.
    for bar in 0..40 {
        let start = 4.0 * f64::from(bar);
        assert_eq!(swung(start, 2.0 / 3.0, TWO_THIRDS, 4, 4), (6 * i64::from(bar), 0.0));
        let (pair, phase) = swung(start + 4.0 - 1.0 / 3.0, 2.0 / 3.0, TWO_THIRDS, 4, 4);
        assert_eq!(pair, 6 * i64::from(bar) + 4);
        // Half way through the pair's second cycle, three quarters of the
        // pair: (0.75 - 2/3) / (1/3) of the second cycle.
        assert!((phase - 0.25).abs() < 1e-5, "bar {bar}: {phase}");
    }
    // A dotted quarter in 4/4 starts at 0, 1.5, 3, 4.5, 6, 7.5: in bar 1, the
    // cycle at 3 has its partner in bar 2, so it is straight, and bar 2's
    // pairs start at 4.5.
    assert_eq!(swung(3.75, 1.5, TWO_THIRDS, 4, 4), (2, 0.5));
    assert_eq!(swung(4.5, 1.5, TWO_THIRDS, 4, 4), (3, 0.0));
    assert_eq!(swung(7.5 + 0.75, 1.5, TWO_THIRDS, 4, 4), (5, 0.5));
    // A cycle of a bar or longer is never swung.
    assert_eq!(swung(6.0, 4.0, 0.8, 4, 4), (1, 0.5));
    assert_eq!(swung(12.0, 8.0, 0.8, 4, 4), (1, 0.5));
}

/// A straight cycle's phase is the rate phase bit for bit, whatever the
/// share, and a share of one half is the rate phase within rounding.
#[test]
fn straight_cycles_are_the_rate_phase() {
    for (beats, numerator) in [(1.0, 3), (0.5, 7), (4.0, 4), (1.5, 4), (2.0 / 3.0, 5)] {
        let info = at(0.0, numerator, 8);
        for frame in (0..400_000).step_by(97) {
            let place = info.swing_at(frame, beats);
            let rate = info.phase_at(frame, beats);
            if place.paired {
                // Apart by rounding only; at a wrap one may be 0 and the
                // other just below 1.
                let apart = (place.phase(0.5) - rate).abs();
                assert!(apart.min(1.0 - apart) < 1e-6, "{beats} at {frame}");
            } else {
                assert_eq!(place.phase(0.8).to_bits(), rate.to_bits(), "{beats} at {frame}");
            }
        }
    }
}

/// At every share, a swung phase rises within each cycle, wraps once per
/// cycle, and stays below 1, so the wrap rule sees one cycle per cycle.
#[test]
fn a_swung_phase_wraps_once_per_cycle() {
    for share in [0.5, 0.55, TWO_THIRDS, 0.75, 0.8] {
        let info = at(0.0, 3, 4);
        let mut wraps = 0;
        let mut previous = info.swing_at(0, 0.25).phase(share);
        for frame in 1..6 * 3 * QUARTER {
            let phase = info.swing_at(frame, 0.25).phase(share);
            assert!((0.0..1.0).contains(&phase));
            if phase < previous {
                assert!(previous - phase > 0.5, "{share} at {frame}");
                wraps += 1;
            }
            previous = phase;
        }
        // Six bars of 3/4 hold 72 sixteenth notes; the first starts at frame 0.
        assert_eq!(wraps, 71, "{share}");
    }
}

/// Under a transport limit, a swung phase holds just below 1 instead of
/// starting the next cycle, which has not come (clock.md, Swing).
#[test]
fn a_swung_phase_holds_below_one_at_a_limit() {
    let held = TransportInfo {
        limit: Some(1.0),
        ..at(1.0, 4, 4)
    };
    let place = held.swing_at(0, 0.5);
    assert_eq!(place.pair(), 0);
    assert_eq!(place.phase(TWO_THIRDS), 1.0_f32.next_down());
    // Without the limit, the same position starts the next pair.
    let free = at(1.0, 4, 4).swing_at(0, 0.5);
    assert_eq!((free.pair(), free.phase(TWO_THIRDS)), (2, 0.0));
}
