//! Tests for Chord Parts' sort: by pitch, lowest first, with equal pitches
//! in voice order and non-finite pitches left out.

use super::*;

/// The voices of `sorted`, lowest pitch first.
fn voices(sorted: &Sorted) -> Vec<usize> {
    (0..MAX_VOICES)
        .map_while(|rank| sorted.get(rank))
        .map(|(_, voice)| voice)
        .collect()
}

/// Pitches added in any order come out lowest first.
#[test]
fn notes_come_out_lowest_first() {
    let mut sorted = Sorted::new();
    for (voice, pitch) in [(0, 0.3), (1, 0.1), (2, 0.4), (3, 0.2)] {
        sorted.add(pitch, voice);
    }
    assert_eq!(voices(&sorted), [1, 3, 0, 2]);
    assert_eq!(sorted.get(0), Some((0.1, 1)));
    assert_eq!(sorted.get(4), None);
}

/// Two equal pitches keep the order of their voices, so a doubled note
/// never swaps parts from one frame to the next.
#[test]
fn equal_pitches_keep_their_voice_order() {
    let mut sorted = Sorted::new();
    for (voice, pitch) in [(0, 0.2), (1, 0.1), (2, 0.2), (3, 0.1)] {
        sorted.add(pitch, voice);
    }
    assert_eq!(voices(&sorted), [1, 3, 0, 2]);
}

/// A NaN or infinite pitch is not a note.
#[test]
fn a_non_finite_pitch_is_left_out() {
    let mut sorted = Sorted::new();
    sorted.add(f32::NAN, 0);
    sorted.add(0.1, 1);
    sorted.add(f32::INFINITY, 2);
    sorted.add(f32::NEG_INFINITY, 3);
    assert_eq!(voices(&sorted), [1]);
}

/// The store holds every voice a bundle can have, and no more: of 18
/// voices added from the top down, the first 16 (voices 17 to 2) stay.
#[test]
fn the_store_holds_sixteen_voices() {
    let mut sorted = Sorted::new();
    for voice in (0..MAX_VOICES + 2).rev() {
        sorted.add(voice as f32 * 0.01, voice);
    }
    assert!(sorted.get(MAX_VOICES - 1).is_some(), "the store is full");
    assert_eq!(sorted.get(0).map(|(_, voice)| voice), Some(2));
    assert_eq!(sorted.get(MAX_VOICES - 1).map(|(_, voice)| voice), Some(MAX_VOICES + 1));
}
