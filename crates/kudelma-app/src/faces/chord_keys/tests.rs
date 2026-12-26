//! Tests for Chord's keyboard face in the app: its width, where it starts,
//! and which keys are lit (module-faces.md, The chord keyboard). Every
//! expected value is worked out by hand from the rules.

use super::*;

/// The pitch of `semitones` above middle C.
fn at(semitones: i32) -> f32 {
    semitones as f32 / 120.0
}

/// A chord of these keys, in semitones from middle C, rooted on the first.
fn chord(keys: &[i32]) -> ChordKeysState {
    let mut pitches = [0.0; 4];
    for (slot, &key) in pitches.iter_mut().zip(keys) {
        *slot = at(key);
    }
    ChordKeysState {
        root: at(keys[0]),
        notes: keys.len(),
        pitches,
    }
}

/// W is the smallest whole number from 2 with 12 × W ≥ S + 11, at most 6:
/// S 0 and 13 fit two octaves (24 ≥ 24), S 14 needs three (36 ≥ 25), S 61
/// needs six (72 ≥ 72), and S 100 is held at six.
#[test]
fn the_width_follows_the_span() {
    assert_eq!(octaves_for(0), 2);
    assert_eq!(octaves_for(13), 2);
    assert_eq!(octaves_for(14), 3);
    assert_eq!(octaves_for(25), 3);
    assert_eq!(octaves_for(26), 4);
    assert_eq!(octaves_for(61), 6);
    assert_eq!(octaves_for(100), 6);
}

/// A pitch lights its nearest key: 170 cents is D, 149 is C#.
#[test]
fn a_pitch_lights_its_nearest_key() {
    assert_eq!(key_of(170.0 / 12_000.0), 2);
    assert_eq!(key_of(149.0 / 12_000.0), 1);
    assert_eq!(key_of(-1_260.0 / 12_000.0), -13);
}

/// The keyboard stays where it is while every note and R are on it, and
/// otherwise moves to the C at or under the lowest of them: C major on C4
/// fits two octaves from C3; on C5 it moves to C5; a B flat 2 under C3
/// moves it down to C2.
#[test]
fn the_keyboard_moves_only_when_a_note_leaves() {
    assert_eq!(first_c(START, 2, &chord(&[0, 4, 7])), START);
    assert_eq!(first_c(START, 2, &chord(&[12, 16, 19])), 12);
    assert_eq!(first_c(START, 2, &chord(&[-14, -10, -7])), -24);
    assert_eq!(first_c(START, 2, &ChordKeysState::default()), START);
}

/// The keyboard ends on a C, so a chord of span 13 from a B fits its
/// two octaves: B3 to C5, from C3, lights the first B and the closing C.
#[test]
fn the_closing_c_holds_the_top_note() {
    let state = chord(&[-1, 12]);
    assert_eq!(octaves_for(span(&state)), 2);
    assert_eq!(first_c(START, 2, &state), START);
    let keys = picture(&state, 2, START);
    assert_eq!(keys.lit, [11, 24]);
    assert_eq!(keys.c_names, ["C3", "C4", "C5"]);
}

/// R stays on the keys where the notes leave room. B major in first
/// inversion on a B4 root plays D#5, F#5 and B5: from C3 neither the notes
/// nor R fit, and starting at C4, under R, holds them all, where C5, under
/// the lowest note, would leave R off.
#[test]
fn the_keyboard_keeps_r_when_the_notes_allow() {
    let mut state = chord(&[15, 18, 23]);
    state.root = at(11);
    assert_eq!(first_c(START, 2, &state), 0);
    assert_eq!(picture(&state, 2, 0).root, Some(ChordRootMark::On(11)));
}

/// When R and the notes cannot all fit, the notes win and R stands at the
/// end past its root, with an arrow: notes C6 to C8 on a C4 root, on three
/// octaves, start at C6 and put R at the left end.
#[test]
fn the_notes_come_before_r() {
    let mut state = chord(&[24, 36, 48]);
    state.root = at(0);
    assert_eq!(first_c(START, 3, &state), 24);
    assert_eq!(picture(&state, 3, 24).root, Some(ChordRootMark::Below));
    let mut high = chord(&[-24, -20, -17]);
    high.root = at(30);
    assert_eq!(picture(&high, 2, -24).root, Some(ChordRootMark::Above));
}

/// With no modulation the width is the set values'; while one stands it
/// is the widest of the set values', the width shown, and the chord now's,
/// so it widens but never narrows.
#[test]
fn a_modulation_only_widens_the_keyboard() {
    let set = chord(&[0, 4, 7]);
    let wide = chord(&[0, 4, 7, 30]);
    assert_eq!(octaves_now(&set, &wide, Some(4), false), 2, "set values only");
    assert_eq!(octaves_now(&set, &wide, Some(3), true), 4, "widens: S 30 needs four");
    assert_eq!(octaves_now(&set, &set, Some(5), true), 5, "never narrows");
    assert_eq!(
        octaves_now(&set, &set, None, true),
        2,
        "a new tile starts from the set values"
    );
    // A folded note can widen the chord now past any set voicing: the
    // keyboard stops at six octaves.
    let folded = chord(&[-40, 0, 60]);
    assert_eq!(octaves_now(&set, &folded, Some(2), true), 6, "capped at six");
}

