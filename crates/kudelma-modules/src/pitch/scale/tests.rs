use super::*;
use kudelma_core::scale::Tuning;
use kudelma_core::{ImportedTuning, Lane, Pattern, Step};
use std::sync::Arc;

/// The module's default parameter values.
fn defaults() -> Vec<f32> {
    SCALE.params.iter().map(|param| param.default).collect()
}

/// A pattern with each lane's classes on.
fn lanes(on: &[&[usize]]) -> SlotData {
    let lane = |on: &&[usize]| {
        Lane::Steps(
            (0..CLASSES)
                .map(|class| Step {
                    on: on.contains(&class),
                    ..Step::DEFAULT
                })
                .collect(),
        )
    };
    SlotData::Pattern(Arc::new(Pattern::new(on.iter().map(lane).collect(), Vec::new()).0))
}

/// A new module gives the patch 12 equal divisions and one scale, every
/// class in, root 0: the same tables as a patch with none (rule 4).
#[test]
fn a_new_module_gives_the_default_tables() {
    let made = tables(&defaults(), &[SlotData::Empty]);
    let default = ScaleTables::DEFAULT;
    assert_eq!(made.tuning, default.tuning);
    assert_eq!(made.scales.count(), 1);
    assert_eq!(made.scales.get(0), default.scales.get(0).fit(12));
}

/// The tuning parameter picks a built-in tuning, in the spec's order, and
/// then Imported.
#[test]
fn the_tuning_choices_follow_the_built_ins() {
    let names = SCALE.params[TUNING].options.choices;
    assert_eq!(names.len(), BuiltIn::ALL.len() + 1);
    assert_eq!(names[IMPORTED], "Imported");
    assert_eq!(SCALE.params[TUNING].max, IMPORTED as f32);
    for (index, built_in) in BuiltIn::ALL.iter().enumerate() {
        let mut params = defaults();
        params[TUNING] = index as f32;
        assert_eq!(
            tables(&params, &[SlotData::Empty]).tuning,
            built_in.tuning(),
            "{}",
            names[index]
        );
    }
}

/// The module's data with an imported tuning of `pitches` in its slot.
fn imported(pitches: &[&str]) -> [SlotData; 2] {
    let tuning = ImportedTuning::new("Imported", pitches).expect("reads");
    [SlotData::Empty, SlotData::Tuning(Arc::new(tuning))]
}

/// The pitches of 19 equal divisions, as a Scala file writes them.
fn nineteen() -> Vec<String> {
    (1..=19)
        .map(|k| format!("{:.6}", 1200.0 * f64::from(k) / 19.0))
        .collect()
}

/// Imported plays the slot's tuning, not the last built-in one.
#[test]
fn imported_plays_the_slot() {
    let mut params = defaults();
    params[TUNING] = IMPORTED as f32;
    let pitches = nineteen();
    let pitches: Vec<&str> = pitches.iter().map(String::as_str).collect();
    let made = tables(&params, &imported(&pitches));
    assert_eq!(made.tuning.count(), 19);
    assert_ne!(made.tuning, BuiltIn::Just7Limit.tuning());
    let equal = Tuning::equal(19, 1200.0).expect("valid");
    for (read, exact) in made.tuning.classes().iter().zip(equal.classes()) {
        assert!((read - exact).abs() < 1e-5, "{read} {exact}");
    }
    // A built-in choice ignores the slot.
    params[TUNING] = 2.0;
    assert_eq!(tables(&params, &imported(&pitches)).tuning, Tuning::EQUAL_12);
}

/// Imported with nothing imported plays 12 equal, as a new module does.
#[test]
fn imported_with_none_plays_12_equal() {
    let mut params = defaults();
    params[TUNING] = IMPORTED as f32;
    assert_eq!(
        tables(&params, &[SlotData::Empty, SlotData::Empty]).tuning,
        Tuning::EQUAL_12
    );
    assert_eq!(tables(&params, &[SlotData::Empty]).tuning, Tuning::EQUAL_12);
    // Past the last choice is held to Imported.
    params[TUNING] = 99.0;
    assert_eq!(tables(&params, &imported(&["9/7", "3/1"])).tuning.count(), 2);
}

