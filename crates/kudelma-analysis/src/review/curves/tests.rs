//! Known motions, durations and missing data on the review clock.

use super::*;

/// A carrier whose level in dB follows a specified curve for two seconds.
fn tone(hz: f64, envelope: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..2 * RATE)
        .map(|k| {
            let t = k as f64 / RATE as f64;
            (TAU * hz * t).sin() * 10.0f64.powf(envelope(t) / 20.0)
        })
        .collect()
}

/// Changing the microphone gain adds a fixed offset. It has no effect on
/// the shape, peak time, fall times or motion.
#[test]
fn separate_gain_from_shape() {
    let a = tone(200.0, |t| -7.0 - 20.0 * t);
    let b: Vec<_> = a.iter().map(|x| x * 0.5).collect();
    let x = measure(&a);
    let y = measure(&b);
    let d = compare(&x, &y);
    assert_eq!(x.short_dbfs.len(), 400);
    assert_eq!(x.smooth_dbfs.len(), 389);
    assert_eq!(x.peak_ms, Some(30));
    assert!(d.raw_db.iter().all(|v| (v.unwrap() - 6.0206).abs() < 0.002));
    assert!(d.shape_db.iter().all(|v| v.unwrap().abs() < 0.002));
    assert_eq!(d.peak_ms, Some(0));
    assert_eq!(d.fall_ms, [Some(0), Some(0), Some(0), None]);
    assert!(d.stretches[0].difference.waves.is_empty());
}

/// A steady low note must not turn its own periods into a slow wobble.
#[test]
fn a_low_carrier_alone_has_no_modulation() {
    let steady = measure(&tone(41.2, |_| -10.0));
    let m = motion(&steady.smooth_dbfs);
    assert!(m.span_db < 0.06, "{m:?}");
    assert!(m.waves.is_empty());
}

/// A repeating swell belongs to the moving note and the difference only.
/// The Hann average slightly reduces the measured depth.
#[test]
fn find_the_source_of_a_swell() {
    let a = measure(&tone(414.0, |t| -16.0 + 2.0 * (TAU * 5.25 * t).sin()));
    let b = measure(&tone(414.0, |_| -12.0));
    let d = compare(&a, &b);
    assert_eq!(d.stretches.len(), 3);
    for stretch in &d.stretches {
        for m in [&stretch.first, &stretch.difference] {
            let wave = &m.waves[0];
            assert!(
                (wave.hz - 5.25).abs() < 0.08 && (wave.depth_db - 2.0).abs() < 0.18,
                "{wave:?}"
            );
            assert!(wave.cycles > 4.0 && wave.percent > 95.0);
        }
        assert!(stretch.second.waves.is_empty());
    }
}

/// A growing ripple on a curved decay. The timings are deliberately
/// independent of the fit grid. A second rate survives the first.
#[test]
fn follow_growth_and_separate_two_rates() {
    let levels: Vec<_> = (0..=800)
        .map(|i| {
            let t = i as f64 * 0.005;
            -6.0 - 3.0 * t - 0.3 * t * t + (0.25 + 0.5 * t) * (TAU * 3.35 * t).cos() + 0.9 * (TAU * 6.2 * t).sin()
        })
        .collect();
    let m = motion(&levels);
    assert!(m.waves.iter().any(|w| (w.hz - 3.35).abs() < 0.05), "{m:?}");
    assert!(m.waves.iter().any(|w| (w.hz - 6.2).abs() < 0.05), "{m:?}");
    assert!(motion(&levels[400..]).ripple_db > 1.4 * motion(&levels[..400]).ripple_db);
    assert!(motion(&levels[..24]).waves.is_empty());
}

/// No comparison after a cut. A later rebound counts towards the fall.
/// The sign of the time difference reverses if the tracks swap places.
#[test]
fn time_the_final_fall_only() {
    let a = measure(&tone(200.0, |t| -30.0 * t));
    let x = tone(200.0, |t| if (0.6..0.8).contains(&t) { -4.0 } else { -30.0 * t });
    let b = measure(&x);
    let c = measure(&x[..RATE / 2]);
    let later = compare(&b, &a);
    assert!(later.fall_ms[0].unwrap() > 400);
    assert_eq!(compare(&a, &b).fall_ms[0], later.fall_ms[0].map(|n| -n));
    let cut = compare(&a, &c);
    assert_eq!(cut.fall_ms[1], None);
    assert_eq!(cut.raw_db.len(), c.smooth_dbfs.len());
    assert_eq!(cut.stretches[0].to_ms, 470);
    assert!(later.shape_db.last().unwrap().is_none());
    assert_eq!(fall(&[0.0, -11.0, -12.0], -10.0), None);
}

/// An isolated click, an empty track or a silent recording cannot
/// support a rate. A gap does not join two unrelated pieces of sound.
#[test]
fn preserve_gaps_and_abstain_with_too_little_sound() {
    let a = measure(&tone(650.0, |t| if (0.55..1.1).contains(&t) { -100.0 } else { -7.0 }));
    let b = measure(&tone(650.0, |_| -7.0));
    let pair = compare(&a, &b);
    assert!(pair.stretches[0].from_ms >= 1000);
    assert!(pair.raw_db[150].is_none());
    for x in [vec![], vec![0.1; STEP], vec![0.0; RATE]] {
        let y = measure(&x);
        let d = compare(&y, &a);
        assert!(y.peak_dbfs.is_none() && d.stretches.is_empty());
        assert!(d.shape_db.iter().all(Option::is_none));
    }
    for n in 0..4 {
        assert!(motion(&vec![0.1; n]).waves.is_empty());
    }
}

/// Two steady held notes with equal fades. Only one fade has a ripple.
/// The two microphones also have different gains.
#[test]
fn separate_the_steady_part_from_a_moving_fade() {
    let drop = |t: f64| -29.0 * (t - 0.6).max(0.0);
    let x = tone(520.0, |t| {
        let depth = ((t - 1.1) * 10.0).clamp(0.0, 1.0);
        drop(t) + depth * 2.0 * (TAU * 8.0 * t).sin()
    });
    let a = measure(&x);
    let b = measure(&tone(480.0, |t| drop(t) - 7.0));
    let pair = compare(&a, &b);
    let high = pair.near_peak.unwrap();
    assert!(high.from_ms == CENTRE_MS && high.to_ms < 1000);
    assert!(high.first.waves.is_empty() && high.difference.waves.is_empty());
    let tail = pair.fade.unwrap();
    assert_eq!(tail.from_ms, a.fall_ms[0].unwrap().max(b.fall_ms[0].unwrap()));
    assert!(tail.second.waves.is_empty());
    for m in [tail.first, tail.difference] {
        assert!(m.waves.iter().any(|w| (w.hz - 8.0).abs() < 0.2), "{m:?}");
    }
    let short = measure(&x[..RATE / 2]);
    assert!(compare(&a, &short).fade.is_none());
    assert!(compare(&short, &b).fade.is_none());
}

/// Once a gap starts the two later signals are no longer the same fade.
#[test]
fn end_the_fade_at_the_first_missing_reading() {
    let x = tone(330.0, |t| {
        if t < 0.5 {
            0.0
        } else if (1.0..1.4).contains(&t) {
            -100.0
        } else {
            -22.0
        }
    });
    let a = measure(&x);
    let pair = compare(&a, &a);
    let tail = pair.fade.unwrap();
    assert!(tail.to_ms > 980 && tail.to_ms < 1040);
    assert!(pair.shape_db.last().unwrap().is_some());
}
