//! The player, as the page uses it.

use super::*;
use std::path::PathBuf;

/// The rate of every test.
const RATE: f32 = 48_000.0;

/// The text of a patch of the library.
fn library(stem: &str) -> String {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches");
    std::fs::read_to_string(folder.join(format!("{stem}.ron"))).unwrap()
}

/// The loudest sample of `blocks` blocks.
fn peak(player: &mut Player, blocks: usize) -> f32 {
    (0..blocks)
        .flat_map(|_| *player.run())
        .fold(0.0, |peak, sample| peak.max(sample.abs()))
}

/// The part of the site's own list that describes the live player: the
/// patch's file name, then its sliders.
fn featured() -> (String, String) {
    let list = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../site/src/lib/featured.json");
    let list = std::fs::read_to_string(list).unwrap();
    let section = after(&list, "\"player\"").to_string();
    (quoted(after(&section, "\"stem\":")), section)
}

/// What follows `key` in `text`.
fn after<'a>(text: &'a str, key: &str) -> &'a str {
    text.split_once(key).unwrap().1
}

/// The first quoted word of `text`.
fn quoted(text: &str) -> String {
    text.split('"').nth(1).unwrap().to_string()
}

/// The website's patch sounds with nobody playing it, in both channels.
#[test]
fn the_websites_patch_plays_itself() {
    let mut player = Player::open(&library(&featured().0), RATE).unwrap();
    let (mut left, mut right) = (0.0f32, 0.0f32);
    for _ in 0..1500 {
        let (l, r) = player.run().split_at(BLOCK);
        left = l.iter().fold(left, |peak, sample| peak.max(sample.abs()));
        right = r.iter().fold(right, |peak, sample| peak.max(sample.abs()));
    }
    assert!(left > 0.05 && right > 0.05, "left {left}, right {right}");
    assert!(left <= 1.0 && right <= 1.0, "left {left}, right {right}");
}

/// Every slider of the website names a parameter that its patch has. A change
/// to the patch or to a parameter's name fails here, not in a visitor's
/// browser. The names are read from the site's own list.
#[test]
fn the_websites_sliders_are_in_its_patch() {
    let (stem, section) = featured();
    let mut player = Player::open(&library(&stem), RATE).unwrap();
    let controls: Vec<&str> = section.split("\"module\":").skip(1).collect();
    assert!(!controls.is_empty());
    for control in controls {
        let digits: String = control.trim().chars().take_while(char::is_ascii_digit).collect();
        let param = quoted(after(control, "\"param\":"));
        let module = digits.parse().unwrap();
        assert!(player.control(module, &param).is_some(), "{module} {param}");
    }
}

/// A slider changes the sound, and its value reads in the app's words.
#[test]
fn a_control_turns_while_the_patch_plays() {
    let mut player = Player::open(&library("drifting-bed"), RATE).unwrap();
    let drone = player.control(36, "gain").unwrap();
    let cutoff = player.control(11, "cutoff").unwrap();
    assert_eq!(player.value_text(cutoff).unwrap(), "900 Hz");
    player.turn(cutoff, 0.2);
    assert_eq!(player.value_text(cutoff).unwrap(), "79.6 Hz");
    let before = peak(&mut player, 400);
    player.turn(drone, 1.0);
    assert!(player.position(drone).unwrap() > 0.99);
    let after = peak(&mut player, 400);
    assert!(after > before, "{after} is not over {before}");
}

/// Text that is no patch is refused with a reason, and an unknown control is
/// not found. Neither stops the page.
#[test]
fn what_is_not_there_is_refused() {
    assert!(!Player::open("not a patch", RATE).err().unwrap().is_empty());
    let mut player = Player::open(&library("sine"), RATE).unwrap();
    assert_eq!(player.control(999, "gain"), None);
    player.turn(7, 0.5);
    player.turn(7, f32::NAN);
    assert_eq!(player.position(7), None);
}

/// Rounding keeps three digits at any size, and zero.
#[test]
fn values_round_to_three_digits() {
    for (value, rounded) in [
        (79.621_44, 79.6),
        (20_000.0, 20_000.0),
        (0.004_567, 0.004_57),
        (0.0, 0.0),
        (-1.2345, -1.23),
    ] {
        assert_eq!(three_digits(value), rounded);
    }
}

/// Every featured patch of the library, and of the ones kept outside it in
/// `examples/held`, opens in the player and sounds within its first ten seconds,
/// with nobody playing it. The site gives each a Play button, so
/// one that does not open fails here, not in a visitor's browser.
#[test]
fn every_featured_patch_plays_itself() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut featured = 0;
    let folders = ["patch-library/patches", "examples/held"].iter();
    for entry in folders.flat_map(|f| std::fs::read_dir(folder.join(f)).unwrap()) {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        // The flag as the patch itself reads it, however the file is laid out.
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let patch = Patch::from_ron(&text).unwrap_or_else(|error| panic!("{name}: {error}"));
        if !patch.metadata.featured {
            continue;
        }
        featured += 1;
        let mut player = Player::open(&text, RATE).unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let blocks = (10.0 * RATE) as usize / BLOCK;
        let loudest = peak(&mut player, blocks);
        assert!(loudest > 0.01 && loudest <= 1.0, "{name}: {loudest}");
    }
    assert!(featured >= 18, "only {featured} featured patches");
}

/// Only the guide host plays the missing input. The identical patch stays
/// silent when opened as a library patch. No hardware is involved.
#[test]
fn guide_examples_supply_their_own_input() {
    for guide in [
        include_str!("../../../../docs/modules/core.io.midi-note.md"),
        include_str!("../../../../docs/modules/core.io.key-state.md"),
        include_str!("../../../../docs/modules/core.io.audio-in.md"),
        include_str!("../../../../docs/modules/core.control.keyboard.md"),
        include_str!("../../../../docs/modules/core.logic.memory.md"),
    ] {
        let patch = kudelma_core::example_in(guide).unwrap().unwrap();
        let name = guide.lines().next().unwrap();
        let mut library = Player::open(patch, RATE).unwrap();
        assert_eq!(peak(&mut library, 20), 0.0, "{name}");
        let mut example = Player::prepare(patch, RATE, true).unwrap();
        assert!(peak(&mut example, 250) > 0.01, "{name}");
    }
}

/// The panel and the live example show choice names and the same unit of time.
#[test]
fn all_pass_reads_choices_and_milliseconds() {
    let patch = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.filter.all-pass@1")])"#;
    let mut player = Player::open(patch, RATE).unwrap();
    let quality = player.control(1, "quality").unwrap();
    let time = player.control(1, "time").unwrap();
    assert_eq!(player.value_text(time).as_deref(), Some("10.0 ms"));
    assert_eq!(player.value_text(quality).as_deref(), Some("Standard"));
    player.turn(quality, 1.0);
    assert_eq!(player.value_text(quality).as_deref(), Some("High"));
}
