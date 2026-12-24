//! Tests of the fixed study: its recordings, its grid, and its choice.

use super::*;

/// A pair of marimba settings in the lab's own units: hardness in percent,
/// and the ring as a factor.
fn bar(hardness: f64, ring: f64) -> Controls {
    [("hardness", hardness), ("ring", ring)]
}

/// The list names fifteen different recordings by file name alone, each with a
/// full hash, a source that ends in that name, and a known role.
#[test]
fn the_list_names_fifteen_local_recordings() {
    let files = recordings();
    let hashes: std::collections::BTreeSet<&str> = files.iter().map(|r| r.sha256.as_str()).collect();
    assert_eq!(hashes.len(), 15);
    for item in &files {
        assert!(item.sha256.len() == 64 && item.sha256.chars().all(|c| matches!(c, 'a'..='f' | '0'..='9')));
        assert_eq!(
            Path::new(&item.file).file_name().unwrap().to_str(),
            Some(item.file.as_str())
        );
        assert!(item.source.ends_with(&format!("/{}", item.file)));
        assert!(["development", "reserve", "alternate string", "other mallet"].contains(&item.split.as_str()));
        assert!(!item.credit.is_empty() && item.terms.starts_with("https://"));
    }
    for family in ["marimba", "violin"] {
        for (note, _) in pitches(family) {
            assert!(
                files.iter().any(|r| r.id == format!("{family}{note}")),
                "{family}{note}"
            );
        }
    }
}

/// The grid is nine coarse pairs, the review's own first, then four pairs
/// around the best one.
#[test]
fn the_grid_is_nine_pairs_then_four_around_the_best() {
    for family in ["marimba", "violin"] {
        let first = grid(family, None);
        assert_eq!(first.len(), 9);
        assert_eq!(grid(family, Some(&first[0])).len(), 4);
    }
    assert_eq!(grid("violin", None)[0], [("weight", 40.0), ("place", 10.0)]);
    assert_eq!(
        grid("violin", Some(&[("weight", 40.0), ("place", 10.0)]))[0],
        [("weight", 32.5), ("place", 8.0)]
    );
    assert_eq!(grid("marimba", Some(&bar(50.0, 1.0)))[3], bar(62.5, 1.1329));
}

/// The choice is the lowest mean of exactly two rows, the first of equals.
#[test]
fn the_choice_is_the_lowest_mean_of_two_rows() {
    assert_eq!(choose(&[vec![1.0, 0.0], vec![0.0, 1.0]]).unwrap().0, 0);
    assert_eq!(
        choose(&[vec![3.0, 1.0, 2.0], vec![3.0, 1.0, 0.0]]).unwrap(),
        (1, vec![3.0, 1.0, 1.0])
    );
    assert!(choose(&[vec![1.0], vec![2.0], vec![3.0]]).is_err());
    assert!(choose(&[vec![1.0], vec![f64::NAN]]).is_err());
    assert!(choose(&[vec![1.0, 2.0], vec![1.0]]).is_err());
}

/// A scene holds each setting on a line of its own, and a violin's bow
/// turns at its end.
#[test]
fn a_scene_holds_each_setting_on_a_line() {
    let lines = scene_lines(&settings_of("violin", &[("weight", 47.5), ("place", 10.0)]));
    assert_eq!(lines, vec!["bow = Turns at its end", "place = 10.0", "weight = 47.5"]);
    assert_eq!(scene_lines(&settings_of("marimba", &bar(50.0, 0.7))).len(), 2);
    assert!((hz_of(69) - 440.0).abs() < 1e-9 && (hz_of(76) - 659.255).abs() < 0.001);
}

/// One note is rendered with its scene and its sound next to each other,
/// and the record says which settings made it.
#[test]
fn a_render_is_kept_with_its_scene() {
    let folder = tempfile::tempdir().unwrap();
    let take = render(folder.path(), "marimba", "C4", 60, 0, &grid("marimba", None)[0], 0.5).unwrap();
    assert_eq!(take.x.len(), 110_400);
    assert!(take.x.iter().any(|v| v.abs() > 0.01));
    assert_eq!(take.meta["scene"], "marimba-C4-0.scene");
    assert_eq!(take.meta["filename"], "marimba-C4-0.wav");
    assert_eq!(
        take.meta["settings"],
        Value::Object(settings_of("marimba", &bar(50.0, 1.0)))
    );
    assert_eq!(take.meta["settings"]["ring"], 1.0);
    assert_eq!(
        take.meta["scene_hash"],
        json!(digest(&folder.path().join("marimba-C4-0.scene")).unwrap())
    );
    let scene = std::fs::read_to_string(folder.path().join("marimba-C4-0.scene")).unwrap();
    assert!(scene.contains("note = 0.1 0.5 261.625565 1"), "{scene}");
}
