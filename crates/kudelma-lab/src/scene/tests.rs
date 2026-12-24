//! Reading scene files.

use super::*;

/// What reading `text` says is wrong.
fn problem(text: &str) -> String {
    Scene::parse(text).unwrap_err().to_string()
}

/// A whole scene: settings, an LFO, notes, comments, and a choice by name.
#[test]
fn a_scene_is_read() {
    let scene = Scene::parse(
        "# a comment\n\nseconds = 2\ninstrument = viola\nspeed = -0.1\nlfo = weight 2 0.5\nnote = 0 1 196\n  note = 1 0.5 220.5  \n",
    )
    .unwrap();
    assert_eq!(catalogue()[scene.instrument].id, "viola");
    assert_eq!((scene.seconds, scene.controls[0]), (2.0, -0.1));
    let force = Lfo {
        control: 1,
        hz: 2.0,
        depth: 0.5,
    };
    assert_eq!(scene.lfo, Some(force));
    assert_eq!(scene.notes.len(), 2);
    assert_eq!(scene.notes[1].hz, 220.5);
    let solid = Scene::parse("instrument = modal-resonator\nbody = mEMBRANE").unwrap();
    assert_eq!(solid.controls[0], 3.0);
}

/// Each mistake names its line and says what would be right.
#[test]
fn a_mistake_names_its_line() {
    assert_eq!(problem("seconds = 1"), "the scene names no instrument");
    assert!(problem("instrument = kazoo").starts_with("line 1: the lab has no \"kazoo\". It has violin"));
    let after = |line: &str| problem(&format!("instrument = viola\n{line}"));
    assert_eq!(after("hello"), "line 2: a line is a name, \"=\", and a value");
    assert!(after("force = 1").contains("It has speed, weight"));
    assert!(after("speed = 2").contains("goes from -0.6 to 0.6 m/s, not 2"));
    assert!(after("speed = fast").contains("is a number"));
    assert!(after("speed = NaN").contains("is a number"));
    for line in [
        "lfo = speed",
        "lfo = speed 1",
        "lfo = speed 1 7",
        "lfo = x 1 0.5",
        "note = 1 2",
        "note = -1 2 100",
        "note = 0 1 5",
        "seconds = 0",
        "seconds = 1e9",
    ] {
        assert!(after(line).starts_with("line 2: "), "{line}");
    }
    assert!(problem("instrument = modal-resonator\nbody = jelly").contains("String, Bar"));
}

/// A note that starts where another ends goes on with its voice. One that
/// overlaps, or comes while the last still rings, gets another.
#[test]
fn notes_share_voices_when_they_can() {
    let voices = |notes: &str| Scene::parse(&format!("instrument = reed\n{notes}")).unwrap().voices();
    assert_eq!(voices("note = 0 1 100\nnote = 1 1 110"), [0, 0]);
    assert_eq!(voices("note = 0 1 100\nnote = 0.5 1 110"), [0, 1]);
    assert_eq!(voices("note = 0 1 100\nnote = 1.5 1 110"), [0, 1]);
    assert_eq!(voices("note = 0 1 100\nnote = 2.5 1 110"), [0, 0]);
    assert_eq!(voices("note = 2 1 100\nnote = 0 2 110"), [0, 0]);
    let crowd = "note = 0 1 100\n".repeat(MOST_VOICES + 1);
    assert_eq!(
        problem(&format!("instrument = reed\n{crowd}")),
        "more than 16 notes of one instrument sound at once"
    );
}

/// The scenes in the repository can be read.
#[test]
fn the_scenes_in_the_repository_are_read() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/scenes");
    let mut count = 0;
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(Scene::parse(&text).is_ok(), "{}", path.display());
        count += 1;
    }
    assert!(count >= 2);
}

/// A scene can hold several instruments, each with its own settings, level,
/// random source, and notes, and is as long as its longest part.
#[test]
fn a_scene_holds_several_instruments() {
    let scene = Scene::parse(
        "seconds = 2\ninstrument = reed\nbreath = 60\nnote = 0 1 220 0.5\ninstrument = shaker\nlevel = -6\nseconds = 5\nrandom = beads 4 0.25\nnote = 1 1 220\n",
    )
    .unwrap();
    assert_eq!((scene.seconds, scene.level, scene.notes[0].velocity), (5.0, 0.0, 0.5));
    let [other] = &scene.others[..] else {
        panic!("{scene:?}")
    };
    assert_eq!(catalogue()[other.instrument].id, "shaker");
    assert_eq!((other.level, other.notes[0].velocity), (-6.0, 1.0));
    let beads = Lfo {
        control: 1,
        hz: 4.0,
        depth: 0.25,
    };
    assert_eq!((other.random, other.lfo, scene.random), (Some(beads), None, None));
    let bad = "instrument = reed\nnote = 0 1 220\ninstrument = shaker\nbreath = 1";
    assert!(problem(bad).starts_with("line 4: shaker has no \"breath\""));
    assert!(problem("instrument = reed\nlevel = 40").contains("-60 to 12 dB"));
    assert!(problem("instrument = reed\nnote = 0 1 220 2").contains("velocity from 0 to 1"));
}

/// Each part of a scene has voices of its own, so an ensemble can have more
/// notes at once than one instrument.
#[test]
fn each_part_has_its_own_voices() {
    let part = format!("instrument = reed\n{}", "note = 0 1 100\n".repeat(MOST_VOICES));
    let scene = Scene::parse(&(part.clone() + &part)).unwrap();
    assert_eq!(scene.notes.len() + scene.others[0].notes.len(), 2 * MOST_VOICES);
}
