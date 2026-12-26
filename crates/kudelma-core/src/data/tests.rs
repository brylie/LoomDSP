use super::*;
use crate::descriptor::{BufferSpec, CurveSpec, DataDefault, LaneKind, PatternSpec};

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
            wavetable: false,
            files: true,
        }),
        saved: true,
        default: DataDefault::Empty,
        shown_when: None,
    }
}

/// `frames` frames of mono audio at 48 kHz, as slot data.
fn audio(frames: usize) -> SlotData {
    SlotData::Buffer(Arc::new(Buffer::new(vec![vec![0.5; frames]], 48_000.0)))
}

/// Audio the patch names, not in memory.
fn named() -> SlotData {
    SlotData::File(Arc::new(AudioFile {
        file: "Song.audio/a-6-audio.1.flac".into(),
        frame_length: None,
        slices: Vec::new(),
        scale: Scale::ONE,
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
        matches!(error, KudelmaError::DataDoesNotFit { module: ModuleId(6), ref slot, .. } if slot == "audio"),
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

/// A slot of `kind` with `default`.
fn slot_of(kind: DataKind, default: DataDefault) -> DataSlotSpec {
    DataSlotSpec {
        kind,
        default,
        ..slot(None)
    }
}

/// A curve slot with no options.
const CURVE: DataKind = DataKind::Curve(CurveSpec {
    wrap: false,
    odd: false,
    pins: None,
    markers: &[],
});

/// A slot of one gate lane of 4 steps.
const GATES: DataKind = DataKind::Pattern(PatternSpec {
    lanes: &[LaneKind::Gates],
    steps: 4,
    attributes: false,
});

/// The curve of `points`, as slot data.
fn curve(points: &[(f32, f32)]) -> SlotData {
    let points = points.iter().map(|&(x, y)| CurvePoint::new(x, y));
    SlotData::Curve(Arc::new(Curve::new(points.collect(), []).0))
}

/// One value stands for a slot's default, and a value that fits keeps its
/// memory.
#[test]
fn a_fitted_value_keeps_its_memory() {
    let plain = slot_of(CURVE, DataDefault::Empty);
    let drawn = curve(&[(0.0, 0.5), (1.0, 0.5)]);
    let fitted = drawn.fitted(&plain).unwrap();
    let (SlotData::Curve(kept), SlotData::Curve(made)) = (&fitted.value, &drawn) else {
        panic!("{fitted:?}");
    };
    assert!(Arc::ptr_eq(kept, made));
    let straight = curve(&[(0.0, 0.0), (1.0, 1.0)]);
    assert_eq!(straight.fitted(&plain).unwrap().value, SlotData::Empty);
    // A slot that declares another default keeps a straight curve.
    const FLAT: &[CurvePoint] = &[CurvePoint::new(0.0, 0.5), CurvePoint::new(1.0, 0.5)];
    let flat = slot_of(CURVE, DataDefault::Curve(FLAT));
    assert_eq!(straight.fitted(&flat).unwrap().value, straight);
    assert_eq!(drawn.fitted(&flat).unwrap().value, SlotData::Empty);
    assert_eq!(SlotData::Empty.for_engine(&flat, 48_000.0), drawn);
    assert_eq!(SlotData::Empty.for_engine(&plain, 48_000.0), SlotData::Empty);
    assert_eq!(drawn.for_engine(&plain, 48_000.0), drawn);
}

/// A slot whose values start at full: it plays full while nothing is stored,
/// a pattern drawn back to full is the default again, and one with every
/// value at 0 is not.
#[test]
fn a_slot_can_start_with_its_values_at_full() {
    const VALUES: DataKind = DataKind::Pattern(PatternSpec {
        lanes: &[LaneKind::Values],
        steps: 4,
        attributes: false,
    });
    let spec = slot_of(VALUES, DataDefault::Values(&[&[1.0; 4]]));
    let SlotData::Pattern(full) = SlotData::Empty.for_engine(&spec, 48_000.0) else {
        panic!("a slot at its default plays its values");
    };
    for step in 0..4 {
        assert_eq!(full.step(0, step).value.to_bits(), 1.0_f32.to_bits(), "step {step}");
    }
    let one_down = full.with_step(0, 2, Step::DEFAULT).unwrap();
    let kept = SlotData::Pattern(Arc::new(one_down.clone()));
    assert_eq!(kept.fitted(&spec).unwrap().value, kept);
    let again = one_down.with_step(0, 2, full.step(0, 2)).unwrap();
    let again = SlotData::Pattern(Arc::new(again));
    assert_eq!(again.fitted(&spec).unwrap().value, SlotData::Empty);
    let silent = SlotData::Pattern(Arc::new(Pattern::empty()));
    assert_eq!(silent.fitted(&spec).unwrap().value, silent);
    assert_eq!(silent.for_engine(&spec, 48_000.0), silent);
}

/// A slot can start with a different value in each step: a missing one is 0,
/// and only the exact values are the default.
#[test]
fn a_slot_can_start_with_values_that_differ() {
    const LEVELS: &[f32] = &[1.0, 1.0 / 2.0, 1.0 / 3.0];
    const VALUES: DataKind = DataKind::Pattern(PatternSpec {
        lanes: &[LaneKind::Values],
        steps: 4,
        attributes: false,
    });
    let spec = slot_of(VALUES, DataDefault::Values(&[LEVELS]));
    let SlotData::Pattern(started) = SlotData::Empty.for_engine(&spec, 48_000.0) else {
        panic!("a slot at its default plays its values");
    };
    for step in 0..4 {
        let expected = LEVELS.get(step).copied().unwrap_or(0.0);
        assert_eq!(started.step(0, step).value.to_bits(), expected.to_bits(), "step {step}");
    }
    let kept = SlotData::Pattern(started.clone());
    assert_eq!(kept.fitted(&spec).unwrap().value, SlotData::Empty);
    let full = SlotData::Pattern(Arc::new(Pattern::values(&[&[1.0; 4]])));
    assert_eq!(full.fitted(&spec).unwrap().value, full);
}

/// A value of another kind has no place in a slot, and one with too much is
/// cut to fit, or refused when nobody asked to cut it.
#[test]
fn a_value_is_cut_to_its_slot() {
    let gates = slot_of(GATES, DataDefault::Gates(&[&[0]]));
    let on = Step {
        on: true,
        ..Step::DEFAULT
    };
    let pattern = Pattern::empty()
        .with_step(0, 1, on)
        .unwrap()
        .with_step(0, 4, on)
        .unwrap();
    let pattern = SlotData::Pattern(Arc::new(pattern));
    let error = pattern.check(&gates, ModuleId(6)).unwrap_err();
    assert!(error.to_string().contains("does not fit the slot"), "{error}");
    let fitted = pattern.fitted(&gates).unwrap();
    assert_eq!(fitted.cut.steps, 1);
    assert!(fitted.value.check(&gates, ModuleId(6)).is_ok());
    let default = Pattern::empty().with_step(0, 0, on).unwrap();
    let default = SlotData::Pattern(Arc::new(default));
    assert_eq!(default.fitted(&gates).unwrap().value, SlotData::Empty);
    for (value, kind) in [
        (curve(&[(0.0, 0.5), (1.0, 0.5)]), GATES),
        (pattern.clone(), CURVE),
        (named(), GATES),
        (named(), CURVE),
        (audio(4), CURVE),
    ] {
        let spec = slot_of(kind, DataDefault::Empty);
        assert_eq!(value.fitted(&spec), None, "{value:?}");
        assert_eq!(value.for_engine(&spec, 48_000.0), SlotData::Empty, "{value:?}");
        let error = value.check(&spec, ModuleId(6)).unwrap_err();
        assert!(error.to_string().contains("another kind"), "{error}");
    }
}

/// A clip of notes can start with some in it. An engine plays those, a clip
/// drawn back to them is the default again, and one with no notes stays empty.
#[test]
fn a_clip_can_start_with_notes() {
    static TWO: &[Note] = &[
        Note {
            pitch: 0.0,
            start: 0.0,
            length: 1.0,
            velocity: 0.8,
            chance: 1.0,
        },
        Note {
            pitch: 0.1,
            start: 2.0,
            length: 0.5,
            velocity: 0.6,
            chance: 0.5,
        },
    ];
    static LOUD: &[Note] = &[Note {
        velocity: 2.0,
        ..TWO[0]
    }];
    let slot = slot_of(DataKind::Notes, DataDefault::Notes(TWO));
    assert_eq!(slot.problem(), None);
    let SlotData::Notes(played) = SlotData::played_default(&slot) else {
        panic!("a slot at its default plays its notes");
    };
    assert_eq!(played.notes(), TWO);
    assert_eq!(SlotData::Notes(played).fitted(&slot).unwrap().value, SlotData::Empty);
    let none = SlotData::Notes(Arc::new(Notes::empty()));
    assert_eq!(none.fitted(&slot).unwrap().value, none);
    for wrong in [
        slot_of(DataKind::Notes, DataDefault::Notes(LOUD)),
        slot_of(CURVE, DataDefault::Notes(TWO)),
    ] {
        assert_eq!(wrong.problem(), Some("a data slot's default must fit the slot"));
    }
}

/// A curve with fewer than two points becomes the slot's own default, which is
/// counted, and nothing sets one.
#[test]
fn a_short_curve_becomes_the_default() {
    const FLAT: &[CurvePoint] = &[CurvePoint::new(0.0, 0.5), CurvePoint::new(1.0, 0.5)];
    let flat = slot_of(CURVE, DataDefault::Curve(FLAT));
    for points in [&[][..], &[(0.5, 0.2)]] {
        let short = curve(points);
        let fitted = short.fitted(&flat).unwrap();
        assert_eq!(fitted.value, SlotData::Empty);
        let said = "the curve had fewer than 2 points, so the default is used";
        assert_eq!(fitted.cut.to_string(), said);
        assert!(short.check(&flat, ModuleId(6)).is_err());
    }
}

/// A wavetable slot with `default`.
fn table_slot(default: DataDefault) -> DataSlotSpec {
    let limits = BufferSpec {
        channels: 1,
        max_seconds: 1.0,
        frame_length: Some(2_048),
        wavetable: true,
        files: true,
    };
    slot_of(DataKind::Buffer(limits), default)
}

/// A built-in table fits a wavetable slot only. The slot's default, Basic for
/// a slot with no other, becomes [`SlotData::Empty`], which no patch writes.
#[test]
fn a_builtin_table_fits_a_wavetable_slot() {
    let harmonics = SlotData::Builtin(Builtin::Harmonics);
    let basic = SlotData::Builtin(Builtin::Basic);
    let fitted = |value: &SlotData, spec: &DataSlotSpec| value.fitted(spec).map(|fitted| fitted.value);
    let empty = table_slot(DataDefault::Empty);
    assert_eq!(
        fitted(&basic, &empty),
        Some(SlotData::Empty),
        "Basic is an empty slot's default"
    );
    assert_eq!(fitted(&harmonics, &empty), Some(harmonics.clone()));
    let pulses = table_slot(DataDefault::Builtin(Builtin::PulseWidth));
    assert_eq!(
        fitted(&SlotData::Builtin(Builtin::PulseWidth), &pulses),
        Some(SlotData::Empty)
    );
    assert_eq!(fitted(&basic, &pulses), Some(basic.clone()));
    assert_eq!(SlotData::default_table(&pulses), Builtin::PulseWidth);
    assert_eq!(SlotData::default_table(&empty), Builtin::Basic);
    assert!(harmonics.check(&empty, ModuleId(3)).is_ok());
    assert!(!harmonics.is_audio());

    let audio_slot = slot(Some(2_048));
    assert_eq!(fitted(&harmonics, &audio_slot), None);
    assert!(harmonics.check(&audio_slot, ModuleId(3)).is_err());
    assert_eq!(SlotData::default_problem(&audio_slot), None);
    assert_eq!(SlotData::default_problem(&empty), None);
}

/// A wavetable slot plays its built-in table, with its levels, once they are
/// built. The engine's value is refused in the graph.
#[test]
fn a_wavetable_slot_plays_its_builtin_table() {
    let harmonics = table_slot(DataDefault::Builtin(Builtin::Harmonics));
    let levels = cache_builtin(Builtin::Harmonics);
    let SlotData::Wavetable(played) = SlotData::played_default(&harmonics) else {
        panic!("a table with its levels");
    };
    assert_eq!(played.table(), &SlotData::Builtin(Builtin::Harmonics));
    assert!(Arc::ptr_eq(played.levels(), &levels));
    let engine_only = SlotData::Wavetable(played);
    assert!(engine_only.check(&harmonics, ModuleId(3)).is_err());
    assert_eq!(engine_only.fitted(&harmonics), None);
    let audio = audio(4_096);
    assert_eq!(
        audio.for_engine(&harmonics, 48_000.0),
        SlotData::played_default(&harmonics),
        "audio in a wavetable slot never reaches the engine without its levels"
    );
}

/// A default with markers gives a curve with those markers set, which the
/// engine plays as the slot's value (module-data.md, Curves).
#[test]
fn a_marked_default_sets_its_markers() {
    const UP: &[CurvePoint] = &[
        CurvePoint::new(0.0, 0.0),
        CurvePoint::new(0.5, 1.0),
        CurvePoint::new(1.0, 0.0),
    ];
    /// The one marker the marked default places.
    const HOLD: &[crate::CurveMarker] = &[crate::CurveMarker::new("hold", "Hold")];
    let marked = slot_of(
        DataKind::Curve(CurveSpec {
            wrap: false,
            odd: false,
            pins: None,
            markers: HOLD,
        }),
        DataDefault::MarkedCurve(UP, &[("hold", 1)]),
    );
    let SlotData::Curve(made) = SlotData::played_default(&marked) else {
        panic!("a curve default makes a curve");
    };
    assert_eq!(made.marker("hold"), Some(1));
    assert_eq!(SlotData::default_problem(&marked), None);
}

/// A text slot of `max_chars` characters, at its default `send`.
fn text_slot(max_chars: usize) -> DataSlotSpec {
    DataSlotSpec {
        name: "name",
        label: "Name",
        description: "A test slot.",
        kind: DataKind::Text(crate::descriptor::TextSpec { max_chars }),
        saved: true,
        default: DataDefault::Text("send"),
        shown_when: None,
    }
}

/// Text that is too long is cut to the slot with a count of the characters
/// left out, counted in characters, not bytes; the default text fits as the
/// slot's empty value (module-data.md, Text).
#[test]
fn text_is_cut_to_its_slot() {
    let spec = text_slot(4);
    let fitted = SlotData::Text(Arc::from("ééééab")).fitted(&spec).unwrap();
    assert_eq!(fitted.value, SlotData::Text(Arc::from("éééé")));
    assert_eq!(fitted.cut.characters, 2);
    assert_eq!(fitted.cut.to_string(), "2 characters were left out");
    let default = SlotData::Text(Arc::from("send")).fitted(&spec).unwrap();
    assert_eq!(default.value, SlotData::Empty, "the default text is the empty value");
    assert!(
        SlotData::Text(Arc::from("a")).fitted(&slot(None)).is_none(),
        "text does not fit audio"
    );
    assert_eq!(spec.problem(), None);
}

/// Text is a label: the engine never gets it, whatever it says, so nothing
/// on the audio thread parses or runs it (module-data.md, Text).
#[test]
fn text_never_reaches_the_engine() {
    let spec = text_slot(crate::MAX_TEXT_CHARS);
    for text in ["a * 2", "sin(a)", "send"] {
        let engine = SlotData::Text(Arc::from(text)).for_engine(&spec, 48_000.0);
        assert_eq!(engine, SlotData::Empty, "{text}");
    }
    assert_eq!(SlotData::Empty.for_engine(&spec, 48_000.0), SlotData::Empty);
    assert_eq!(SlotData::played_default(&spec), SlotData::Empty);
}

/// A text default is the descriptor's, never made in code: the registry
/// refuses one on a slot that is not text, and takes any text on a text
/// slot, as nothing reads it as code.
#[test]
fn a_text_default_must_suit_its_slot() {
    let good = text_slot(crate::MAX_TEXT_CHARS);
    assert_eq!(SlotData::default_problem(&good), None);
    let any = DataSlotSpec {
        default: DataDefault::Text("a * q"),
        ..good
    };
    assert_eq!(SlotData::default_problem(&any), None);
    let audio = DataSlotSpec {
        default: DataDefault::Text("a"),
        ..slot(None)
    };
    assert!(SlotData::default_problem(&audio).is_some());
}
