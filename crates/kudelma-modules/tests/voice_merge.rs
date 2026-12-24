//! Voice merge acceptance checks, including its declared gate normal.
use kudelma_core::{input, output, param};
use kudelma_modules::voice::MERGE;
use kudelma_test::{Harness, Signal};

/// An unpatched gate makes all voices active; sum and average ignore gates.
#[test]
fn merge_modes_and_single_voice() {
    for (mode, expected) in [(0, 9.0), (1, 3.0), (2, 2.0), (3, 2.0), (4, 4.0)] {
        let h = Harness::new(&MERGE)
            .frames(1024)
            .param(param!(MERGE, "mode"), mode as f32)
            .bundle_input(
                input!(MERGE, "in"),
                vec![Signal::constant(2.0), Signal::constant(3.0), Signal::constant(4.0)],
            );
        assert!(
            h.check_block_sizes()
                .output(output!(MERGE, "out"))
                .iter()
                .all(|v| *v == expected)
        );
        h.check_copy_state(389);
        let single = Harness::new(&MERGE)
            .frames(1024)
            .param(param!(MERGE, "mode"), mode as f32)
            .input(input!(MERGE, "in"), Signal::from_fn(|f| f as f32 / 1024.0))
            .check_block_sizes();
        assert_eq!(single.output(output!(MERGE, "out"))[777], 777.0 / 1024.0);
    }
    for (mode, expected) in [(0.0, 36.0), (1.0, 4.5)] {
        let render = Harness::new(&MERGE)
            .frames(1024)
            .param(param!(MERGE, "mode"), mode)
            .bundle_input(
                input!(MERGE, "in"),
                (1..=8).map(|v| Signal::constant(v as f32)).collect(),
            )
            .bundle_input(input!(MERGE, "gate"), (0..8).map(|_| Signal::constant(0.0)).collect())
            .check_block_sizes();
        assert!(render.output(output!(MERGE, "out")).iter().all(|v| *v == expected));
    }
}

/// Selection follows gate edges and holds when all voices stop, including ties.
#[test]
fn selection_holds_between_edges_and_after_release() {
    for mode in [2.0, 3.0, 4.0] {
        let rendered = Harness::new(&MERGE)
            .frames(1024)
            .param(param!(MERGE, "mode"), mode)
            .bundle_input(
                input!(MERGE, "in"),
                vec![
                    Signal::from_fn(|f| if f < 200 { 1.0 } else { 5.0 }),
                    Signal::constant(2.0),
                ],
            )
            .bundle_input(
                input!(MERGE, "gate"),
                vec![
                    Signal::from_fn(|f| if (100..400).contains(&f) { 1.0 } else { 0.0 }),
                    Signal::from_fn(|f| if (300..500).contains(&f) { 1.0 } else { 0.0 }),
                ],
            )
            .check_block_sizes();
        let out = rendered.output(output!(MERGE, "out"));
        assert_eq!(out[0], 1.0);
        assert_eq!(out[100], 1.0);
        assert_eq!(out[250], 5.0);
        assert_eq!(out[300], if mode == 4.0 { 5.0 } else { 2.0 });
        assert_eq!(out[450], 2.0);
        assert_eq!(out[900], 2.0);
    }
    let ties = Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), 2.0)
        .bundle_input(input!(MERGE, "in"), vec![Signal::constant(2.0), Signal::constant(3.0)])
        .check_block_sizes();
    assert_eq!(ties.output(output!(MERGE, "out"))[0], 2.0);
}

/// Missing gate voices read 1, while a mono gate fans out to every voice.
#[test]
fn narrower_gate_bundle_uses_the_declared_normal() {
    let h = Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), 4.0)
        .bundle_input(
            input!(MERGE, "in"),
            vec![Signal::constant(1.0), Signal::constant(2.0), Signal::constant(3.0)],
        );
    let padded = h
        .bundle_input(
            input!(MERGE, "gate"),
            vec![Signal::constant(0.0), Signal::constant(0.0)],
        )
        .check_block_sizes();
    assert!(padded.output(output!(MERGE, "out")).iter().all(|v| *v == 3.0));
    let mono = Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), 4.0)
        .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(3.0)])
        .input(
            input!(MERGE, "gate"),
            Signal::from_fn(|f| if f >= 100 { 1.0 } else { 0.0 }),
        )
        .check_block_sizes();
    assert_eq!(mono.output(output!(MERGE, "out"))[99], 1.0);
    assert_eq!(mono.output(output!(MERGE, "out"))[100], 3.0);
}

