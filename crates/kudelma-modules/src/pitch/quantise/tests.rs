use super::*;
use kudelma_core::scale::{BuiltIn, ScaleSet};
use kudelma_core::{Lane, Pattern, ScaleTables, SlotData};
use std::sync::Arc;

/// C major's classes in a 12-note tuning.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
/// C minor's classes in a 12-note tuning.
const MINOR: [usize; 7] = [0, 2, 3, 5, 7, 8, 10];

/// A pitch from cents.
fn pitch(cents: f64) -> f32 {
    (cents / 12_000.0) as f32
}

/// The patch tables: `tuning`, with these scales rooted on C.
fn tables(tuning: Tuning, scales: &[&[usize]]) -> ScaleTables {
    let scales: Vec<Scale> = scales.iter().map(|classes| Scale::from_classes(0, classes)).collect();
    ScaleTables {
        tuning,
        scales: ScaleSet::new(&scales).unwrap(),
    }
}

/// A gate high on the frames in `at`.
fn high(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| trigger(at.contains(&i))).collect()
}

/// One call of `module` over `input` and `trigger_in`, following scale
/// `active[i]` of `tables` on frame `i`, with `data` in its slot. Gives
/// `out` and `changed`.
fn run(
    module: &mut Quantiser,
    tables: &ScaleTables,
    active: &[f32],
    data: &[SlotData],
    input: &[f32],
    trigger_in: &[f32],
) -> (Vec<f32>, Vec<f32>) {
    let frames = input.len();
    let (mut out, mut changed) = (vec![0.0; frames], vec![0.0; frames]);
    let ctx = ProcessContext::new(48_000.0, frames, &[])
        .with_scale(tables, active)
        .with_data(data);
    kudelma_core::testing::run_with_context(
        module,
        &ctx,
        &[input, trigger_in],
        &[true, true],
        &mut [&mut out, &mut changed],
    );
    (out, changed)
}

/// `run` in Continuous mode on scale 1 of `tables`, from a reset.
fn continuous(tables: &ScaleTables, cents: &[f64]) -> (Vec<f32>, Vec<f32>) {
    let input: Vec<f32> = cents.iter().map(|&c| pitch(c)).collect();
    let silent = vec![0.0; input.len()];
    run(&mut Quantiser::new(), tables, &silent, &[], &input, &silent)
}

/// The `scale` slot at its default, as the engine lends it: every class on.
fn own_default() -> SlotData {
    SlotData::played_default(&QUANTISE.data[SCALE_DATA])
}

/// The 12-equal pitch of `class` in `octave`.
fn note12(class: usize, octave: i32) -> f32 {
    Tuning::EQUAL_12.pitch_of(class, octave)
}

/// In C major, every output is a scale note. Rising from C, the note moves
/// to D only past the midpoint (100 cents) by 10% of the gap, at 120 cents;
/// falling back, it moves to C only below 80 cents.
#[test]
fn every_output_is_a_scale_note_and_moves_past_the_margin() {
    let major = tables(Tuning::EQUAL_12, &[&MAJOR]);
    let (out, _) = continuous(&major, &[0.0, 119.0, 121.0, 81.0, 79.0]);
    assert_eq!(
        out,
        [note12(0, 0), note12(0, 0), note12(2, 0), note12(2, 0), note12(0, 0)]
    );
    let sweep: Vec<f64> = (-400..400).map(|k| f64::from(k) * 7.0).collect();
    let (out, _) = continuous(&major, &sweep);
    for value in out {
        let class = (f64::from(value) * 12_000.0 / 100.0).round().rem_euclid(12.0) as usize;
        assert!(MAJOR.contains(&class), "{value}");
    }
}

/// A slow ramp across one octave in C major gives exactly 7 `changed`
/// triggers, D to the C above, and the first frame fires none.
#[test]
fn a_ramp_over_one_octave_gives_seven_changes_after_the_first_frame() {
    let major = tables(Tuning::EQUAL_12, &[&MAJOR]);
    let ramp: Vec<f64> = (0..=12_000).map(|k| f64::from(k) * 0.1).collect();
    let (out, changed) = continuous(&major, &ramp);
    assert_eq!(changed[0], 0.0, "a reset never makes a sound by itself");
    assert_eq!(changed.iter().filter(|&&c| c > 0.5).count(), 7);
    assert_eq!(out[0], note12(0, 0));
    assert_eq!(*out.last().unwrap(), note12(0, 1));
}

/// In just 5-limit, each side of a note keeps its own gap: E's band runs
/// from about 343.91 cents (towards Eb) to 453.35 (towards F).
#[test]
fn the_band_uses_each_sides_own_gap() {
    let just = BuiltIn::Just5Limit.tuning();
    let (down, up) = band(&just, Scale::CHROMATIC, Note { class: 4, octave: 0 });
    assert!((down - 343.91).abs() < 0.01, "{down}");
    assert!((up - 453.35).abs() < 0.01, "{up}");
}

