//! Tests for a chain face's words (module-faces.md, The chain form).

use super::*;

/// Notes are named by their nearest semitone, with cents only past 5, and
/// with the true minus sign in the cents and in a low octave.
#[test]
fn notes_are_named_by_their_nearest_semitone() {
    assert_eq!(note_name(0), "C4");
    assert_eq!(note_name(700), "G4");
    assert_eq!(note_name(704), "G4");
    assert_eq!(note_name(712), "G4 +12¢");
    assert_eq!(note_name(-100), "B3");
    assert_eq!(note_name(1240), "C5 +40¢");
    assert_eq!(note_name(1260), "C#5 \u{2212}40¢");
    assert_eq!(note_name(-6000), "C\u{2212}1");
}

/// An empty register says so, and a module before its first step waits.
#[test]
fn an_empty_register_says_so() {
    let empty = ChainState {
        empty: true,
        ..ChainState::default()
    };
    let words = words(&empty, 1);
    assert_eq!(words.readout, "No scale notes in this range");
    assert!(words.picture.empty.is_some());
    let first = super::words(&ChainState::default(), 1);
    assert_eq!(first.readout, "Waiting for the first step");
    assert!(first.picture.empty.is_none());
    let mut waiting = ChainState {
        notes: 3,
        ..ChainState::default()
    };
    waiting.cents[..3].copy_from_slice(&[0, 200, 400]);
    let words = super::words(&waiting, 1);
    assert_eq!(words.readout, "Waiting for the first step");
    assert!(words.picture.arcs.is_empty());
}

/// Playing, the readout names the note now and its largest next-note
/// chances; the bright arcs are those chances, and a chance below 2% is
/// not drawn.
#[test]
fn playing_names_the_next_notes_by_chance() {
    let mut state = ChainState {
        notes: 4,
        now: Some(1),
        ..ChainState::default()
    };
    state.cents[..4].copy_from_slice(&[0, 200, 400, 700]);
    state.chances[..4].copy_from_slice(&[300, 150, 540, 10]);
    let words = words(&state, 4);
    assert_eq!(words.readout, "D4, next: E4 54%, C4 30%, D4 15% · voice 1 of 4");
    assert!(words.picture.dots[1].now);
    let bright: Vec<_> = words.picture.arcs.iter().filter(|a| a.bright).map(|a| a.to).collect();
    assert_eq!(bright, [0, 1, 2]);
    assert_eq!(words.picture.now_name.as_deref(), Some("D4"));
}

/// Learned moves are dim arcs by their share of the moves out of their
/// note, and the note heard has its ring only while learning.
#[test]
fn learned_moves_are_dim_arcs() {
    let mut state = ChainState {
        notes: 3,
        heard: Some(2),
        learning: true,
        ..ChainState::default()
    };
    state.cents[..3].copy_from_slice(&[0, 200, 400]);
    state.counts[0][1] = 3;
    state.counts[0][2] = 1;
    let words = words(&state, 1);
    let dim: Vec<_> = words
        .picture
        .arcs
        .iter()
        .filter(|a| !a.bright)
        .map(|a| (a.from, a.to, a.share))
        .collect();
    assert_eq!(dim, [(0, 1, 0.75), (0, 2, 0.25)]);
    assert!(words.picture.dots[2].heard);
    assert_eq!(words.picture.chip.as_deref(), Some("Learning"));
    state.learning = false;
    assert!(!super::words(&state, 1).picture.dots[2].heard);
}
