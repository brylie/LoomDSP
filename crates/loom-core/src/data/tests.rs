use super::*;
use crate::descriptor::{BufferSpec, DataDefault};

/// A slot that holds one second of mono audio.
fn slot(frame_length: Option<u32>) -> DataSlotSpec {
    DataSlotSpec {
        name: "audio",
        label: "Audio",
        description: "A test slot.",
        kind: DataKind::Buffer(BufferSpec {
            channels: 1,
            max_seconds: 1.0,
            frame_length,
        }),
        saved: true,
        default: DataDefault::Empty,
    }
}

/// `frames` frames of mono audio at 48 kHz, as slot data.
fn audio(frames: usize) -> SlotData {
    SlotData::Buffer(Arc::new(Buffer::new(vec![vec![0.5; frames]], 48_000.0)))
}

/// Audio the patch names, not in memory.
fn named() -> SlotData {
    SlotData::File(Arc::new(AudioFile {
        file: "Song.audio/a-6-audio.1.wav".into(),
        frame_length: None,
        slices: Vec::new(),
        base: None,
    }))
}

/// A refused value names the module and the slot.
#[test]
fn a_value_must_fit_its_slot() {
    let spec = slot(None);
    assert!(SlotData::Empty.check(&spec, ModuleId(6)).is_ok());
    assert!(named().check(&spec, ModuleId(6)).is_ok());
    assert!(audio(48_000).check(&spec, ModuleId(6)).is_ok());
    let error = audio(48_001).check(&spec, ModuleId(6)).unwrap_err();
    assert!(
        matches!(error, LoomError::DataDoesNotFit { module: ModuleId(6), ref slot, .. } if slot == "audio"),
        "{error}"
    );
}

/// The engine gets audio it can read as it is, and the default otherwise.
#[test]
fn the_engine_gets_only_audio_at_its_rate() {
    let value = audio(480);
    assert_eq!(value.for_engine(&slot(None), 48_000.0), value);
    assert_eq!(value.for_engine(&slot(None), 44_100.0), SlotData::Empty);
    assert_eq!(
        value.for_engine(&slot(Some(48)), 44_100.0),
        value,
        "frames have no rate"
    );
    assert_eq!(named().for_engine(&slot(None), 48_000.0), SlotData::Empty);
}

/// Audio is the same when it is one allocation, not when it sounds the same.
#[test]
fn values_are_compared_by_identity() {
    let first = audio(4);
    assert_eq!(first, first.clone());
    assert_ne!(first, audio(4));
    assert_ne!(first, SlotData::Empty);
    assert_eq!(named(), named(), "a name is compared by its text");
}