/// An exact tie at the module picks the lower note: in 24 equal with only
/// classes 14 and 16 in, 750 cents (0.0625, exact in an f32) is between
/// them and gives class 14.
#[test]
fn an_exact_tie_gives_the_lower_note() {
    let tuning = BuiltIn::Equal24.tuning();
    let quarter = tables(tuning, &[&[14, 16]]);
    let (out, _) = run(&mut Quantiser::new(), &quarter, &[0.0], &[], &[0.0625], &[0.0]);
    assert_eq!(out, [tuning.pitch_of(14, 0)]);
}

/// A key change that keeps the held note keeps it, against its new
/// neighbours: D held at 210 cents stays D from C major to C minor. At 290
/// cents it moves to Eb on the switch, since the threshold up is now 260
/// cents, not 320. The switch is from scale 2 to scale 3 of four, as phases
/// 1/4 and 2/4: a reading of the whole part would stay on scale 1.
#[test]
fn a_key_change_that_keeps_the_note_uses_its_new_neighbours() {
    let both = tables(Tuning::EQUAL_12, &[&MAJOR, &MAJOR, &MINOR, &MAJOR]);
    let active = [0.25, 0.25, 0.25, 0.5, 0.5];
    let silent = [0.0; 5];
    let (out, changed) = run(&mut Quantiser::new(), &both, &active, &[], &[pitch(210.0); 5], &silent);
    assert_eq!(out, [note12(2, 0); 5]);
    assert_eq!(changed, silent);
    let (out, changed) = run(&mut Quantiser::new(), &both, &active, &[], &[pitch(290.0); 5], &silent);
    assert_eq!(
        out,
        [note12(2, 0), note12(2, 0), note12(2, 0), note12(3, 0), note12(3, 0)]
    );
    assert_eq!(changed, high(5, &[3]));
}

/// A key change that leaves the held note out snaps afresh and fires: E in
/// C major becomes Eb in C minor at 390 cents.
#[test]
fn a_key_change_that_leaves_the_note_snaps_afresh() {
    let both = tables(Tuning::EQUAL_12, &[&MAJOR, &MINOR]);
    let silent = [0.0; 4];
    let (out, changed) = run(
        &mut Quantiser::new(),
        &both,
        &[0.0, 0.0, 1.0, 1.0],
        &[],
        &[pitch(390.0); 4],
        &silent,
    );
    assert_eq!(out, [note12(4, 0), note12(4, 0), note12(3, 0), note12(3, 0)]);
    assert_eq!(changed, high(4, &[2]));
}

/// An empty scale passes the input through with no `changed`, and the first
/// note once it has notes again fires.
#[test]
fn an_empty_scale_passes_the_input_and_its_first_note_after_fires() {
    let tables = tables(Tuning::EQUAL_12, &[&MAJOR[..], &[]]);
    let input = [pitch(210.0); 6];
    let (out, changed) = run(
        &mut Quantiser::new(),
        &tables,
        &[0.0, 0.0, 1.0, 1.0, 0.0, 0.0],
        &[],
        &input,
        &[0.0; 6],
    );
    assert_eq!(
        out,
        [
            note12(2, 0),
            note12(2, 0),
            input[0],
            input[0],
            note12(2, 0),
            note12(2, 0)
        ]
    );
    assert_eq!(changed, high(6, &[4]));
}

/// A tuning change forgets the note: the next frame snaps afresh and fires
/// when the pitch moved. 700 cents is G in 12 equal; in 19 equal the
/// nearest note is class 11, at about 694.74 cents, so it fires. In 24
/// equal it is class 14, at 700 cents, the same pitch, so it does not.
#[test]
fn a_tuning_change_snaps_afresh_and_fires_when_the_pitch_moves() {
    let data = [own_default()];
    for own in [false, true] {
        let mut module = Quantiser::new();
        module.set_param(SCALE, f32::from(u8::from(own)));
        let input = [pitch(700.0); 3];
        let silent = [0.0; 3];
        let twelve = tables(Tuning::EQUAL_12, &[&(0..64).collect::<Vec<_>>()[..]]);
        let (_, changed) = run(&mut module, &twelve, &silent, &data, &input, &silent);
        assert_eq!(changed, silent);
        let nineteen = BuiltIn::Equal19.tuning();
        let (out, changed) = run(
            &mut module,
            &tables(nineteen, &[&(0..64).collect::<Vec<_>>()[..]]),
            &silent,
            &data,
            &input,
            &silent,
        );
        assert_eq!(out, [nineteen.pitch_of(11, 0); 3], "own {own}");
        assert_eq!(changed, high(3, &[0]), "own {own}");
        let twenty_four = BuiltIn::Equal24.tuning();
        let mut module = Quantiser::new();
        module.set_param(SCALE, f32::from(u8::from(own)));
        run(&mut module, &twelve, &silent, &data, &input, &silent);
        let (out, changed) = run(
            &mut module,
            &tables(twenty_four, &[&(0..64).collect::<Vec<_>>()[..]]),
            &silent,
            &data,
            &input,
            &silent,
        );
        assert_eq!(out, [twenty_four.pitch_of(14, 0); 3], "own {own}");
        assert_eq!(changed, silent, "own {own}");
    }
}