/// Selection compares stereo means and carries both sides of the selected voice.
#[test]
fn stereo_selection_and_gate_width() {
    let rendered = Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), 4.0)
        .stereo_bundle_input(
            input!(MERGE, "in"),
            vec![
                [Signal::constant(8.0), Signal::constant(-6.0)],
                [Signal::constant(2.0), Signal::constant(4.0)],
            ],
        )
        .check_block_sizes();
    assert_eq!(rendered.voice_output(output!(MERGE, "out"), 0, 0)[0], 2.0);
    assert_eq!(rendered.voice_output(output!(MERGE, "out"), 0, 1)[0], 4.0);
    let mono = Harness::new(&MERGE)
        .frames(1024)
        .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(2.0)])
        .stereo_bundle_input(
            input!(MERGE, "gate"),
            vec![[Signal::constant(1.0), Signal::constant(1.0)]],
        )
        .check_block_sizes();
    // A mono `in` gives a mono `out` and a mono `gate`, whatever the gate's width.
    assert_eq!(mono.outputs().len(), 2);
}

/// A right-side gate is still the gate of that voice, using stereo gate maximum.
#[test]
fn either_stereo_gate_side_can_select_a_voice() {
    let render = Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), 4.0)
        .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(2.0)])
        .stereo_bundle_input(
            input!(MERGE, "gate"),
            vec![
                [Signal::constant(0.0), Signal::constant(0.0)],
                [Signal::constant(0.0), Signal::constant(1.0)],
            ],
        )
        .check_block_sizes();
    assert_eq!(render.output(output!(MERGE, "out"))[0], 2.0);
}

/// Switching into a selection mode chooses from the currently active chord.
#[test]
fn selection_modes_reselect_immediately_when_the_effective_mode_changes() {
    let render = Harness::new(&MERGE)
        .frames(1024)
        .bundle_input(
            input!(MERGE, "in"),
            vec![
                Signal::constant(0.0),
                Signal::constant(3.0),
                Signal::constant(1.0),
                Signal::constant(2.0),
            ],
        )
        .bundle_input(
            input!(MERGE, "gate"),
            vec![
                Signal::constant(0.0),
                Signal::from_fn(|f| if f >= 100 { 1.0 } else { 0.0 }),
                Signal::from_fn(|f| if f >= 150 { 1.0 } else { 0.0 }),
                Signal::from_fn(|f| if f >= 200 { 1.0 } else { 0.0 }),
            ],
        )
        .param_at(300.0 / 48000.0, param!(MERGE, "mode"), 2.0)
        .param_at(400.0 / 48000.0, param!(MERGE, "mode"), 3.0)
        .param_at(500.0 / 48000.0, param!(MERGE, "mode"), 4.0)
        .check_block_sizes();
    assert_eq!(render.output(output!(MERGE, "out"))[299], 6.0);
    assert_eq!(render.output(output!(MERGE, "out"))[300], 2.0);
    assert_eq!(render.output(output!(MERGE, "out"))[400], 1.0);
    assert_eq!(render.output(output!(MERGE, "out"))[500], 3.0);
}

/// A four-voice bundle with every gate high and `first` on voice 1, the
/// others 2, 3, and 4 (or 4, 3, 2 descending), in the given mode.
fn ranked(mode: f32, first: f32) -> Harness {
    Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), mode)
        .bundle_input(
            input!(MERGE, "in"),
            vec![
                Signal::constant(first),
                Signal::constant(3.0),
                Signal::constant(2.0),
                Signal::constant(4.0),
            ],
        )
}