/// A root is held to the imported tuning's last class.
#[test]
fn roots_are_held_to_the_imported_count() {
    let mut params = defaults();
    params[TUNING] = IMPORTED as f32;
    params[ROOTS[0]] = 9.0;
    let made = tables(&params, &imported(&["5/4", "3/2", "2/1"]));
    assert_eq!(made.tuning.count(), 3);
    assert_eq!(made.scales.get(0).root(), 2);
}

/// Each lane is one scale, and each root is clamped to the tuning's last
/// class; scales past `scales` are not in the set.
#[test]
fn lanes_and_roots_make_the_scales() {
    let mut params = defaults();
    params[SCALES] = 2.0;
    params[ROOTS[0]] = 9.0;
    params[ROOTS[1]] = 40.0;
    let data = [lanes(&[&[0, 2, 4, 5, 7, 9, 11], &[1, 3], &[0]])];
    let made = tables(&params, &data);
    assert_eq!(made.scales.count(), 2);
    let first = made.scales.get(0);
    assert_eq!(first.root(), 9);
    assert_eq!(first.notes(12), 7);
    let second = made.scales.get(1);
    assert_eq!(second.root(), 11, "root 40 is held to the last class of 12");
    assert_eq!(second.notes(12), 2);
}

/// A scale's cells past the tuning's classes are left out.
#[test]
fn cells_past_the_tuning_are_left_out() {
    let mut params = defaults();
    params[TUNING] = 0.0;
    let made = tables(&params, &[SlotData::Empty]);
    assert_eq!(made.tuning.count(), 5);
    assert_eq!(made.scales.get(0).bits(), 0b1_1111);
}

/// Values outside a parameter's range, and NaN, still give tables.
#[test]
fn values_out_of_range_still_give_tables() {
    let mut params = defaults();
    params[TUNING] = f32::NAN;
    params[SCALES] = 99.0;
    params[ROOTS[0]] = -3.0;
    let made = tables(&params, &[SlotData::Empty]);
    assert_eq!(made.tuning, BuiltIn::Equal5.tuning());
    assert_eq!(made.scales.count(), MAX_SCALES);
    assert_eq!(made.scales.get(0).root(), 0);
    let missing = tables(&[], &[]);
    assert_eq!(
        missing.scales.get(0).notes(12),
        12,
        "missing values read their defaults"
    );
    assert_eq!(missing.tuning, Tuning::EQUAL_12);
}

/// Tables with `count` chromatic scales, scale `k` rooted on class `k`.
fn rooted(count: usize) -> ScaleTables {
    let scales: Vec<Scale> = (0..count).map(|k| Scale::new(k as u8, u64::MAX)).collect();
    ScaleTables {
        tuning: Tuning::EQUAL_12,
        scales: ScaleSet::new(&scales).unwrap(),
    }
}

/// A gate high on the frames in `at`.
fn high(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| trigger(at.contains(&i))).collect()
}

/// The scale each value of the `scale` output names, read back as the
/// pitch modules read it.
fn which(tables: &ScaleTables, scale: &[f32]) -> Vec<usize> {
    scale.iter().map(|&x| tables.index(x)).collect()
}

/// The `root`, `changed`, and `scale` outputs of a module in `mode` over
/// `tables`, with these inputs.
fn play(tables: &ScaleTables, mode: f32, next: &[f32], select: &[f32], reset: &[f32]) -> [Vec<f32>; 3] {
    let mut module = ScaleModule::new();
    module.set_param(MODE, mode);
    let frames = next.len();
    let mut outputs = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
    let [root, changed, scale] = &mut outputs;
    let ctx = ProcessContext::new(48_000.0, frames, &[]).with_scale(tables, &[]);
    kudelma_core::testing::run_with_context(
        &mut module,
        &ctx,
        &[next, select, reset],
        &[true, true, true],
        &mut [root, changed, scale],
    );
    outputs
}

/// Step: the first `next` after the start stays on scale 1, then each moves
/// to the next scale, on the trigger's frame, and wraps after the last;
/// `changed` fires on each move, and `root` gives the active root's pitch.
#[test]
fn step_moves_on_each_trigger_and_wraps() {
    let tables = rooted(3);
    let frames = 10;
    let [root, changed, scale] = play(&tables, 0.0, &high(frames, &[0, 2, 5, 8]), &[0.0; 10], &[0.0; 10]);
    assert_eq!(which(&tables, &scale), [0, 0, 1, 1, 1, 2, 2, 2, 0, 0]);
    // The output is a phase: scale k of 3 is k / 3, read back exactly.
    assert_eq!(scale[3], fraction(1, 3));
    assert_eq!(scale[6], fraction(2, 3));
    assert_eq!(changed, high(frames, &[2, 5, 8]));
    assert_eq!(root[3], tables.tuning.pitch_of(1, 0));
    assert_eq!(root[6], tables.tuning.pitch_of(2, 0));
}

