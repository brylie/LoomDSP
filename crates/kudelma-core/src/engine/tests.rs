use super::*;

/// A module's invalid tempo must not poison the clock when switching back to Internal.
#[test]
fn restoring_local_tempo_uses_the_effective_clamped_value() {
    let mut engine = crate::create_engine(Arc::new(crate::Registry::default()), EngineConfig::default()).engine;
    for (requested, expected) in [(f64::NAN, 120.0), (600.0, 300.0), (2.0, 20.0)] {
        engine.apply_local_transport(TransportRequest {
            tempo: Some(requested),
            ..TransportRequest::default()
        });
        assert_eq!(engine.transport.info(0).tempo(), expected);
        engine.select_midi_clock(Some(crate::MidiInputId(1)), false);
        engine.select_midi_clock(None, false);
        assert_eq!(engine.transport.info(0).tempo(), expected);
    }
}

/// An assignment of `depth`, with its settings already playing.
fn assignment(depth: f32) -> AssignmentRuntime {
    AssignmentRuntime {
        id: AssignmentId(1),
        depth,
        enabled: true,
        polarity: None,
        source_polarity: Polarity::Bipolar,
        silent_source: false,
        played: crate::compile::AssignmentSettings {
            depth,
            enabled: true,
            polarity: None,
        },
        changed: false,
    }
}

/// A source that reads `samples` through the first assignment, with no ramp.
fn live(samples: &[f32]) -> ModSource {
    ModSource::Live {
        id: AssignmentId(1),
        state: 0,
        buffer: samples.as_ptr(),
        ramp: None,
        last: 0.0,
        planned: false,
        fresh: false,
    }
}

/// A fill steps its base at every sample only while the base moves. It gives
/// what stepping every sample gives, to the last bit: through a move, a rest, and
/// a second move, in calls of any size, with a smoother or none, and with a
/// source that moves the parameter or none (#387).
#[test]
fn a_fill_steps_its_base_only_while_it_moves() {
    use crate::descriptor::{ParamOptions, ParamSpec};
    use kudelma_rt::Smoothed;

    const FRAMES: usize = 4_096;
    /// When the base turns, and to what.
    const TURNS: [(usize, f32); 3] = [(0, 200.0), (770, 4_000.0), (3_080, 90.0)];
    let linear = ParamSpec {
        name: "p",
        label: "P",
        description: "A test parameter.",
        min: 20.0,
        max: 20_000.0,
        default: 1_000.0,
        unit: "Hz",
        options: ParamOptions::DEFAULT,
    };
    let samples: Vec<f32> = (0..FRAMES).map(|i| (i as f32 * 0.01).sin()).collect();
    for spec in [linear, linear.logarithmic()] {
        for smoothed in [true, false] {
            for depth in [None, Some(0.1)] {
                let smoother = Smoothed::new(spec.normalize(TURNS[0].1), 48_000.0, 0.01);
                // What stepping the base at every sample gives.
                let (mut steps, mut base) = (smoother, TURNS[0].1);
                let expected: Vec<f32> = (0..FRAMES)
                    .map(|i| {
                        if let Some(&(_, to)) = TURNS.iter().find(|(turn, _)| *turn == i) {
                            base = to;
                            steps.set_target(spec.normalize(to));
                        }
                        let position = if smoothed { steps.tick() } else { spec.normalize(base) };
                        match depth {
                            Some(depth) => spec.denormalize(position + depth * samples[i]),
                            None if !smoothed || position == steps.target() => base,
                            None => spec.denormalize(position),
                        }
                    })
                    .collect();
                if depth.is_none() {
                    // It rests before the first turn and between the two.
                    assert_eq!(expected[TURNS[1].0 - 1], TURNS[0].1);
                    assert_eq!(expected[TURNS[2].0 - 1], TURNS[1].1);
                    // With a smoother it moves after a turn, not at once.
                    assert_eq!(expected[TURNS[1].0] != TURNS[1].1, smoothed);
                }
                for call in [1, 77, 512] {
                    let mut buffer = vec![0.0f32; FRAMES];
                    let assignments = [assignment(depth.unwrap_or(0.0))];
                    let mut fill = ParamFill {
                        key: crate::compile::FillKey::new(crate::graph::ModuleId(1), 0, 0),
                        slot: 0,
                        param: 0,
                        mapper: spec.mapper(),
                        base: TURNS[0].1,
                        smooth: smoothed.then_some(smoother),
                        buffer: buffer.as_mut_ptr(),
                        sources: depth.map(|_| live(&samples)).into_iter().collect(),
                        live: NO_CELL,
                    };
                    let mut at = 0;
                    while at < FRAMES {
                        if let Some(&(_, to)) = TURNS.iter().find(|(turn, _)| *turn == at) {
                            fill.base = to;
                            if let Some(smooth) = fill.smooth.as_mut() {
                                smooth.set_target(spec.normalize(to));
                            }
                        }
                        // A turn lands between two calls.
                        let next = TURNS.iter().map(|(turn, _)| *turn).find(|&turn| turn > at);
                        let len = call.min(next.unwrap_or(FRAMES) - at);
                        fill_param(&mut fill, &assignments, at, len);
                        at += len;
                    }
                    let frame = (0..FRAMES).find(|&i| buffer[i].to_bits() != expected[i].to_bits());
                    let mapping = spec.options.mapping;
                    assert_eq!(
                        frame, None,
                        "{mapping:?}, smoothed {smoothed}, depth {depth:?}, calls of {call}: differs at that frame"
                    );
                }
            }
        }
    }
}