/// A non-finite voice never wins Lowest or Highest over a finite one (#794),
/// wherever it sits in the bundle.
#[test]
fn a_non_finite_voice_never_wins_lowest_or_highest() {
    for (mode, first, expected) in [
        (3.0, f32::NAN, 2.0),
        (4.0, f32::NAN, 4.0),
        (3.0, f32::NEG_INFINITY, 2.0),
        (4.0, f32::INFINITY, 4.0),
        // The other sign already loses, and must still lose.
        (3.0, f32::INFINITY, 2.0),
        (4.0, f32::NEG_INFINITY, 4.0),
    ] {
        let out = ranked(mode, first).check_block_sizes();
        assert!(
            out.output(output!(MERGE, "out")).iter().all(|v| *v == expected),
            "mode {mode}, voice 1 {first}"
        );
    }
}

/// With every playing voice NaN, the tie rule picks voice 1 and its NaN passes
/// through unchanged, at every block size.
#[test]
fn all_non_finite_voices_keep_the_lowest_index() {
    let bits = [0x7fc0_0001, 0x7fc0_0002, 0x7fc0_0003, 0x7fc0_0004];
    for mode in [3.0, 4.0] {
        let h = Harness::new(&MERGE)
            .frames(1024)
            .param(param!(MERGE, "mode"), mode)
            .bundle_input(
                input!(MERGE, "in"),
                bits.into_iter().map(|b| Signal::constant(f32::from_bits(b))).collect(),
            );
        for block in kudelma_test::BLOCK_SIZES {
            let render = h.render_with_block(block);
            assert!(
                render
                    .output(output!(MERGE, "out"))
                    .iter()
                    .all(|v| v.to_bits() == bits[0]),
                "mode {mode}, block {block}: every frame must carry voice 1's NaN payload"
            );
        }
    }
}

/// Two voices: voice 1 plays frames 100 to 400 at the lower value, voice 2
/// frames 300 to 600 at the higher value.
fn handed_off(mode: f32) -> kudelma_test::Render {
    Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), mode)
        .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(2.0)])
        .bundle_input(
            input!(MERGE, "gate"),
            vec![
                Signal::from_fn(|f| if (100..400).contains(&f) { 1.0 } else { 0.0 }),
                Signal::from_fn(|f| if (300..600).contains(&f) { 1.0 } else { 0.0 }),
            ],
        )
        .check_block_sizes()
}

/// The `gate` output follows the chosen voice in the selection modes and any
/// voice in Sum and Average, and a hand-off between held voices has no low
/// sample (#793).
#[test]
fn the_gate_output_follows_the_voice_out_follows() {
    for mode in [0.0, 1.0, 2.0, 3.0, 4.0] {
        let render = handed_off(mode);
        let gate = render.output(output!(MERGE, "gate"));
        // Low before any gate and after every gate falls.
        assert_eq!(gate[50], 0.0, "mode {mode}");
        assert_eq!(gate[700], 0.0, "mode {mode}");
        // High on every frame from the first rise to the last fall: Lowest
        // hands off from voice 1 to voice 2 on frame 400 with no low sample.
        assert!(gate[100..600].iter().all(|v| *v == 1.0), "mode {mode}");
    }
    // Lowest follows voice 1 and then hands off to voice 2.
    let lowest = handed_off(3.0);
    assert_eq!(lowest.output(output!(MERGE, "out"))[350], 1.0);
    assert_eq!(lowest.output(output!(MERGE, "out"))[400], 2.0);
}

/// Every gate low gives a low output in every mode, and an unpatched `gate`
/// input gives 1.
#[test]
fn the_gate_output_is_low_when_all_are_low_and_one_when_unpatched() {
    for mode in [0.0, 1.0, 2.0, 3.0, 4.0] {
        let low = Harness::new(&MERGE)
            .frames(512)
            .param(param!(MERGE, "mode"), mode)
            .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(2.0)])
            .bundle_input(
                input!(MERGE, "gate"),
                vec![Signal::constant(0.0), Signal::constant(0.0)],
            )
            .check_block_sizes();
        assert!(
            low.output(output!(MERGE, "gate")).iter().all(|v| *v == 0.0),
            "mode {mode}"
        );
        let unpatched = Harness::new(&MERGE)
            .frames(512)
            .param(param!(MERGE, "mode"), mode)
            .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(2.0)])
            .check_block_sizes();
        assert!(
            unpatched.output(output!(MERGE, "gate")).iter().all(|v| *v == 1.0),
            "mode {mode}"
        );
    }
}

