use super::*;
use std::cell::Cell;

/// Some audio, different for each `seed`.
fn audio(seed: f32, frames: usize) -> Buffer {
    let samples = (0..frames).map(|frame| seed * (frame as f32 * 0.01).sin()).collect();
    Buffer::new(vec![samples], 48_000.0)
}

/// The bytes belong to their audio, whatever handle has it, and to no other.
/// A copy of the store is the same store, and audio that is gone takes its
/// bytes along.
#[test]
fn bytes_stay_with_their_audio() {
    let (one, other) = (audio(0.5, 8), audio(0.5, 8));
    let store = EncodedAudio::default();
    store.clone().put(one.source(), Arc::new(vec![1, 2, 3]));
    assert_eq!(store.of(one.source()).as_deref(), Some(&vec![1, 2, 3]));
    assert_eq!(store.size_of(&one.with_slices(vec![2])), 3);
    assert!(store.of(other.source()).is_none());
    assert_eq!(store.size_of(&other), 0);

    store.put(other.source(), Arc::new(vec![4]));
    drop(one);
    store.tidy();
    assert_eq!(store.held().len(), 1);
    assert_eq!(store.size_of(&other), 1);
    store.forget(other.source());
    assert_eq!(store.size_of(&other), 0);
}

/// The files that hold audio are there after its bytes were let go, each once,
/// the newest first.
#[test]
fn the_newest_file_is_first() {
    let audio = audio(0.5, 8);
    let store = EncodedAudio::default();
    store.put(audio.source(), Arc::new(vec![1]));
    let (one, two) = (Digest::of(b"one"), Digest::of(b"two"));
    for (path, digest) in [("a", one), ("b", one), ("a", two)] {
        store.is_in(audio.source(), Path::new(path), digest);
    }
    store.forget(audio.source());
    let files = store.files(audio.source());
    let files: Vec<_> = files.iter().map(|file| (file.path.as_path(), file.digest)).collect();
    assert_eq!(files, [(Path::new("a"), two), (Path::new("b"), one)]);
}

/// Encoding asks between two chunks whether to stop, and gives up at any of
/// them.
#[test]
fn encoding_stops_between_chunks() {
    let audio = audio(0.5, 3 * CHUNK_FRAMES + 1);
    for most in 0..4 {
        let asked = Cell::new(0);
        let stop = || asked.replace(asked.get() + 1) == most;
        assert_eq!(encode(audio.source(), &stop).unwrap_err(), LoadError::Stopped);
    }
    let asked = Cell::new(0);
    let stop = || asked.replace(asked.get() + 1) == 4;
    assert!(encode(audio.source(), &stop).is_ok());
    assert_eq!(asked.get(), 4);
}

/// Audio with no samples is an error, and no panic.
#[test]
fn audio_with_no_samples_is_not_encoded() {
    assert_eq!(
        encode(audio(0.5, 0).source(), &|| false).unwrap_err(),
        LoadError::Failed
    );
}
