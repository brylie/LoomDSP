//! Tests for the rows of voices: what is written is what is read back.

use super::*;

/// The words of `rows`.
fn words(rows: &VoiceRows) -> [u32; VOICE_WORDS] {
    let mut words = [0; VOICE_WORDS];
    rows.write(&mut words);
    words
}

/// Every one of 16 voices comes back with its pitch, its held state and its
/// count of starts, and so does which one the module follows.
#[test]
fn what_is_written_is_read_back() {
    let mut rows = VoiceRows::default();
    rows.set_count(MAX_VOICES);
    for voice in 0..MAX_VOICES {
        for _ in 0..=voice {
            rows.start(voice, voice as f32 / 12.0);
        }
        if voice % 2 == 1 {
            rows.end(voice);
        }
    }
    for followed in [Followed::None, Followed::One(0), Followed::One(15), Followed::Every] {
        rows.set_followed(followed);
        let cells = VoiceCells::read(&words(&rows));
        assert_eq!(cells.followed, followed);
        assert_eq!(cells.held(), MAX_VOICES / 2);
        assert_eq!(cells.voices.len(), MAX_VOICES);
        for (voice, cell) in cells.voices.iter().enumerate() {
            let expected = VoiceCell {
                held: voice % 2 == 0,
                starts: voice as u32 + 1,
                pitch: Some(voice as f32 / 12.0),
            };
            assert_eq!(*cell, expected, "voice {voice}");
        }
    }
}

/// A note that starts and ends between two reads changes the read-out,
/// though the voice is up both times.
#[test]
fn a_short_note_is_not_missed() {
    let mut rows = VoiceRows::default();
    rows.set_count(1);
    let (before, version) = (VoiceCells::read(&words(&rows)), rows.version());
    rows.start(0, f32::NAN);
    rows.end(0);
    let after = VoiceCells::read(&words(&rows));
    assert_ne!(rows.version(), version);
    assert!(!after.voices[0].held);
    assert_eq!(after.voices[0].pitch, None);
    assert_eq!(after.voices[0].starts, before.voices[0].starts + 1);
}

/// The version moves only on a change, and a voice that goes and comes back
/// has no note from before.
#[test]
fn only_a_change_is_new() {
    let mut rows = VoiceRows::default();
    rows.set_count(2);
    rows.set_followed(Followed::Every);
    rows.start(1, 0.0);
    let version = rows.version();
    rows.set_count(2);
    rows.set_followed(Followed::Every);
    assert_eq!(rows.version(), version);
    rows.set_count(1);
    rows.set_count(2);
    let fresh = VoiceCells::read(&words(&rows)).voices[1];
    assert_eq!((fresh.held, fresh.starts, fresh.pitch), (false, 0, None));
    let version = rows.version();
    rows.clear();
    assert_ne!(rows.version(), version, "a reset is read");
    assert_eq!(VoiceCells::read(&words(&rows)), VoiceCells::default());
}

/// Words from before the module ran, or too few of them, give no voices.
#[test]
fn no_words_are_no_voices() {
    assert_eq!(VoiceCells::read(&[0; VOICE_WORDS]), VoiceCells::default());
    assert_eq!(VoiceCells::read(&[]), VoiceCells::default());
    assert_eq!(VoiceCells::read(&[4, 1]), VoiceCells::default());
}