/// A one-voice `in` passes its gate through, value and all.
#[test]
fn a_single_voice_passes_its_gate_through() {
    for mode in [0.0, 1.0, 2.0, 3.0, 4.0] {
        let render = Harness::new(&MERGE)
            .frames(512)
            .param(param!(MERGE, "mode"), mode)
            .input(input!(MERGE, "in"), Signal::constant(0.5))
            .input(
                input!(MERGE, "gate"),
                Signal::from_fn(|f| if f % 100 < 50 { 0.8 } else { 0.0 }),
            )
            .check_block_sizes();
        let gate = render.output(output!(MERGE, "gate"));
        assert_eq!(gate[10], 0.8, "mode {mode}");
        assert_eq!(gate[60], 0.0, "mode {mode}");
    }
}

/// A stereo `in` makes `gate` stereo, with two equal sides.
#[test]
fn a_stereo_input_gives_equal_gate_sides() {
    let render = Harness::new(&MERGE)
        .frames(512)
        .param(param!(MERGE, "mode"), 3.0)
        .stereo_bundle_input(
            input!(MERGE, "in"),
            vec![
                [Signal::constant(1.0), Signal::constant(1.5)],
                [Signal::constant(2.0), Signal::constant(2.5)],
            ],
        )
        .bundle_input(
            input!(MERGE, "gate"),
            vec![
                Signal::from_fn(|f| if f < 200 { 1.0 } else { 0.0 }),
                Signal::constant(0.0),
            ],
        )
        .check_block_sizes();
    assert_eq!(
        render.voice_output(output!(MERGE, "gate"), 0, 0),
        render.voice_output(output!(MERGE, "gate"), 0, 1)
    );
    assert_eq!(render.voice_output(output!(MERGE, "gate"), 0, 0)[100], 1.0);
    assert_eq!(render.voice_output(output!(MERGE, "gate"), 0, 0)[300], 0.0);
}

/// `handed_off` with the Hand-off choice set: 0 Legato, 1 Retrigger.
fn handed_off_with(mode: f32, handoff: f32) -> kudelma_test::Render {
    Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), mode)
        .param(param!(MERGE, "hand_off"), handoff)
        .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(2.0)])
        .bundle_input(
            input!(MERGE, "gate"),
            vec![
                Signal::from_fn(|f| if (100..400).contains(&f) { 1.0 } else { 0.0 }),
                Signal::from_fn(|f| if (300..600).contains(&f) { 1.0 } else { 0.0 }),
            ],
        )
        .check_block_sizes()
}

/// The frames from 100 to 600 where `gate` is not 1.
fn low_frames(render: &kudelma_test::Render) -> Vec<usize> {
    (100..600)
        .filter(|&f| render.output(output!(MERGE, "gate"))[f] != 1.0)
        .collect()
}

/// In Retrigger, a hand-off between held voices writes exactly 0 to `gate`
/// for one sample, and `out` takes the new voice on that same sample (#804).
/// Last and Highest hand off when voice 2 rises (a new voice that wins),
/// Lowest when voice 1 is released.
#[test]
fn retrigger_drops_the_gate_for_one_sample_on_a_hand_off() {
    for (mode, frame) in [(2.0, 300), (3.0, 400), (4.0, 300)] {
        let render = handed_off_with(mode, 1.0);
        assert_eq!(low_frames(&render), [frame], "mode {mode}");
        assert_eq!(render.output(output!(MERGE, "gate"))[frame], 0.0, "mode {mode}");
        assert_eq!(render.output(output!(MERGE, "out"))[frame - 1], 1.0, "mode {mode}");
        assert_eq!(render.output(output!(MERGE, "out"))[frame], 2.0, "mode {mode}");
    }
}

