use super::*;
use kudelma_dsp::wavetable::levels::UPPER_SAMPLES;
use std::cell::Cell;

/// Mono audio of `samples`, each a different value, at 48 kHz.
fn audio(samples: usize) -> Buffer {
    let values = (0..samples).map(|n| (n % 1_000) as f32 / 1_000.0 - 0.5).collect();
    Buffer::new(vec![values], 48_000.0)
}

/// Frames of 2,048 keep the file as their level 0, so each frame's levels
/// start at level 1. Any other length holds its own level 0. Samples past the
/// last whole frame are not built.
#[test]
fn levels_have_one_layout_for_each_kind_of_frame() {
    let stored = Levels::build(&audio(2 * FRAME + 100), 2_048, &|| false).unwrap();
    assert_eq!((stored.frames(), stored.resized), (2, false));
    assert_eq!(stored.samples.len(), 2 * UPPER_SAMPLES);
    let resized = Levels::build(&audio(3_000), 1_000, &|| false).unwrap();
    assert_eq!((resized.frames(), resized.resized), (3, true));
    assert_eq!(resized.bytes(), 3 * ALL_SAMPLES * 4);
}

/// A table plays 256 frames at most.
#[test]
fn levels_hold_256_frames_at_most() {
    let levels = Levels::build(&audio(300 * 256), 256, &|| false).unwrap();
    assert_eq!(levels.frames(), 256);
}

/// A build stops when asked, between two frames, and refuses audio shorter
/// than one frame.
#[test]
fn a_build_stops_when_asked() {
    let frames = Cell::new(0);
    let stop = || {
        frames.set(frames.get() + 1);
        frames.get() > 2
    };
    assert_eq!(Levels::build(&audio(10 * 256), 256, &stop), Err(ConvertError::Stopped));
    assert_eq!(frames.get(), 3, "asked before each frame");
    assert_eq!(Levels::build(&audio(100), 256, &|| false), Err(ConvertError::Memory));
    assert_eq!(
        Levels::build(&audio(100), 1, &|| false),
        Err(ConvertError::Memory),
        "no length of 1"
    );
}

/// Each build has its own id, which the reader sees as another table.
#[test]
fn each_build_is_another_table() {
    let buffer = audio(FRAME);
    let one = Levels::build(&buffer, 2_048, &|| false).unwrap();
    let two = Levels::build(&buffer, 2_048, &|| false).unwrap();
    assert_ne!(one.id(), two.id());
    assert_ne!(one, two, "levels are compared by build, not by sample");
    assert!(!format!("{one:?}").contains("samples"), "no samples are printed");
}

/// A stored table reads the file's own samples at level 0, and a built-in one
/// reads its levels. A view of levels that do not belong to the table is
/// refused.
#[test]
fn a_wavetable_lends_its_view() {
    let buffer = Arc::new(audio(2 * FRAME));
    let levels = Arc::new(Levels::build(&buffer, 2_048, &|| false).unwrap());
    let table = Wavetable::new(SlotData::Buffer(Arc::clone(&buffer)), Arc::clone(&levels));
    let view = table.view().unwrap();
    assert_eq!((view.frames(), view.id()), (2, levels.id()));
    let mut reader = kudelma_dsp::wavetable::reader::Reader::new(48_000.0);
    assert_eq!(reader.tick(&view, 5.0 / 2_048.0, 0.0), buffer.channel(0)[5]);
    assert_eq!(table.table(), &SlotData::Buffer(Arc::clone(&buffer)));
    assert!(Arc::ptr_eq(table.levels(), &levels));

    assert_eq!(
        table,
        Wavetable::new(SlotData::Buffer(Arc::clone(&buffer)), Arc::clone(&levels))
    );
    assert!(format!("{table:?}").starts_with("Wavetable { table: Buffer("));

    let unpaired = Wavetable::new(SlotData::Builtin(Builtin::Basic), levels);
    assert!(unpaired.view().is_none());
    let basic = Wavetable::new(
        SlotData::Builtin(Builtin::Basic),
        Arc::new(Levels::builtin(Builtin::Basic)),
    );
    assert_eq!(basic.view().unwrap().frames(), 4);
}

/// The cache builds a built-in table once, and only when asked to.
#[test]
fn the_builtin_cache_builds_once() {
    let first = cache_builtin(Builtin::Harmonics);
    let again = cache_builtin(Builtin::Harmonics);
    assert!(Arc::ptr_eq(&first, &again));
    assert!(Arc::ptr_eq(&builtin_levels(Builtin::Harmonics).unwrap(), &first));
    assert_eq!(first.frames(), 64);
}

/// The count of the levels in the one count is the memory a build takes, for
/// each kind of frame and for the built-in tables, so the two cannot drift
/// apart (`docs/design/wavetables.md`, rules 26 and 27).
#[test]
fn the_counted_levels_are_the_built_ones() {
    for (samples, length) in [
        (2 * FRAME + 100, 2_048),
        (3_000, 1_000),
        (3_000, 256),
        (600, 600),
        (5_000, 4_096),
    ] {
        let built = Levels::build(&audio(samples), length, &|| false).unwrap();
        let counted = crate::wavetable_level_samples(samples, length) * size_of::<f32>();
        assert_eq!(built.bytes(), counted, "{samples} in frames of {length}");
    }
    for table in [Builtin::Basic, Builtin::Harmonics] {
        let counted = crate::builtin_level_samples(table) * size_of::<f32>();
        assert_eq!(Levels::builtin(table).bytes(), counted, "{table:?}");
    }
}
