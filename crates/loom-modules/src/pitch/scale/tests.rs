use super::*;
use loom_core::scale::Tuning;
use loom_core::{Lane, Pattern, Step};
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

/// The tuning parameter picks a built-in tuning, in the spec's order.
#[test]
fn the_tuning_choices_follow_the_built_ins() {
    let names = SCALE.params[TUNING].options.choices;
    assert_eq!(names.len(), BuiltIn::ALL.len());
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

/// Each lane is one scale, and each root is clamped to the tuning's last
/// class; scales past `scales` are not in the set.
#[test]
fn lanes_and_roots_make_the_scales() {
    let mut params = defaults();
    params[SCALES] = 2.0;
    params[ROOT1] = 9.0;
    params[ROOT1 + 1] = 40.0;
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
    params[ROOT1] = -3.0;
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

/// The `root`, `changed`, and `scale` outputs of a module in `mode` over
/// `tables`, with these inputs.
fn play(tables: &ScaleTables, mode: f32, next: &[f32], select: &[f32], reset: &[f32]) -> [Vec<f32>; 3] {
    let mut module = ScaleModule::new();
    module.set_param(MODE, mode);
    let frames = next.len();
    let mut outputs = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
    let [root, changed, scale] = &mut outputs;
    let ctx = ProcessContext::new(48_000.0, frames, &[]).with_scale(tables, &[]);
    loom_core::testing::run_with_context(
        &mut module,
        &ctx,
        &[next, select, reset],
        &[true, true, true],
        &mut [root, changed, scale],
    );
    outputs
}

/// Step: each `next` moves to the next scale, on the trigger's frame, and
/// wraps after the last; `changed` fires on each move, and `root` gives the
/// active root's pitch.
#[test]
fn step_moves_on_each_trigger_and_wraps() {
    let tables = rooted(3);
    let frames = 10;
    let [root, changed, scale] = play(&tables, 0.0, &high(frames, &[2, 5, 8]), &[0.0; 10], &[0.0; 10]);
    assert_eq!(scale, [0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 0.0, 0.0]);
    assert_eq!(changed, high(frames, &[2, 5, 8]));
    assert_eq!(root[3], tables.tuning.pitch_of(1, 0));
    assert_eq!(root[6], tables.tuning.pitch_of(2, 0));
}

/// `reset` goes back to scale 1, and wins over a `next` on the same frame.
#[test]
fn reset_goes_back_to_the_first_scale_and_wins() {
    let tables = rooted(3);
    let [_, changed, scale] = play(&tables, 0.0, &high(8, &[1, 3, 6]), &[0.0; 8], &high(8, &[6]));
    assert_eq!(scale, [0.0, 1.0, 1.0, 2.0, 2.0, 2.0, 0.0, 0.0]);
    assert_eq!(changed, high(8, &[1, 3, 6]));
}

/// Select: the active scale is `floor(select × scales)`, held to the scales;
/// NaN gives the first, and `next` and `reset` do nothing.
#[test]
fn select_picks_by_value() {
    let tables = rooted(4);
    let select = [0.0, 0.24, 0.25, 0.5, 0.99, 1.0, 7.0, -1.0, f32::NAN];
    let frames = select.len();
    let [_, _, scale] = play(&tables, 1.0, &high(frames, &[1, 3]), &select, &high(frames, &[6]));
    assert_eq!(scale, [0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 0.0, 0.0]);
}

/// With one scale, `next` keeps it and `changed` stays low.
#[test]
fn one_scale_never_changes() {
    let [_, changed, scale] = play(&rooted(1), 0.0, &high(6, &[0, 2, 4]), &[0.0; 6], &[0.0; 6]);
    assert!(scale.iter().all(|&x| x == 0.0));
    assert!(changed.iter().all(|&x| x == 0.0));
}