/// Legato, the default, keeps the gate high through the same hand-offs, and
/// Sum and Average ignore the choice.
#[test]
fn legato_and_the_aggregate_modes_never_drop_the_gate() {
    for mode in [2.0, 3.0, 4.0] {
        assert_eq!(low_frames(&handed_off_with(mode, 0.0)), [0usize; 0], "mode {mode}");
    }
    for mode in [0.0, 1.0] {
        assert_eq!(low_frames(&handed_off_with(mode, 1.0)), [0usize; 0], "mode {mode}");
    }
}

/// Entering a selection mode from Sum, switching Retrigger on, and the first
/// frame after a reset only establish the choice: none of them drops the
/// gate, even when the choice moves on that frame. A later hand-off does.
#[test]
fn establishing_the_choice_is_not_a_hand_off() {
    let gates = || {
        vec![
            Signal::from_fn(|f| if (100..400).contains(&f) { 1.0 } else { 0.0 }),
            Signal::from_fn(|f| if (300..600).contains(&f) { 1.0 } else { 0.0 }),
        ]
    };
    let values = || vec![Signal::constant(1.0), Signal::constant(2.0)];
    // From Sum into Highest at frame 350 moves the choice to voice 2.
    let from_sum = Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "hand_off"), 1.0)
        .bundle_input(input!(MERGE, "in"), values())
        .bundle_input(input!(MERGE, "gate"), gates())
        .param_at(350.0 / 48000.0, param!(MERGE, "mode"), 4.0)
        .check_block_sizes();
    assert_eq!(from_sum.output(output!(MERGE, "out"))[350], 2.0);
    assert_eq!(low_frames(&from_sum), [0usize; 0]);
    // Retrigger switched on at frame 300, where Last moves to voice 2.
    let switched_on = Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), 2.0)
        .bundle_input(input!(MERGE, "in"), values())
        .bundle_input(input!(MERGE, "gate"), gates())
        .param_at(300.0 / 48000.0, param!(MERGE, "hand_off"), 1.0)
        .check_block_sizes();
    assert_eq!(switched_on.output(output!(MERGE, "out"))[300], 2.0);
    assert_eq!(low_frames(&switched_on), [0usize; 0]);
    // Both voices held from frame 0: Highest moves from voice 1 to voice 2
    // on the first frame, with no low sample.
    let first_frame = Harness::new(&MERGE)
        .frames(256)
        .param(param!(MERGE, "mode"), 4.0)
        .param(param!(MERGE, "hand_off"), 1.0)
        .bundle_input(input!(MERGE, "in"), values())
        .check_block_sizes();
    assert_eq!(first_frame.output(output!(MERGE, "out"))[0], 2.0);
    assert!(first_frame.output(output!(MERGE, "gate")).iter().all(|v| *v == 1.0));
}

/// A change between selection modes that moves the choice is a hand-off.
#[test]
fn a_change_between_selection_modes_hands_off() {
    let render = Harness::new(&MERGE)
        .frames(1024)
        .param(param!(MERGE, "mode"), 3.0)
        .param(param!(MERGE, "hand_off"), 1.0)
        .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(2.0)])
        .param_at(200.0 / 48000.0, param!(MERGE, "mode"), 4.0)
        .check_block_sizes();
    let gate = render.output(output!(MERGE, "gate"));
    assert_eq!((0..1024).filter(|&f| gate[f] != 1.0).collect::<Vec<_>>(), [200]);
    assert_eq!(render.output(output!(MERGE, "out"))[200], 2.0);
}

/// Hand-offs on two frames in a row give two low samples, each with the new
/// voice on `out`.
#[test]
fn consecutive_hand_offs_each_drop_the_gate() {
    let rise = |at: usize| Signal::from_fn(move |f| if f >= at { 1.0 } else { 0.0 });
    let render = Harness::new(&MERGE)
        .frames(512)
        .param(param!(MERGE, "mode"), 2.0)
        .param(param!(MERGE, "hand_off"), 1.0)
        .bundle_input(
            input!(MERGE, "in"),
            vec![Signal::constant(1.0), Signal::constant(2.0), Signal::constant(3.0)],
        )
        .bundle_input(input!(MERGE, "gate"), vec![rise(100), rise(200), rise(201)])
        .check_block_sizes();
    let gate = render.output(output!(MERGE, "gate"));
    assert_eq!((100..512).filter(|&f| gate[f] != 1.0).collect::<Vec<_>>(), [200, 201]);
    assert_eq!(render.output(output!(MERGE, "out"))[200], 2.0);
    assert_eq!(render.output(output!(MERGE, "out"))[201], 3.0);
}