/// On trigger is sample and hold. The first frame snaps with no `changed`;
/// each edge snaps to the plain nearest note with no hysteresis (110 cents
/// gives D, though the band around C reaches 120); between edges nothing
/// moves, a key change included; an edge on the switch's frame uses the new
/// scale.
#[test]
fn on_trigger_samples_and_holds() {
    // Scale 2 of four is major, scale 3 minor, read as phases 1/4 and 2/4.
    let both = tables(Tuning::EQUAL_12, &[&MAJOR, &MAJOR, &MINOR, &MAJOR]);
    let mut module = Quantiser::new();
    module.set_param(MODE, 1.0);
    let input: Vec<f32> = [0.0, 500.0, 110.0, 110.0, 390.0, 390.0, 390.0, 390.0]
        .iter()
        .map(|&c| pitch(c))
        .collect();
    let active = [0.25, 0.25, 0.25, 0.25, 0.25, 0.5, 0.5, 0.5];
    let (out, changed) = run(&mut module, &both, &active, &[], &input, &high(8, &[2, 4, 7]));
    let (c, d, e, eb) = (note12(0, 0), note12(2, 0), note12(4, 0), note12(3, 0));
    assert_eq!(out, [c, c, d, d, e, e, e, eb]);
    assert_eq!(changed, high(8, &[2, 4, 7]));
    // An edge on the very frame the scale switches uses the new scale.
    let mut module = Quantiser::new();
    module.set_param(MODE, 1.0);
    let (out, changed) = run(
        &mut module,
        &both,
        &[0.25, 0.5],
        &[],
        &[pitch(390.0); 2],
        &high(2, &[1]),
    );
    assert_eq!(out, [e, eb]);
    assert_eq!(changed, high(2, &[1]));
}

/// In On trigger mode, a tuning change moves nothing until the next edge:
/// 700 cents holds G of 12 equal with no `changed` on 19 equal, then an edge
/// gives class 11 of 19 equal and fires.
#[test]
fn on_trigger_holds_through_a_tuning_change() {
    let every = (0..64).collect::<Vec<_>>();
    let twelve = tables(Tuning::EQUAL_12, &[&every[..]]);
    let nineteen = BuiltIn::Equal19.tuning();
    let mut module = Quantiser::new();
    module.set_param(MODE, 1.0);
    let input = [pitch(700.0); 3];
    let silent = [0.0; 3];
    let (out, _) = run(&mut module, &twelve, &silent, &[], &input, &silent);
    assert_eq!(out, [note12(7, 0); 3]);
    let other = tables(nineteen, &[&every[..]]);
    let (out, changed) = run(&mut module, &other, &silent, &[], &input, &silent);
    assert_eq!(out, [note12(7, 0); 3]);
    assert_eq!(changed, silent);
    let (out, changed) = run(&mut module, &other, &silent, &[], &input, &high(3, &[1]));
    assert_eq!(out, [note12(7, 0), nineteen.pitch_of(11, 0), nineteen.pitch_of(11, 0)]);
    assert_eq!(changed, high(3, &[1]));
}

/// In On trigger mode, an empty scale holds the input as it is on each
/// edge, with no `changed`.
#[test]
fn on_trigger_with_an_empty_scale_holds_the_input_on_each_edge() {
    let empty = tables(Tuning::EQUAL_12, &[&[]]);
    let mut module = Quantiser::new();
    module.set_param(MODE, 1.0);
    let input: Vec<f32> = [10.0, 20.0, 30.0, 40.0, 50.0, 60.0].iter().map(|&c| pitch(c)).collect();
    let (out, changed) = run(&mut module, &empty, &[0.0; 6], &[], &input, &high(6, &[2, 4]));
    assert_eq!(out, [input[0], input[0], input[2], input[2], input[4], input[4]]);
    assert_eq!(changed, [0.0; 6]);
}