/// The lit keys are counted from the first C, and a note off the face
/// lights nothing; a root under the face puts R at the left end.
#[test]
fn the_picture_counts_keys_from_the_first_c() {
    let major = picture(&chord(&[0, 4, 7]), 2, START);
    assert_eq!(major.lit, [12, 16, 19]);
    assert_eq!(major.root, Some(ChordRootMark::On(12)));
    assert_eq!((major.octaves, major.first), (2, START));
    let off = picture(&chord(&[-20, 4, 40]), 2, START);
    assert_eq!(off.lit, [16]);
    assert_eq!(off.root, Some(ChordRootMark::Below));
    assert_eq!(
        picture(&ChordKeysState::default(), 2, START).root,
        None,
        "no chord, no R"
    );
}

/// The spoken line names the notes lowest first, in the Note Monitor's
/// form with a true minus under C0 but in the chord words' spelling, and a
/// chord with no notes says so.
#[test]
fn the_line_names_the_notes() {
    let words = || "C major, root position".to_string();
    let major = value("Chord keyboard".to_string(), words(), &chord(&[0, 4, 7]), 2, START);
    assert_eq!(major.line, "Chord keyboard C major, root position: C4, E4, G4.");
    let none = value(
        "Chord keyboard".to_string(),
        words(),
        &ChordKeysState::default(),
        2,
        START,
    );
    assert_eq!(none.line, "Chord keyboard C major, root position: no notes.");
    // The notes take the chord's spelling: E flat major plays Eb4, G4 and
    // Bb4, not D#4 and A#4.
    let flat = value(
        "Chord keyboard".to_string(),
        "Eb major".to_string(),
        &chord(&[3, 7, 10]),
        2,
        START,
    );
    assert_eq!(flat.line, "Chord keyboard Eb major: Eb4, G4, Bb4.");
    let low = value("Chord keyboard".to_string(), words(), &chord(&[-60, -56, -53]), 2, -60);
    assert_eq!(
        low.line,
        "Chord keyboard C major, root position: C\u{2212}1, E\u{2212}1, G\u{2212}1."
    );
}

/// The tile's last picture is the state the width and place come from; a
/// face of another kind gives none.
#[test]
fn the_shown_picture_is_the_tile_state() {
    let wide = value("Chord keyboard".to_string(), String::new(), &chord(&[0, 4, 7]), 3, -24);
    assert_eq!(shown(Some(&wide)), Some((3, -24)));
    assert_eq!(shown(Some(&FaceValue::default())), None);
    assert_eq!(shown(None), None);
}

/// A note past the keys lights none, and the line counts it: on two
/// octaves from C3, a note at C6 is off the keys.
#[test]
fn a_note_off_the_keys_is_said() {
    let wide = value(
        "Chord keyboard".to_string(),
        "C major".to_string(),
        &chord(&[0, 4, 24]),
        2,
        START,
    );
    assert!(wide.line.ends_with("C4, E4, C6, 1 note off the keys."), "{}", wide.line);
}

/// A cabled root is named by its nearest note, with its cents when it is
/// off by more than 1, and a true minus.
#[test]
fn a_cabled_root_says_its_cents() {
    assert_eq!(cabled_root(214.0 / 12_000.0), "D +14¢");
    assert_eq!(cabled_root(186.0 / 12_000.0), "D \u{2212}14¢");
    assert_eq!(cabled_root(201.0 / 12_000.0), "D");
    assert_eq!(cabled_root(-100.0 / 12_000.0), "B");
}

/// Before the engine has run a block, the read-out holds no notes, so the
/// face shows the set chord, not an empty keyboard: C major lights C4, E4
/// and G4, keys 12, 16 and 19 from C3.
#[test]
fn a_module_that_has_not_run_shows_its_set_chord() {
    let mut controller = kudelma_core::create_engine(
        kudelma_modules::registry(),
        kudelma_core::EngineConfig::with_sample_rate(48_000.0),
    )
    .controller;
    let id = controller.add_module(&kudelma_modules::pitch::CHORD).unwrap();
    let node = controller.graph().node(id).unwrap();
    let (_, face) = node.descriptor.face().unwrap();
    let now = now_value(&controller, (id, node, face), None);
    assert_eq!(now, set_value(face, node));
    let kudelma_canvas::FacePicture::ChordKeys(picture) = &now.picture else {
        panic!("not a chord keyboard");
    };
    assert_eq!(picture.lit, [12, 16, 19]);
}