/// Stereo gates: a voice is high when either side is, and a hand-off writes
/// 0 on both sides of `gate`.
#[test]
fn a_stereo_hand_off_drops_both_gate_sides() {
    let render = Harness::new(&MERGE)
        .frames(512)
        .param(param!(MERGE, "mode"), 3.0)
        .param(param!(MERGE, "hand_off"), 1.0)
        .stereo_bundle_input(
            input!(MERGE, "in"),
            vec![
                [Signal::constant(1.0), Signal::constant(1.0)],
                [Signal::constant(2.0), Signal::constant(2.0)],
            ],
        )
        .stereo_bundle_input(
            input!(MERGE, "gate"),
            vec![
                [
                    Signal::from_fn(|f| if f < 200 { 1.0 } else { 0.0 }),
                    Signal::constant(0.0),
                ],
                [Signal::constant(0.0), Signal::constant(1.0)],
            ],
        )
        .check_block_sizes();
    for side in 0..2 {
        let gate = render.voice_output(output!(MERGE, "gate"), 0, side);
        assert_eq!(
            (0..512).filter(|&f| gate[f] != 1.0).collect::<Vec<_>>(),
            [200],
            "side {side}"
        );
    }
    assert_eq!(render.output(output!(MERGE, "out"))[200], 2.0);
}

/// A hand-off needs the old voice to be high on the frame before. In Last,
/// voice 1 is released at 200 and voice 2 rises at 300: the choice moves
/// from a low voice to a high one, so Retrigger writes no low frame there and
/// renders bit for bit as Legato does.
#[test]
fn a_move_from_a_released_voice_is_not_a_hand_off() {
    let render = |handoff: f32| {
        Harness::new(&MERGE)
            .frames(512)
            .param(param!(MERGE, "mode"), 2.0)
            .param(param!(MERGE, "hand_off"), handoff)
            .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(2.0)])
            .bundle_input(
                input!(MERGE, "gate"),
                vec![
                    Signal::from_fn(|f| if (100..200).contains(&f) { 1.0 } else { 0.0 }),
                    Signal::from_fn(|f| if (300..400).contains(&f) { 1.0 } else { 0.0 }),
                ],
            )
            .check_block_sizes()
    };
    let retrigger = render(1.0);
    assert_eq!(retrigger.output(output!(MERGE, "gate"))[300], 1.0);
    assert_eq!(retrigger.output(output!(MERGE, "out"))[300], 2.0);
    assert_eq!(retrigger.outputs(), render(0.0).outputs());
}

/// `reset()` forgets the last choice, so the first frame after it only
/// establishes one (a stale choice of voice 2 would write 0 at frame 0), and
/// a copy taken on the hand-off frame drops the gate as the running instance
/// does.
#[test]
fn reset_and_copy_keep_the_hand_off_rule() {
    let rise = |at: usize| Signal::from_fn(move |f| if f >= at { 1.0 } else { 0.0 });
    let harness = Harness::new(&MERGE)
        .frames(512)
        .param(param!(MERGE, "mode"), 2.0)
        .param(param!(MERGE, "hand_off"), 1.0)
        .bundle_input(input!(MERGE, "in"), vec![Signal::constant(1.0), Signal::constant(2.0)])
        .bundle_input(input!(MERGE, "gate"), vec![Signal::constant(1.0), rise(100)]);
    let render = harness.check_block_sizes();
    assert_eq!(render.output(output!(MERGE, "gate"))[100], 0.0);
    harness.check_reset();
    assert!(harness.check_copy_state(100));
}