/// In On trigger mode, a first frame that is not a number is not held until
/// the first edge: each frame snaps afresh until the first finite one, with
/// no `changed`, and that note then holds.
#[test]
fn on_trigger_takes_the_first_finite_frame() {
    let major = tables(Tuning::EQUAL_12, &[&MAJOR]);
    let mut module = Quantiser::new();
    module.set_param(MODE, 1.0);
    let input = [f32::NAN, f32::INFINITY, pitch(200.0), pitch(700.0)];
    let silent = [0.0; 4];
    let (out, changed) = run(&mut module, &major, &silent, &[], &input, &silent);
    assert!(out[0].is_nan());
    assert_eq!(out[1], f32::INFINITY);
    assert_eq!(&out[2..], [note12(2, 0); 2]);
    assert_eq!(changed, silent);
}

/// With an empty scale, a NaN passes through too.
#[test]
fn an_empty_scale_passes_a_nan() {
    let empty = tables(Tuning::EQUAL_12, &[&[]]);
    let (out, changed) = run(
        &mut Quantiser::new(),
        &empty,
        &[0.0; 2],
        &[],
        &[pitch(100.0), f32::NAN],
        &[0.0; 2],
    );
    assert_eq!(out[0], pitch(100.0));
    assert!(out[1].is_nan());
    assert_eq!(changed, [0.0; 2]);
}

/// An input that is not a number passes through before the first note,
/// then holds the output with no `changed`; a huge input gives a finite
/// note.
#[test]
fn an_input_that_is_not_a_number_holds_the_output() {
    let major = tables(Tuning::EQUAL_12, &[&MAJOR]);
    let input = [
        f32::NAN,
        pitch(200.0),
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e30,
        -1e30,
    ];
    let silent = [0.0; 7];
    let (out, changed) = run(&mut Quantiser::new(), &major, &silent, &[], &input, &silent);
    assert!(out[0].is_nan());
    assert_eq!(&out[1..5], [note12(2, 0); 4]);
    assert_eq!(&changed[..5], [0.0; 5]);
    assert!(out[5].is_finite() && out[6].is_finite());
}

/// Own reads its slot: at its default every class is in, and a lane with
/// every cell off is an empty scale, which passes the input through.
#[test]
fn own_slot_default_is_every_class_and_an_all_off_lane_is_empty() {
    let chromatic = tables(Tuning::EQUAL_12, &[&MAJOR]);
    let input = [pitch(110.0)];
    let mut module = Quantiser::new();
    module.set_param(SCALE, 1.0);
    let (out, _) = run(&mut module, &chromatic, &[0.0], &[own_default()], &input, &[0.0]);
    assert_eq!(out, [note12(1, 0)], "C# is in the default own scale");
    let off = SlotData::Pattern(Arc::new(Pattern::new(vec![Lane::Steps(Vec::new())], Vec::new()).0));
    let mut module = Quantiser::new();
    module.set_param(SCALE, 1.0);
    let (out, _) = run(&mut module, &chromatic, &[0.0], &[off], &input, &[0.0]);
    assert_eq!(out, input);
}

/// A stereo or voice copy takes the held note: inside the band around C,
/// at 115 cents, the copy stays on C where a fresh instance picks D.
#[test]
fn a_copy_takes_the_held_note() {
    let major = tables(Tuning::EQUAL_12, &[&MAJOR]);
    let mut first = Quantiser::new();
    let silent = [0.0; 2];
    run(&mut first, &major, &silent, &[], &[pitch(0.0), pitch(115.0)], &silent);
    let mut copy = Quantiser::new();
    assert!(copy.copy_state_from(&first));
    let (out, _) = run(&mut copy, &major, &[0.0], &[], &[pitch(115.0)], &[0.0]);
    assert_eq!(out, [note12(0, 0)]);
    let (out, _) = run(&mut Quantiser::new(), &major, &[0.0], &[], &[pitch(115.0)], &[0.0]);
    assert_eq!(out, [note12(2, 0)]);
}

/// The `note` display gives the class held, counted from 1 whatever its
/// octave, and 0 while none is held: before the first frame, after a reset,
/// and with an empty scale.
#[test]
fn the_note_display_counts_the_class_held_from_1() {
    let shown = |module: &Quantiser| {
        let mut values = [f32::NAN];
        module.displays(&mut values);
        values[0]
    };
    let tables = tables(BuiltIn::Equal12.tuning(), &[&MAJOR, &[]]);
    let mut module = Quantiser::new();
    assert_eq!(shown(&module), 0.0);
    for (cents, note) in [(0.0, 1.0), (1_120.0, 12.0), (-1_000.0, 3.0), (1_900.0, 8.0)] {
        module.reset();
        assert_eq!(shown(&module), 0.0, "a reset holds no note");
        let _ = run(&mut module, &tables, &[0.0], &[], &[pitch(cents)], &[0.0]);
        assert_eq!(shown(&module), note, "{cents} cents");
    }
    let _ = run(&mut module, &tables, &[1.0], &[], &[pitch(0.0)], &[0.0]);
    assert_eq!(shown(&module), 0.0, "an empty scale holds no note");
}
