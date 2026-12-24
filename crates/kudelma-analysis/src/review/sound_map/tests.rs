//! Tests of the sound map, on tones whose places are known.

use super::*;

/// One second of `gain(t) · sin(2π · hz · t)`.
fn tone(hz: f64, gain: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..RATE)
        .map(|i| {
            let t = i as f64 / RATE as f64;
            gain(t) * (TAU * hz * t).sin()
        })
        .collect()
}

/// `a` plus `b`.
fn sum(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(a, b)| a + b).collect()
}

/// The sixth harmonic holds a fifth of the attack's power and half of the
/// body's, so the point is at -7 dB across and 4 dB up. The right
/// microphone is read at the left one's onset and pitch.
#[test]
fn a_held_note_is_placed_by_its_upper_band() {
    let spectra = Spectra::new();
    let low = tone(500.0, |_| 1.0);
    let x = sum(&low, &tone(3000.0, |t| if t < 0.1 { 0.5 } else { 1.0 }));
    let left = point(&spectra, &x, false, 500.0, None).unwrap();
    assert!((left.x - 10.0 * 0.2_f64.log10()).abs() < 0.0005, "{left:?}");
    assert!((left.y - 10.0 * 2.5_f64.log10()).abs() < 0.0005);
    let right = point(&spectra, &sum(&low, &tone(3000.0, |_| 0.5)), false, 500.0, Some(&left)).unwrap();
    assert_eq!((right.onset, right.pitch), (left.onset, left.pitch));
    assert!(right.y.abs() < 0.0005);
    assert!(point(&spectra, &low, false, 500.0, None).unwrap().limited);
}

/// Silence, a short sound, and a sample that is not a number have no place.
#[test]
fn a_sound_that_cannot_be_measured_has_no_place() {
    let spectra = Spectra::new();
    let low = tone(500.0, |_| 1.0);
    for bad in [vec![0.0; RATE], low[..3000].to_vec(), vec![f64::NAN; RATE]] {
        assert!(point(&spectra, &bad, false, 500.0, None).is_err());
    }
}

/// A bar is placed by its levels: the attack 6 dB over the body, the tail
/// 20 dB under it, even with the upper band on its floor.
#[test]
fn a_bar_is_placed_by_its_decay() {
    let spectra = Spectra::new();
    let x = tone(500.0, |t| {
        if t < 0.04 {
            1.0
        } else if t < 0.4 {
            0.5
        } else {
            0.05
        }
    });
    let p = point(&spectra, &x, true, 500.0, None).unwrap();
    assert_eq!(p.body, -45.0);
    assert!(!p.limited);
    assert!((p.x - 20.0 * 2.0_f64.log10()).abs() < 1e-6, "{p:?}");
    assert!((p.y + 20.0).abs() < 1e-6);
    let dead = tone(500.0, |t| if t < 0.4 { 0.5 } else { 0.0 });
    assert!(
        point(&spectra, &dead, true, 500.0, None)
            .unwrap_err()
            .0
            .contains("tail")
    );
}

/// The made-up map holds a preview for each of its 20 points, all lined up
/// at 160 ms, and points at nothing outside its own file.
#[test]
fn the_made_up_map_holds_all_its_previews() {
    let folder = tempfile::tempdir().unwrap();
    let mut info = Map::new();
    info.insert("revision".into(), json!({ "commit": "test" }));
    let page = std::fs::read_to_string(demo(folder.path(), &info, &Spectra::new()).unwrap()).unwrap();
    assert!(page.contains("default-src 'none'"));
    assert!(!page.contains("src=\"http") && !page.contains("href=\"http"));
    let data: Value = serde_json::from_str(&std::fs::read_to_string(folder.path().join("map.json")).unwrap()).unwrap();
    let points: Vec<&Value> = data["notes"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|n| {
            n["refs"]
                .as_array()
                .unwrap()
                .iter()
                .chain(n["models"].as_array().unwrap())
        })
        .collect();
    let clips: Vec<u64> = points.iter().map(|p| p["clip"].as_u64().unwrap()).collect();
    assert_eq!(clips, (0..20).collect::<Vec<_>>());
    assert_eq!(page.matches("data:audio/wav;base64,").count(), 20);
    for p in &points {
        assert_eq!(p["onset"].as_u64().unwrap() + p["pad"].as_u64().unwrap(), 7680);
    }
    // More of the upper partial after it settles puts a point higher.
    assert!(points[7]["y"].as_f64().unwrap() < points[9]["y"].as_f64().unwrap());
    assert_eq!(data["study"]["commit"], "test");
    assert_eq!(points[1]["settings"]["start"], 8.0);
}
