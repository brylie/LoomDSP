use super::*;
use crate::descriptor::DataDefault;

/// A slot that holds one second of mono audio, unless told otherwise.
fn slot(channels: usize, frame_length: Option<u32>) -> DataSlotSpec {
    DataSlotSpec {
        name: "audio",
        label: "Audio",
        description: "A test slot.",
        kind: DataKind::Buffer(BufferSpec {
            channels,
            max_seconds: 1.0,
            frame_length,
        }),
        saved: true,
        default: DataDefault::Empty,
    }
}

/// `channels` channels of `frames` samples, as slot data.
fn audio(channels: usize, frames: usize) -> SlotData {
    SlotData::Buffer(Arc::new(Buffer::new(vec![vec![0.5; frames]; channels], 48_000.0)))
}

/// A value must be of the slot's kind, size, and shape. Nothing else is
/// taken in, so the audio thread never checks.
#[test]
fn a_buffer_must_fit_its_slot() {
    let check = |data: SlotData, spec: DataSlotSpec| data.check(&spec, ModuleId(1), 48_000.0).is_ok();
    assert!(check(SlotData::Empty, slot(1, None)));
    assert!(check(audio(1, 48_000), slot(1, None)));
    assert!(check(audio(1, 10), slot(2, None)), "mono audio fits a stereo slot");
    assert!(!check(audio(1, 48_001), slot(1, None)));
    assert!(!check(audio(2, 10), slot(1, None)));
    assert!(!check(audio(1, 0), slot(1, None)));
    assert!(check(audio(1, 512), slot(1, Some(256))));
    assert!(!check(audio(1, 500), slot(1, Some(256))));
}

/// Changing slice points shares the samples, so it costs no audio memory.
#[test]
fn slices_do_not_copy_the_audio() {
    let buffer = Buffer::new(vec![vec![0.0; 100]], 48_000.0);
    let sliced = buffer.with_slices(vec![50, 10, 10, 100, 7]);
    assert_eq!(sliced.slices(), [7, 10, 50], "in order, once each, inside the audio");
    assert!(sliced.same_samples(&buffer));
    assert!(buffer.slices().is_empty());
    let many = buffer.with_slices((0..100).collect());
    assert_eq!(many.slices().len(), Buffer::MAX_SLICES);
}

/// Data is the same when it is one allocation, not when it sounds the same.
#[test]
fn values_are_compared_by_identity() {
    let first = audio(1, 4);
    assert!(first.same(&first.clone()));
    assert!(!first.same(&audio(1, 4)));
    assert!(!first.same(&SlotData::Empty));
    assert!(SlotData::Empty.same(&SlotData::Empty));
}

/// A mono buffer plays on both sides of a stereo reader.
#[test]
fn a_mono_buffer_fills_both_sides() {
    let buffer = Buffer::new(vec![vec![0.1, 0.2]], 44_100.0);
    assert_eq!(buffer.channel(1), buffer.channel(0));
    assert_eq!(buffer.bytes(), 8);
}