/// With no room to send old data back, the engine leaks it and counts that.
/// It must never free it on the audio thread.
#[test]
fn old_data_is_leaked_not_freed_when_nothing_collects_it() {
    let mut parts = crate::create_engine(Arc::new(crate::Registry::default()), EngineConfig::default());
    let engine = &mut parts.engine;
    while engine.garbage.push(Garbage::Data(Box::default(), None)).is_ok() {}
    let old = Arc::new(crate::Buffer::new(vec![vec![0.5]], 48_000.0));
    let held = Arc::downgrade(&old);
    engine.data[0] = Box::new([crate::SlotData::Buffer(old)]);
    let swap = crate::data::SlotSwap {
        slot: 0,
        index: 0,
        data: crate::SlotData::Empty,
    };
    engine.swap_data(Box::new([swap]), None);
    assert!(engine.data[0][0].is_empty(), "the new value is in place");
    assert!(held.upgrade().is_some(), "the old value was not freed");
    assert_eq!(engine.stats.leaked.load(Ordering::Relaxed), 1);
}

/// A change for a slot or instance that is gone does nothing, and its value
/// still goes back to the control thread.
#[test]
fn data_for_a_missing_slot_goes_back() {
    let mut parts = crate::create_engine(Arc::new(crate::Registry::default()), EngineConfig::default());
    let value = Arc::new(crate::Buffer::new(vec![vec![0.5]], 48_000.0));
    let held = Arc::downgrade(&value);
    let swap = crate::data::SlotSwap {
        slot: 0,
        index: 0,
        data: crate::SlotData::Buffer(value),
    };
    parts.engine.swap_data(Box::new([swap]), None);
    assert!(held.upgrade().is_some());
    parts.controller.collect_garbage();
    assert!(held.upgrade().is_none());
}

/// New scale tables go in place in the same command as the data, and the
/// old ones go back to the control thread in the same garbage item.
#[test]
fn scale_tables_swap_with_their_data() {
    let mut parts = crate::create_engine(Arc::new(crate::Registry::default()), EngineConfig::default());
    let engine = &mut parts.engine;
    let mut tables = crate::ScaleTables::DEFAULT;
    tables.tuning = crate::scale::BuiltIn::Equal19.tuning();
    let before = engine.garbage.slots();
    engine.swap_data(Box::default(), Some(Box::new(tables)));
    assert_eq!(*engine.schedule.scale_tables, tables);
    assert_eq!(before - engine.garbage.slots(), 1, "one garbage item for the command");
}
