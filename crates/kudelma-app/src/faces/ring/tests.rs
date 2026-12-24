use super::*;
use std::time::Duration;

/// Readings every 33 ms of a sine at 8 Hz, from 400 Hz to 1600 Hz, for
/// `seconds`, from `start`.
fn sweep(ring: &mut BandRing, start: Instant, seconds: u32) -> Vec<Option<[f32; 2]>> {
    (0..seconds * 30)
        .map(|frame| {
            let t = frame as f32 * 0.033;
            let reading = 1000.0 + 600.0 * (std::f32::consts::TAU * 8.0 * t).sin();
            ring.push(reading, start + Duration::from_millis(u64::from(frame) * 33));
            ring.range()
        })
        .collect()
}

/// The band is the range of the last second's readings: an LFO's sweep is
/// covered once a second of it has been read.
#[test]
fn the_ring_covers_the_last_seconds_readings() {
    let mut ring = BandRing::default();
    let ranges = sweep(&mut ring, Instant::now(), 2);
    let [low, high] = ranges.last().copied().flatten().expect("a range");
    assert!(
        low < 450.0 && high > 1550.0,
        "covers most of the sweep: {low} to {high}"
    );
}

/// What shows changes only when a quarter ends: at most four times a second.
#[test]
fn the_ring_changes_at_most_every_250_ms() {
    let mut ring = BandRing::default();
    let ranges = sweep(&mut ring, Instant::now(), 2);
    let changes = ranges.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!(changes <= 8, "at most four changes a second, got {changes} in two");
}

/// A modulation that stops leaves the band within a second: the quarters
/// that held it roll out of the ring.
#[test]
fn a_still_reading_narrows_the_band_within_a_second() {
    let start = Instant::now();
    let mut ring = BandRing::default();
    sweep(&mut ring, start, 1);
    for frame in 0..40_u32 {
        ring.push(700.0, start + Duration::from_millis(1000 + u64::from(frame) * 33));
    }
    assert_eq!(ring.range(), Some([700.0, 700.0]));
}

/// After a gap of more than a second, the ring holds nothing older: a
/// sweep that ended long ago leaves no band (module-faces.md, The band).
#[test]
fn a_gap_of_more_than_a_second_starts_the_ring_again() {
    let start = Instant::now();
    let mut ring = BandRing::default();
    ring.push(500.0, start);
    ring.push(2000.0, start + Duration::from_millis(100));
    ring.push(700.0, start + Duration::from_secs(10));
    assert_eq!(ring.range(), Some([700.0, 700.0]));
}

/// A reading that is not a number is left out, and a first reading shows
/// at once.
#[test]
fn the_ring_ignores_nan_and_shows_its_first_reading() {
    let start = Instant::now();
    let mut ring = BandRing::default();
    ring.push(f32::NAN, start);
    assert_eq!(ring.range(), None);
    ring.push(500.0, start);
    assert_eq!(ring.range(), Some([500.0, 500.0]));
}