/// The tile's readout shows the active scale counted from 1, as the panel
/// names the scales, while the `scale` output counts from 0.
#[test]
fn the_readout_counts_the_active_scale_from_one() {
    let tables = rooted(3);
    let mut module = ScaleModule::new();
    let mut shown = [0.0; 1];
    module.displays(&mut shown);
    assert_eq!(shown, [1.0]);
    let next = high(5, &[0, 2, 4]);
    let mut outputs = [vec![0.0; 5], vec![0.0; 5], vec![0.0; 5]];
    let [root, changed, scale] = &mut outputs;
    let ctx = ProcessContext::new(48_000.0, 5, &[]).with_scale(&tables, &[]);
    kudelma_core::testing::run_with_context(
        &mut module,
        &ctx,
        &[&next, &[0.0; 5], &[0.0; 5]],
        &[true, true, true],
        &mut [root, changed, scale],
    );
    module.displays(&mut shown);
    assert_eq!(tables.index(outputs[2][4]), 2);
    assert_eq!(shown, [3.0]);
}

/// `reset` goes back to scale 1 and waits: the next `next`, on the same
/// frame or later, stays there, and the one after moves on.
#[test]
fn reset_goes_back_to_the_first_scale_and_waits() {
    let tables = rooted(3);
    let [_, changed, scale] = play(&tables, 0.0, &high(9, &[1, 3, 6, 8]), &[0.0; 9], &high(9, &[6]));
    assert_eq!(which(&tables, &scale), [0, 0, 0, 1, 1, 1, 0, 0, 1]);
    assert_eq!(changed, high(9, &[3, 6, 8]));
    let [_, changed, scale] = play(&tables, 0.0, &high(8, &[1, 3, 5, 7]), &[0.0; 8], &high(8, &[4]));
    assert_eq!(which(&tables, &scale), [0, 0, 0, 1, 0, 0, 0, 1]);
    assert_eq!(changed, high(8, &[3, 4, 7]));
}

/// Select: the active scale is `floor(select × scales)`, held to the scales;
/// NaN gives the first, and `next` and `reset` do nothing.
#[test]
fn select_picks_by_value() {
    let tables = rooted(4);
    let select = [0.0, 0.24, 0.25, 0.5, 0.99, 1.0, 7.0, -1.0, f32::NAN];
    let frames = select.len();
    let [_, _, scale] = play(&tables, 1.0, &high(frames, &[1, 3]), &select, &high(frames, &[6]));
    assert_eq!(which(&tables, &scale), [0, 0, 1, 2, 3, 3, 3, 0, 0]);
}

/// With one scale, `next` keeps it and `changed` stays low.
#[test]
fn one_scale_never_changes() {
    let [_, changed, scale] = play(&rooted(1), 0.0, &high(6, &[0, 2, 4]), &[0.0; 6], &[0.0; 6]);
    assert!(scale.iter().all(|&x| x == 0.0));
    assert!(changed.iter().all(|&x| x == 0.0));
}

/// The tables are rebuilt only when the graph is compiled or the data
/// changes, so they must read only parameters that recompile. Each other
/// parameter, at its minimum and its maximum, leaves them as they are.
#[test]
fn only_graph_shaping_parameters_change_the_tables() {
    let data = [lanes(&[&[0, 2, 4, 5, 7, 9, 11], &[0, 3, 7]])];
    let mut params = defaults();
    params[SCALES] = 2.0;
    params[ROOTS[1]] = 7.0;
    let before = tables(&params, &data);
    for (index, spec) in SCALE.params.iter().enumerate() {
        if spec.options.shapes_graph {
            continue;
        }
        for value in [spec.min, spec.max] {
            let mut moved = params.clone();
            moved[index] = value;
            assert_eq!(tables(&moved, &data), before, "{} at {value}", spec.name);
        }
    }
}
