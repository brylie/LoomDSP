//! Slot swaps in the engine (`docs/design/sub-patches.md`, Slots and "How
//! a swap crossfades"; FR-ENCAP-08, FR-GRAPH-05). A swap is ordinary graph
//! edits: the new part and one swap fade per role output join the running
//! graph at a buffer boundary, both parts run for 10 ms, and the leaving
//! part and the fade go once the fade is done. The engine learns nothing
//! new, so what the render shows is the parts' own output through the
//! fade's equal-power law.

use crate::common;

use common::SAMPLE_RATE;
use kudelma_core::{EngineConfig, EngineParts, ModuleId, OutputSafety, Registry, create_engine, input};
use kudelma_modules::{env, filter, io, level, osc, structure, test_modules};
use kudelma_patch::{FlatIds, Hierarchy, Layout, Patch};
use std::sync::Arc;

/// Noise into a Filter slot holding a Multimode Filter, into the output, at the top
/// level. The slot's cutoff is low, so the Multimode Filter and the Ladder sound
/// clearly different.
const NOISE_SLOT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Noise slot"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1"),
        PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"cutoff": 300.0, "resonance": 0.195737}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "in")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)
"#;

/// The frame the swap lands on, and the fade's length at the test rate.
const SWAP_AT: usize = 2_000;
const FADE: usize = 480;
const FRAMES: usize = 6_000;

/// The built-in modules and the test ones, so a slot can hold
/// `test.modulator`.
fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    Arc::new(registry)
}

/// An engine with `text` loaded, output safety off, and its hierarchy.
fn load(text: &str) -> (EngineParts, Hierarchy) {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(registry(), config);
    let patch = Patch::from_ron(text).unwrap();
    let mut ids = FlatIds::new();
    patch
        .load_with_ids(&mut parts.controller, &mut ids)
        .expect("the patch loads");
    let hierarchy =
        Hierarchy::from_patch(&patch, parts.controller.graph(), ids, parts.controller.registry()).expect("reads");
    (parts, hierarchy)
}

/// Renders `frames` frames in buffers of `block`, with a shorter buffer
/// before `at`, so the edit `edit` lands on frame `at` at every block
/// size, and `between` runs before each buffer after it.
fn render_edit_at(
    parts: &mut EngineParts,
    frames: usize,
    block: usize,
    at: usize,
    edit: impl FnOnce(&mut EngineParts),
    mut between: impl FnMut(usize, &mut EngineParts),
) -> Vec<f32> {
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    let mut position = 0;
    let mut edit = Some(edit);
    while position < frames {
        if position == at
            && let Some(edit) = edit.take()
        {
            edit(parts);
        }
        if position > at {
            between(position, parts);
        }
        let end = if position < at {
            at.min(position + block)
        } else {
            frames.min(position + block)
        };
        parts
            .engine
            .process(&mut left[position..end], &mut right[position..end]);
        position = end;
    }
    left
}

/// Renders the patch at `block` frames per buffer, swapping the slot to
/// `kind` at `SWAP_AT` and finishing the fade when every fade reports
/// done, if `finish`. Returns the left channel and the frame the finish
/// landed on.
fn render_swap(block: usize, kind: &str, finish: bool) -> (Vec<f32>, Option<usize>) {
    let (mut parts, hierarchy) = load(NOISE_SLOT);
    // Both closures edit the hierarchy, one after the other.
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let slot = ModuleId(9);
    let layout = |_: u32| Layout::default();
    let mut finished = None;
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        block,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(&mut parts.controller, &layout, slot, kind)
                .expect("the part fills Filter");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |position, parts| {
            if finish && finished.is_none() {
                let mut hierarchy = hierarchy.borrow_mut();
                let fading = hierarchy.fading_slots();
                let done = !fading.is_empty()
                    && fading
                        .iter()
                        .all(|(_, fades)| fades.iter().all(|f| parts.controller.display(*f, 0) == Some(1.0)));
                if done {
                    hierarchy.finish_all_fades(&mut parts.controller);
                    hierarchy.sync(&mut parts.controller).expect("syncs");
                    parts.controller.commit().expect("commits");
                    finished = Some(position);
                }
            }
        },
    );
    (left, finished)
}

/// Renders the patch with no swap.
fn render_plain(block: usize) -> Vec<f32> {
    let (mut parts, _) = load(NOISE_SLOT);
    render_edit_at(&mut parts, FRAMES, block, SWAP_AT, |_| {}, |_, _| {})
}

/// The first frame after the swap is the leaving part alone, the output
/// never goes silent or infinite through the fade, and after the fade the
/// output is the new part's: it differs from the Multimode Filter's render (sub-patches.md,
/// How a swap crossfades, point 2).
#[test]
fn a_swap_starts_on_the_leaving_part_and_ends_on_the_new_one() {
    let plain = render_plain(512);
    let (swapped, finished) = render_swap(512, &filter::LADDER.kind(), true);
    assert_eq!(
        swapped[..=SWAP_AT],
        plain[..=SWAP_AT],
        "up to and including the swap frame"
    );
    assert!(swapped.iter().all(|v| v.is_finite()));
    let after = &swapped[SWAP_AT + FADE..];
    assert!(after.iter().any(|v| v.abs() > 1e-4), "the ladder plays");
    assert_ne!(
        after,
        &plain[SWAP_AT + FADE..],
        "the ladder is not the Multimode Filter"
    );
    let finished = finished.expect("the fade finished during the render");
    assert!(finished > SWAP_AT + FADE && finished < FRAMES, "{finished}");
}

/// Finishing the fade (removing the leaving part and the fade) changes
/// nothing the player hears: the render with the finish is bit-identical
/// to the one that leaves the fade in place, because a finished fade
/// outputs the new part exactly (point 3).
#[test]
fn finishing_the_fade_is_bit_identical_to_leaving_it() {
    let (with_finish, finished) = render_swap(77, &filter::LADDER.kind(), true);
    let (without, _) = render_swap(77, &filter::LADDER.kind(), false);
    assert!(finished.is_some());
    assert_eq!(with_finish, without);
}

/// The swap lands on the same frame at every block size, so the renders
/// are bit-identical (AGENTS.md, rule 2).
#[test]
fn a_swap_renders_the_same_at_every_block_size() {
    let (at_1, _) = render_swap(1, &filter::LADDER.kind(), false);
    let (at_77, _) = render_swap(77, &filter::LADDER.kind(), false);
    let (at_512, _) = render_swap(512, &filter::LADDER.kind(), false);
    assert_eq!(at_1, at_77);
    assert_eq!(at_1, at_512);
}

/// The fade's gains follow the quarter circle. The leaving Multimode Filter plays as it
/// would have, so its sample is the plain render's; solving the fade law
/// for the ladder's sample at the middle of the fade gives a sensible
/// value, the first fade frame is the Multimode Filter alone, and the frame after the
/// fade is the ladder alone.
#[test]
fn the_fade_mixes_the_two_parts_equal_power() {
    let plain = render_plain(1);
    let (swapped, _) = render_swap(1, &filter::LADDER.kind(), false);
    // out = a·cos θ + b·sin θ, with a known from the plain render.
    let i = SWAP_AT + FADE / 2;
    let theta = std::f32::consts::FRAC_PI_4;
    let a = plain[i];
    let b = (swapped[i] - a * theta.cos()) / theta.sin();
    assert!(b.is_finite() && b.abs() < 4.0, "a sensible ladder sample: {b}");
    assert_eq!(swapped[SWAP_AT], plain[SWAP_AT]);
    let after = SWAP_AT + FADE + 1;
    assert_ne!(swapped[after], plain[after]);
}

/// A sine through an amplifier whose gain a 30 Hz LFO in a Modulator slot
/// drives through an assignment, so the slot's output is a modulation
/// source and not a cable. One LFO cycle fits the steady window before the
/// swap, so that window's largest step is the signal's own.
const LFO_SLOT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "LFO slot"),
    modules: [
        PatchModule(id: 1, kind: "core.phase.generator@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1"),
        PatchModule(id: 3, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
        PatchModule(id: 5, kind: "core.clock.transport@1"),
        PatchModule(id: 6, kind: "core.mod.lfo@1", params: {"rate": 30.0}),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.modulator@1", part: Some(6)))),
    ],
    cables: [
        PatchCable(from: (1, "phase"), to: (2, "phase")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
    modulation: [PatchModulation(source: (9, "out"), target: (3, "gain"), depth: 0.4)],
)
"#;

/// Swapping a Modulator slot that drives a parameter through an
/// assignment fades too: the gain moves from the LFO's value to the
/// test modulator's through the fade, so no step in the swap window is larger
/// than the steady audio on either side allows plus the fade's own gain
/// change (sub-patches.md, How a swap crossfades, point 2).
#[test]
fn a_modulation_source_slot_swaps_through_the_fade() {
    let (mut parts, hierarchy) = load(LFO_SLOT);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let mut finished = None;
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        1,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(
                    &mut parts.controller,
                    &layout,
                    ModuleId(9),
                    &test_modules::MODULATOR.kind(),
                )
                .expect("the test modulator fills Modulator");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |position, parts| {
            if finished.is_none() {
                let mut hierarchy = hierarchy.borrow_mut();
                let fading = hierarchy.fading_slots();
                let done = !fading.is_empty()
                    && fading
                        .iter()
                        .all(|(_, fades)| fades.iter().all(|f| parts.controller.display(*f, 0) == Some(1.0)));
                if done {
                    hierarchy.finish_all_fades(&mut parts.controller);
                    hierarchy.sync(&mut parts.controller).expect("syncs");
                    parts.controller.commit().expect("commits");
                    finished = Some(position);
                }
            }
        },
    );
    let finished = finished.expect("the fade finished");
    let max_step = |s: &[f32]| s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    let peak = |s: &[f32]| s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let limit = |steady: &[f32]| max_step(steady) + peak(steady) * (std::f32::consts::FRAC_PI_2 / FADE as f32) + 1e-6;
    let before = &left[SWAP_AT - 2_000..SWAP_AT];
    let after = &left[finished + 200..finished + 2_200];
    assert!(peak(after) > 1e-3, "the sine plays");
    let bound = limit(before).max(limit(after));
    let across = max_step(&left[SWAP_AT - 1..finished + 200]);
    assert!(across <= bound, "swap step {across} > {bound}");
    // The assignment started at the fade and ends at the new part.
    let graph = parts.controller.graph();
    let part = graph
        .nodes()
        .find(|(_, n)| n.descriptor.id == test_modules::MODULATOR.id)
        .map(|(id, _)| id)
        .expect("the test modulator");
    assert!(graph.assignments().all(|(_, a)| a.source.module == part));
}

/// [`NOISE_SLOT`] with an LFO on the Filter role's cutoff.
const MODULATED_SLOT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Modulated slot"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1"),
        PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"cutoff": 300.0, "resonance": 0.195737}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
        PatchModule(id: 5, kind: "core.mod.lfo@1", params: {"rate": 3.0}),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "in")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
    modulation: [PatchModulation(source: (5, "out"), target: (9, "cutoff"), depth: 0.3)],
)
"#;

/// A slot swap and its finish only rearrange: every cable onto and off the
/// Swap fade switches, so no input fades (live patching spec, rule 9). A
/// modulated role parameter ramps out on the leaving part only; the new
/// part has it from its first frame.
#[test]
fn a_swap_and_its_finish_fade_no_cable() {
    for (text, leaving) in [(NOISE_SLOT, 0), (MODULATED_SLOT, 1)] {
        let (mut parts, hierarchy) = load(text);
        let hierarchy = std::cell::RefCell::new(hierarchy);
        let layout = |_: u32| Layout::default();
        let mut start = None;
        let mut finish = None;
        render_edit_at(
            &mut parts,
            FRAMES,
            64,
            SWAP_AT,
            |parts| {
                let mut hierarchy = hierarchy.borrow_mut();
                hierarchy
                    .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::LADDER.kind())
                    .expect("the ladder fills Filter");
                hierarchy.sync(&mut parts.controller).expect("syncs");
                start = Some(parts.controller.commit().expect("commits").cable_fades);
            },
            |_, parts| {
                if finish.is_none() {
                    let mut hierarchy = hierarchy.borrow_mut();
                    let fading = hierarchy.fading_slots();
                    let done = !fading.is_empty()
                        && fading
                            .iter()
                            .all(|(_, fades)| fades.iter().all(|f| parts.controller.display(*f, 0) == Some(1.0)));
                    if done {
                        hierarchy.finish_all_fades(&mut parts.controller);
                        hierarchy.sync(&mut parts.controller).expect("syncs");
                        finish = Some(parts.controller.commit().expect("commits").cable_fades);
                    }
                }
            },
        );
        assert_eq!(start, Some(leaving), "the swap: only a leaving contribution ramps out");
        assert_eq!(finish, Some(0), "the finish switches");
    }
}

/// A swap during a fade, as the app makes it: the first fade is finished
/// in its own commit, then the swap commits. The output moves off the
/// unfinished fade onto the part it was fading to, so it fades once from
/// the mix, then switches onto the new fade, with no step larger than the
/// steady sound allows (rule 9, sub-patches.md point 5).
#[test]
fn a_swap_during_a_fade_fades_the_step_it_leaves() {
    let (mut parts, hierarchy) = load(NOISE_SLOT);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let mut second = None;
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        1,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::LADDER.kind())
                .expect("the ladder fills Filter");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |position, parts| {
            if position == SWAP_AT + FADE / 2 {
                let mut hierarchy = hierarchy.borrow_mut();
                hierarchy.finish_all_fades(&mut parts.controller);
                hierarchy.sync(&mut parts.controller).expect("syncs");
                let finish = parts.controller.commit().expect("commits").cable_fades;
                hierarchy
                    .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::ONEPOLE.kind())
                    .expect("the one-pole fills Filter");
                hierarchy.sync(&mut parts.controller).expect("syncs");
                let swap = parts.controller.commit().expect("commits").cable_fades;
                second = Some((finish, swap));
            }
        },
    );
    let (finish, swap) = second.expect("the second swap ran");
    assert!(finish > 0, "moving off the unfinished fade fades");
    assert_eq!(swap, 0, "moving onto the new fade switches");
    assert!(left.iter().all(|v| v.is_finite()));
    let max_step = |s: &[f32]| s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    let peak = |s: &[f32]| s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    // The steady sound on either side, plus the cable fade's slope (held
    // and signal at most two peaks apart) and the swap fade's.
    let limit = |steady: &[f32]| {
        max_step(steady)
            + 2.0 * peak(steady) / 240.0
            + peak(steady) * (std::f32::consts::FRAC_PI_2 / FADE as f32)
            + 1e-6
    };
    let second_at = SWAP_AT + FADE / 2;
    let bound = limit(&left[..SWAP_AT]).max(limit(&left[second_at + 2 * FADE..]));
    let across = max_step(&left[second_at - 1..second_at + 2 * FADE]);
    assert!(across <= bound, "{across} > {bound}");
}

/// The step limit for a swap window: the steady sound's largest step, plus
/// the swap fade's gain change per sample times the peak, plus a cable
/// fade's slope across two peaks.
fn swap_limit(steady: &[f32]) -> f32 {
    let max_step = |s: &[f32]| s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    let peak = steady.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    max_step(steady) + peak * (std::f32::consts::FRAC_PI_2 / FADE as f32) + 2.0 * peak / 240.0 + 1e-6
}

/// The largest step in `window`.
fn largest_step(window: &[f32]) -> f32 {
    window.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max)
}

/// A slot swap with a modulated role parameter: the leaving part's cutoff
/// ramps out while it fades away, and the new part has the modulation from
/// its first frame, so the swap window has no step larger than the swap
/// fade and the cable fade allow.
#[test]
fn a_swap_with_a_modulated_role_parameter_has_no_step() {
    let (mut parts, hierarchy) = load(MODULATED_SLOT);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        1,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::LADDER.kind())
                .expect("the ladder fills Filter");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |_, _| {},
    );
    assert!(left.iter().all(|v| v.is_finite()));
    let bound = swap_limit(&left[SWAP_AT - 1_000..SWAP_AT]).max(swap_limit(&left[FRAMES - 1_000..]));
    let across = largest_step(&left[SWAP_AT - 1..SWAP_AT + 2 * FADE]);
    assert!(across <= bound, "{across} > {bound}");
}

/// A second swap made in one edit during a fade, as `swap_to_module_at`
/// does when it finishes the first fade itself: the output moves from the
/// old fade's blend onto the new fade, so it fades once, with no step.
#[test]
fn a_second_swap_in_one_edit_fades_once() {
    let (mut parts, hierarchy) = load(NOISE_SLOT);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let second_at = SWAP_AT + FADE / 2;
    let mut fades = None;
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        1,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::LADDER.kind())
                .expect("the ladder fills Filter");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |position, parts| {
            if position == second_at {
                let mut hierarchy = hierarchy.borrow_mut();
                hierarchy
                    .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::ONEPOLE.kind())
                    .expect("the one-pole fills Filter");
                hierarchy.sync(&mut parts.controller).expect("syncs");
                fades = Some(parts.controller.commit().expect("commits").cable_fades);
            }
        },
    );
    assert!(
        fades.expect("the second swap ran") > 0,
        "off the unfinished fade, onto the new one"
    );
    assert!(left.iter().all(|v| v.is_finite()));
    let bound = swap_limit(&left[..SWAP_AT]).max(swap_limit(&left[second_at + 2 * FADE..]));
    let across = largest_step(&left[second_at - 1..second_at + 2 * FADE]);
    assert!(across <= bound, "{across} > {bound}");
}

/// The app's two commits for a swap during a fade, with a block of audio
/// between them: the finish fades the output off the blend, and the swap
/// then switches it onto the new fade, where the running fade goes on.
#[test]
fn a_swap_during_a_fade_with_a_block_between_its_commits_has_no_step() {
    let (mut parts, hierarchy) = load(NOISE_SLOT);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    // On a block boundary, about halfway through the fade.
    let second_at = SWAP_AT + 256;
    let mut ran = 0;
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        64,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::LADDER.kind())
                .expect("the ladder fills Filter");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |position, parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            if position == second_at {
                hierarchy.finish_all_fades(&mut parts.controller);
                hierarchy.sync(&mut parts.controller).expect("syncs");
                assert!(parts.controller.commit().expect("commits").cable_fades > 0);
                ran += 1;
            }
            if position == second_at + 64 {
                hierarchy
                    .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::ONEPOLE.kind())
                    .expect("the one-pole fills Filter");
                hierarchy.sync(&mut parts.controller).expect("syncs");
                assert_eq!(parts.controller.commit().expect("commits").cable_fades, 0);
                ran += 1;
            }
        },
    );
    assert_eq!(ran, 2, "both commits ran");
    assert!(left.iter().all(|v| v.is_finite()));
    let bound = swap_limit(&left[..SWAP_AT]).max(swap_limit(&left[second_at + 3 * FADE..]));
    let across = largest_step(&left[second_at - 1..second_at + 3 * FADE]);
    assert!(across <= bound, "{across} > {bound}");
}

/// Pulling the slot's output during its swap fade is the player's own edit,
/// not the swap's rewiring, so it fades like any pulled cable.
#[test]
fn pulling_a_slot_s_output_during_its_fade_fades() {
    let (mut parts, hierarchy) = load(NOISE_SLOT);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let mut fades = None;
    let pulled_at = SWAP_AT + 128;
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        64,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::LADDER.kind())
                .expect("the ladder fills Filter");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |position, parts| {
            if position == pulled_at {
                let input = parts
                    .controller
                    .input(ModuleId(3), input!(io::AUDIO_OUT, "in"))
                    .unwrap();
                parts.controller.disconnect(input).unwrap();
                fades = Some(parts.controller.commit().expect("commits").cable_fades);
            }
        },
    );
    assert!(fades.expect("pulled") > 0);
    // The output fades to silence from the blend it played: no step larger
    // than the swap fade and the cable fade allow.
    let bound = swap_limit(&left[..SWAP_AT]);
    let across = largest_step(&left[pulled_at - 1..pulled_at + 2 * FADE]);
    assert!(across <= bound, "{across} > {bound}");
    assert_eq!(left[FRAMES - 1], 0.0, "silent once the fade ends");
}

/// A Modulator slot holding a test modulator at rate 0 and level 0.5, so
/// it outputs a constant 0.5, into the output.
const HALF_SLOT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Half slot"),
    modules: [
        PatchModule(id: 2, kind: "test.modulator@1", params: {"rate": 0.0, "level": 0.5}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.modulator@1", part: Some(2)))),
    ],
    cables: [
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)
"#;

/// A sub-patch that fills the Modulator role with a constant 0.5.
const HALF_PART: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Half"),
    roles: ["core.role.modulator@1"],
    modules: [
        PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": 0.5}),
        PatchModule(id: 2, kind: "core.struct.output@1", label: Some("out")),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
    ],
)
"#;

/// Swapping a Modulator slot between two parts that both output 0.5 keeps
/// the output at 0.5 through the whole fade, at block sizes 1, 77, and
/// 512: a modulation output fades linearly, so a value both parts share
/// stays put. With equal power it would rise to about 0.707 in the middle
/// (sub-patches.md, How a swap crossfades, point 6; #698).
#[test]
fn a_modulation_output_fades_linearly_so_a_shared_value_stays_put() {
    for block in [1, 77, 512] {
        let (mut parts, hierarchy) = load(HALF_SLOT);
        let hierarchy = std::cell::RefCell::new(hierarchy);
        let layout = |_: u32| Layout::default();
        let part = Patch::from_ron(HALF_PART).unwrap();
        let left = render_edit_at(
            &mut parts,
            FRAMES,
            block,
            SWAP_AT,
            |parts| {
                let mut hierarchy = hierarchy.borrow_mut();
                hierarchy
                    .swap_to_subpatch(&mut parts.controller, &layout, ModuleId(9), &part, None)
                    .expect("the sub-patch fills Modulator");
                hierarchy.sync(&mut parts.controller).expect("syncs");
                parts.controller.commit().expect("commits");
            },
            |_, _| {},
        );
        // From before the swap to the end, every frame holds 0.5.
        for (i, value) in left.iter().enumerate().skip(SWAP_AT - 100) {
            assert!((value - 0.5).abs() < 1e-6, "block {block}, frame {i}: {value}");
        }
    }
}

/// Every built-in module that fills a role with no inputs, alone in a slot
/// of that role at its defaults, moves its output in the second half of
/// its first second, after any glide from its start. A slot's
/// ports are the role's ports, so such a part gets no input at all: a
/// module that moves only when an input does, as Random does on its
/// trigger, would hold one value for ever (module audit A-10, pattern 18).
#[test]
fn a_part_with_no_inputs_moves_on_its_own() {
    let frames = SAMPLE_RATE as usize;
    let mut checked = 0;
    for descriptor in kudelma_modules::ALL.iter().filter(|d| d.id.starts_with("core.")) {
        for fill in descriptor.roles.iter().filter(|f| f.role.inputs.is_empty()) {
            let role = fill.role;
            let output = role.outputs[0].name;
            let text = format!(
                r#"Patch(
    version: 1,
    metadata: Metadata(name: "Alone"),
    modules: [
        PatchModule(id: 2, kind: "{}@{}"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "{}@{}", part: Some(2)))),
    ],
    cables: [
        PatchCable(from: (9, "{output}"), to: (3, "in")),
    ],
)"#,
                descriptor.id, descriptor.version, role.id, role.version
            );
            let (mut parts, _) = load(&text);
            let left = render_edit_at(&mut parts, frames, 512, frames, |_| {}, |_, _| {});
            let (low, high) = left[frames / 2..]
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &x| {
                    (lo.min(x), hi.max(x))
                });
            assert!(
                high - low > 1e-3,
                "{} in a {} slot holds {low} to {high}",
                descriptor.id,
                role.name
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "some module fills a role with no inputs");
}

/// A sine into an empty Filter slot into the output: the slot is a thru
/// (ADR-0043).
const SINE_EMPTY: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Sine empty"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1"))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "in")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)
"#;

/// The same sine with no slot at all.
const SINE_PLAIN: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Sine"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "in")),
    ],
)
"#;

/// Renders [`SINE_EMPTY`] at `block`, swapping its slot to a Multimode Filter at
/// `SWAP_AT`, and, when `remove_at` is given, removing the part again
/// there, after the first fade has finished.
fn render_thru(block: usize, remove_at: Option<usize>) -> Vec<f32> {
    let (mut parts, hierarchy) = load(SINE_EMPTY);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let finish = |parts: &mut EngineParts, hierarchy: &mut Hierarchy| {
        let fading = hierarchy.fading_slots();
        let done = !fading.is_empty()
            && fading
                .iter()
                .all(|(_, fades)| fades.iter().all(|f| parts.controller.display(*f, 0) == Some(1.0)));
        if done {
            hierarchy.finish_all_fades(&mut parts.controller);
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        }
    };
    render_edit_at(
        &mut parts,
        FRAMES,
        block,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &filter::SVF.kind())
                .expect("the Multimode Filter fills Filter");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |position, parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            finish(parts, &mut hierarchy);
            if Some(position) == remove_at {
                let emptied = hierarchy
                    .swap_to_empty(&mut parts.controller, &layout, ModuleId(9))
                    .expect("Remove part");
                assert!(emptied.gone.is_empty(), "a thru slot fades the part out");
                hierarchy.sync(&mut parts.controller).expect("syncs");
                parts.controller.commit().expect("commits");
            }
        },
    )
}

/// An empty Filter or Shaper slot passes the sine through, bit for bit
/// (ADR-0043, #767).
#[test]
fn an_empty_filter_or_shaper_slot_passes_its_input_through() {
    let (mut plain, _) = load(SINE_PLAIN);
    let b = render_edit_at(&mut plain, FRAMES, 512, SWAP_AT, |_| {}, |_, _| {});
    for role in ["core.role.filter@1", "core.role.shaper@1"] {
        let (mut thru, _) = load(&SINE_EMPTY.replace("core.role.filter@1", role));
        let a = render_edit_at(&mut thru, FRAMES, 512, SWAP_AT, |_| {}, |_, _| {});
        assert!(a.iter().any(|v| v.abs() > 0.5), "{role}: the sine plays");
        assert_eq!(a, b, "{role}");
    }
}

/// A swap into an empty Filter slot fades the Multimode Filter in from the thru signal,
/// and Remove part fades it back out: neither steps more than the sine
/// itself does, by a margin a hard switch from a reset filter would break.
/// The swap-in renders the same at block sizes 1, 77, and 512; the removal
/// runs at block size 1, so it lands on the frame asked for (sub-patches.md,
/// Empty slots).
#[test]
fn swaps_into_and_out_of_an_empty_thru_slot_fade() {
    let swapped: Vec<Vec<f32>> = [1, 77, 512].iter().map(|&b| render_thru(b, None)).collect();
    assert_eq!(swapped[0], swapped[1]);
    assert_eq!(swapped[0], swapped[2]);
    let steady = largest_step(&swapped[0][SWAP_AT - 600..SWAP_AT]);
    let into = largest_step(&swapped[0][SWAP_AT - 1..SWAP_AT + FADE + 10]);
    assert!(into <= steady * 1.5, "into: {into} against {steady}");
    let remove = SWAP_AT + 2 * FADE + 300;
    let left = &render_thru(1, Some(remove));
    let out = largest_step(&left[remove - 1..remove + FADE + 10]);
    assert!(out <= steady * 1.5, "out: {out} against {steady}");
    // After the fade out, the thru plays the sine alone again.
    let (mut plain, _) = load(SINE_PLAIN);
    let sine = render_edit_at(&mut plain, FRAMES, 512, SWAP_AT, |_| {}, |_, _| {});
    let tail = remove + FADE + 10..FRAMES;
    assert_eq!(left[tail.clone()], sine[tail], "the thru is back, bit for bit");
}

/// A sine into a stack of four copies of a Voice whose Filter slot holds an
/// Multimode Filter, with a spread on the slot's cutoff.
const STACKED_SLOT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Stacked slot"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            mode: Stack,
            copies: 4,
            spread: {"cutoff": 0.2},
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
                PatchModule(id: 3, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 2000.0}),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
                PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(3)))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (9, "in")),
                PatchCable(from: (9, "out"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "cutoff", module: 9, param: "cutoff")],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1"),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
"#;

/// Renders [`STACKED_SLOT`] at `block`, swapping the slot (copy 0's, which
/// the editor shows) to a Ladder at `SWAP_AT`, and finishing the fade when
/// copy 0's fade is done.
fn render_stacked_swap(block: usize) -> Vec<f32> {
    let (mut parts, hierarchy) = load(STACKED_SLOT);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let slot = hierarchy
        .borrow()
        .id_at(&kudelma_patch::ModulePath::top(2), 9)
        .expect("the slot");
    render_edit_at(
        &mut parts,
        FRAMES,
        block,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(&mut parts.controller, &layout, slot, &filter::LADDER.kind())
                .expect("the ladder fills Filter");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |_, parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            let fading = hierarchy.fading_slots();
            let done = !fading.is_empty()
                && fading
                    .iter()
                    .all(|(_, fades)| fades.iter().all(|f| parts.controller.display(*f, 0) == Some(1.0)));
            if done {
                hierarchy.finish_all_fades(&mut parts.controller);
                hierarchy.sync(&mut parts.controller).expect("syncs");
                parts.controller.commit().expect("commits");
            }
        },
    )
}

/// A swap inside a stack of four fades in every copy: the sum steps no more
/// than the sine itself does, where copies that switched at once (a Ladder
/// starting from reset) would step by most of the signal. The same at
/// block sizes 1, 77, and 512 (ADR-0044).
#[test]
fn a_swap_inside_a_stack_has_no_step_in_any_copy() {
    let renders: Vec<Vec<f32>> = [1, 77, 512].iter().map(|&b| render_stacked_swap(b)).collect();
    assert_eq!(renders[0], renders[1]);
    assert_eq!(renders[0], renders[2]);
    let left = &renders[0];
    assert!(left.iter().all(|v| v.is_finite()));
    assert!(
        left[SWAP_AT + 2 * FADE..].iter().any(|v| v.abs() > 0.05),
        "the ladders play"
    );
    let steady = largest_step(&left[SWAP_AT - 600..SWAP_AT]);
    let across = largest_step(&left[SWAP_AT - 1..SWAP_AT + FADE + 10]);
    assert!(across <= steady * 1.5, "across: {across} against {steady}");
}

/// [`STACKED_SLOT`] with the cutoff at 300 Hz, so the filtered copies
/// sound clearly unlike the dry sine, and the sine at 0.3 through an
/// Amplifier, so the four dry copies stay below the engine's final clip at
/// ±1, where the reference blend would no longer hold. With `empty`, the
/// slot holds no part from the start.
fn quiet_stacked_slot(empty: bool) -> String {
    let text = STACKED_SLOT
        .replace("\"cutoff\": 2000.0", "\"cutoff\": 300.0")
        .replace(
            "PatchModule(id: 4, kind: \"core.clock.transport@1\"),",
            "PatchModule(id: 4, kind: \"core.clock.transport@1\"),\n        PatchModule(id: 5, kind: \"core.level.amplifier@1\", params: {\"gain\": 0.3}),",
        )
        .replace(
            "PatchCable(from: (1, \"out\"), to: (2, \"in\")),",
            "PatchCable(from: (1, \"out\"), to: (5, \"in\")),\n        PatchCable(from: (5, \"out\"), to: (2, \"in\")),",
        );
    if empty {
        text.replace(
            "                PatchModule(id: 3, kind: \"core.filter.multimode@2\", params: {\"cutoff\": 300.0}),\n",
            "",
        )
        .replace(", part: Some(3)", "")
    } else {
        text
    }
}

/// An edit on the slot of a stacked patch, made on copy 0's slot, which
/// the editor shows.
type SlotEdit = fn(&mut Hierarchy, &mut kudelma_core::Controller, ModuleId);

/// Renders `text` at `block`, making `edit` on the stack's slot at
/// `SWAP_AT` and finishing the fade when copy 0's fade is done, as the app
/// does. Both commits must report no cable fade: every rewire of an
/// empty-slot swap is exact, so rule 9 adds no ramp on top (ADR-0046). No
/// fade module and no leaving part is left after the finish.
fn render_stacked_edit(text: &str, block: usize, edit: SlotEdit) -> Vec<f32> {
    let (mut parts, hierarchy) = load(text);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let slot = hierarchy
        .borrow()
        .id_at(&kudelma_patch::ModulePath::top(2), 9)
        .expect("the slot");
    let mut finished = false;
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        block,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            edit(&mut hierarchy, &mut parts.controller, slot);
            let fading = hierarchy.slot(slot).and_then(|s| s.fading.clone()).expect("a fade");
            assert_eq!(fading.copies.len(), 3, "a fade in every other copy");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            let report = parts.controller.commit().expect("commits");
            assert_eq!(report.cable_fades, 0, "no ramp on top of the swap fade");
        },
        |_, parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            let fading = hierarchy.fading_slots();
            let done = !fading.is_empty()
                && fading
                    .iter()
                    .all(|(_, fades)| fades.iter().all(|f| parts.controller.display(*f, 0) == Some(1.0)));
            if done {
                hierarchy.finish_all_fades(&mut parts.controller);
                hierarchy.sync(&mut parts.controller).expect("syncs");
                let report = parts.controller.commit().expect("commits");
                assert_eq!(report.cable_fades, 0, "no ramp when the fades go");
                finished = true;
            }
        },
    );
    assert!(finished, "the fade finished");
    let kinds: Vec<&str> = parts.controller.graph().nodes().map(|(_, n)| n.descriptor.id).collect();
    assert!(!kinds.contains(&structure::FADE.id), "no fade is left: {kinds:?}");
    left
}

/// Remove part inside a stack of four crossfades every copy from its Multimode Filter
/// to its own thru signal over 10 ms, all on the same frame (ADR-0046).
/// Over the fade the output is the exact blend `A·(1 − n/N) + B·n/N` of a
/// render with no edit (`A`) and one with the slot empty from the start
/// (`B`), within 1e-6; the copies filter differently (the cutoff is
/// spread), so a copy whose fade fed another copy's input would not
/// match. After the fade the thru plays alone. The same at block sizes 1,
/// 77, and 512, and no Multimode Filter is left (sub-patches.md, Empty-slot swaps
/// inside a stack).
#[test]
fn remove_part_inside_a_stack_crossfades_every_copy() {
    let full = quiet_stacked_slot(false);
    let empty = quiet_stacked_slot(true);
    let (mut a_parts, _) = load(&full);
    let a = render_edit_at(&mut a_parts, FRAMES, 512, SWAP_AT, |_| {}, |_, _| {});
    let (mut b_parts, _) = load(&empty);
    let b = render_edit_at(&mut b_parts, FRAMES, 512, SWAP_AT, |_| {}, |_, _| {});
    let peak = |w: &[f32]| w.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak(&b) < 1.0, "the dry copies stay below the final clip: {}", peak(&b));
    assert!(
        peak(&b[SWAP_AT..]) > 2.0 * peak(&a[SWAP_AT..]),
        "the dry sine is louder than the filtered one"
    );
    let remove: SlotEdit = |hierarchy, controller, slot| {
        let layout = |_: u32| Layout::default();
        let emptied = hierarchy.swap_to_empty(controller, &layout, slot).expect("Remove part");
        assert!(emptied.gone.is_empty(), "every copy fades its part out");
    };
    let renders: Vec<Vec<f32>> = [1, 77, 512]
        .iter()
        .map(|&block| render_stacked_edit(&full, block, remove))
        .collect();
    assert_eq!(renders[0], renders[1]);
    assert_eq!(renders[0], renders[2]);
    let left = &renders[0];
    assert_eq!(left[..SWAP_AT], a[..SWAP_AT], "nothing changes before the edit");
    for n in 0..FADE {
        let p = n as f32 / FADE as f32;
        let i = SWAP_AT + n;
        let want = a[i] * (1.0 - p) + b[i] * p;
        assert!(
            (left[i] - want).abs() < 1e-6,
            "frame {n} of the fade: {} against {want}",
            left[i]
        );
    }
    let tail = SWAP_AT + FADE + 10..FRAMES;
    for i in tail {
        assert!((left[i] - b[i]).abs() < 1e-6, "frame {i}: the thru plays alone");
    }
}

/// A swap into an empty Filter slot inside a stack of four crossfades every
/// copy from its own thru signal to its new Multimode Filter over 10 ms, with no cable
/// fade on top. The new parts start from reset, so there is no plain
/// render to compare with: the step across the swap is bounded by the
/// signal's own and the Linear fade's change per frame, where a switch to
/// a reset filter would drop by most of the signal. The same at block
/// sizes 1, 77, and 512 (ADR-0046).
#[test]
fn a_swap_into_an_empty_slot_inside_a_stack_crossfades_every_copy() {
    let empty = quiet_stacked_slot(true);
    let swap_in: SlotEdit = |hierarchy, controller, slot| {
        let layout = |_: u32| Layout::default();
        hierarchy
            .swap_to_module(controller, &layout, slot, &filter::SVF.kind())
            .expect("the Multimode Filter fills Filter");
    };
    let renders: Vec<Vec<f32>> = [1, 77, 512]
        .iter()
        .map(|&block| render_stacked_edit(&empty, block, swap_in))
        .collect();
    assert_eq!(renders[0], renders[1]);
    assert_eq!(renders[0], renders[2]);
    let left = &renders[0];
    let before = &left[SWAP_AT - 600..SWAP_AT];
    let after = &left[SWAP_AT + FADE + 100..SWAP_AT + FADE + 700];
    let peak = after.iter().chain(before).fold(0.0f32, |m, v| m.max(v.abs()));
    let limit = largest_step(before).max(largest_step(after)) + 2.0 * peak / FADE as f32 + 1e-6;
    let across = largest_step(&left[SWAP_AT - 1..SWAP_AT + FADE + 10]);
    assert!(across <= limit, "across: {across} against {limit}");
}

/// A sine through an Amplifier whose `level` an empty Envelope slot feeds:
/// the slot is a pulled cable, so the Amplifier plays at its normal, open.
const ENVELOPE_INTO_LEVEL: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Envelope into level"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1"),
        PatchModule(id: 2, kind: "core.level.amplifier@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.envelope@1"))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (9, "out"), to: (2, "level")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
"#;

/// An empty Envelope slot into an Amplifier's `level` plays the tone at the
/// Amplifier's normal, fully open (ADR-0043). Swapping an Envelope in is a
/// cable change on a pulled cable, so live-patching rule 9 ramps it: the
/// level falls from 1 to the envelope's 0 over 5 ms, with no step larger
/// than the tone's own plus the ramp's, and is closed after it.
#[test]
fn a_part_into_an_empty_pulled_cable_slot_ramps_over_5_ms() {
    let (mut thru, _) = load(SINE_PLAIN);
    let sine = render_edit_at(&mut thru, FRAMES, 1, SWAP_AT, |_| {}, |_, _| {});
    let (mut parts, hierarchy) = load(ENVELOPE_INTO_LEVEL);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        1,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &env::ENVELOPE.kind())
                .expect("the envelope fills Envelope");
            assert_eq!(hierarchy.fading_slots(), [], "a pulled-cable slot does not fade");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |_, _| {},
    );
    assert_eq!(
        left[..SWAP_AT],
        sine[..SWAP_AT],
        "open before the swap: the tone at full level"
    );
    let ramp = (SAMPLE_RATE * kudelma_core::cable_fade::CABLE_FADE_SECONDS).round() as usize;
    assert!(
        left[SWAP_AT + ramp + 2..].iter().all(|v| *v == 0.0),
        "the envelope, with no gate, closes it after the ramp"
    );
    assert!(
        left[SWAP_AT..SWAP_AT + ramp / 2].iter().any(|v| v.abs() > 0.05),
        "the tone fades, not steps"
    );
    let peak = sine.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let limit = largest_step(&sine) + peak / ramp as f32 + 1e-6;
    let across = largest_step(&left[SWAP_AT - 1..SWAP_AT + ramp + 4]);
    assert!(across <= limit, "across: {across} against {limit}");
}

/// An empty Sound source slot into the output is silent: nothing stands
/// behind its output (ADR-0043).
#[test]
fn an_empty_sound_source_slot_is_silent() {
    let (mut parts, _) = load(
        r#"Patch(
    version: 1,
    metadata: Metadata(name: "Empty source"),
    modules: [
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.source@1"))),
    ],
    cables: [PatchCable(from: (9, "out"), to: (3, "in"))],
)
"#,
    );
    let left = render_edit_at(&mut parts, FRAMES, 512, SWAP_AT, |_| {}, |_, _| {});
    assert!(left.iter().all(|v| *v == 0.0));
}

/// A sine through a Filter slot holding a Multimode Filter into a Voice stacked four
/// times, which plays its input at a quarter gain. The cutoff is far below
/// the sine, so the filtered and the dry signal differ, and a copy that
/// switched between them at once would step.
const THRU_INTO_STACK: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Thru into a stack"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            mode: Stack,
            copies: 4,
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
                PatchModule(id: 2, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "in")),
                PatchCable(from: (2, "out"), to: (4, "in")),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1"),
        PatchModule(id: 3, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 20.0}),
        PatchModule(id: 5, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
        PatchModule(id: 7, kind: "core.clock.transport@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(3)))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "in")),
        PatchCable(from: (9, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
"#;

/// Remove part on a thru slot that feeds a stack fades every copy of the
/// stack to the thru signal, not only copy 0: each copy's input is fed by
/// the fade, so the sum does not step.
#[test]
fn remove_part_before_a_stack_fades_every_copy() {
    let (mut parts, hierarchy) = load(THRU_INTO_STACK);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        1,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_empty(&mut parts.controller, &layout, ModuleId(9))
                .expect("Remove part");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
            // Every copy's Amp reads the one fade's output.
            let graph = parts.controller.graph();
            let of_kind = |kind: &str| -> Vec<ModuleId> {
                graph
                    .nodes()
                    .filter(|(_, n)| n.descriptor.id == kind)
                    .map(|(id, _)| id)
                    .collect()
            };
            let fades = of_kind(structure::FADE.id);
            assert_eq!(fades.len(), 1, "one fade for the slot's out");
            let amps = of_kind(level::AMP.id);
            assert_eq!(amps.len(), 4, "one Amp per copy");
            for amp in amps {
                let input = graph
                    .node(amp)
                    .map(|_| input!(level::AMP, "in").index())
                    .expect("an in");
                let from = graph
                    .cables()
                    .find(|(_, to)| to.module == amp && to.port == input)
                    .map(|(from, _)| from.module);
                assert_eq!(from, Some(fades[0]), "copy Amp {amp:?} reads the fade");
            }
        },
        |_, _| {},
    );
    // The quiet filtered signal before, the dry sine after: either side's
    // own step, plus the fade's gain change per frame times the peak.
    let before = &left[SWAP_AT - 600..SWAP_AT];
    let after = &left[SWAP_AT + FADE + 100..SWAP_AT + FADE + 700];
    let peak = after.iter().chain(before).fold(0.0f32, |m, v| m.max(v.abs()));
    let limit = largest_step(before).max(largest_step(after)) + peak / FADE as f32 + 1e-6;
    let across = largest_step(&left[SWAP_AT - 1..SWAP_AT + FADE + 10]);
    assert!(across <= limit, "across: {across} against {limit}");
}

/// The example Effect chain with its saw playing middle C and held open
/// (nothing on its pitch or on the Amplifier's level), Effect 1 fully
/// wet, Effect 2 at `effect_2_mix`, and Effect 3 dry: its 0.3 s delay
/// would leave the short render silent.
fn open_chain(effect_2_mix: f32) -> String {
    let mut patch = common::load_patch(&common::patch_path("effect-chain.ron"));
    patch
        .cables
        .retain(|c| c.from.0 != 1 && c.to != (4, "level".to_string()));
    let instance = patch.modules.iter_mut().find(|m| m.id == 5).expect("the chain tile");
    for (name, mix) in [
        ("effect 1 mix", 1.0),
        ("effect 2 mix", effect_2_mix),
        ("effect 3 mix", 0.0),
    ] {
        instance.params.insert(name.to_string(), mix.into());
    }
    patch.to_ron().expect("writes")
}

/// The chain of [`open_chain`] at `effect_2_mix`, rendered as it is and
/// with Remove part on Effect 2 at `SWAP_AT`, the fade finished when it
/// reports done. Returns both renders.
fn remove_effect_2(effect_2_mix: f32) -> (Vec<f32>, Vec<f32>) {
    let text = open_chain(effect_2_mix);
    let (mut plain_parts, _) = load(&text);
    let plain = render_edit_at(&mut plain_parts, FRAMES, 64, SWAP_AT, |_| {}, |_, _| {});
    assert!(plain.iter().any(|v| v.abs() > 0.1), "the saw plays");

    let (mut parts, hierarchy) = load(&text);
    let hierarchy = std::cell::RefCell::new(hierarchy);
    let layout = |_: u32| Layout::default();
    let slot = hierarchy
        .borrow()
        .id_at(&kudelma_patch::ModulePath::top(5), 11)
        .expect("Effect 2");
    let mut finished = false;
    let left = render_edit_at(
        &mut parts,
        FRAMES,
        64,
        SWAP_AT,
        |parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            hierarchy
                .swap_to_empty(&mut parts.controller, &layout, slot)
                .expect("Remove part");
            assert_eq!(hierarchy.fading_slots().len(), 1, "a thru slot fades");
            hierarchy.sync(&mut parts.controller).expect("syncs");
            parts.controller.commit().expect("commits");
        },
        |_, parts| {
            let mut hierarchy = hierarchy.borrow_mut();
            let fading = hierarchy.fading_slots();
            let done = !fading.is_empty()
                && fading
                    .iter()
                    .all(|(_, fades)| fades.iter().all(|f| parts.controller.display(*f, 0) == Some(1.0)));
            if done {
                hierarchy.finish_all_fades(&mut parts.controller);
                hierarchy.sync(&mut parts.controller).expect("syncs");
                parts.controller.commit().expect("commits");
                finished = true;
            }
        },
    );
    assert!(finished, "the fade finished");
    (plain, left)
}

/// Remove part on Effect 2 of the Effect chain, with that slot's mix at 0,
/// changes no sample, through the fade and after it: the mix plays only
/// the signal before the slot, so what the fade blends in is never heard
/// (sub-patches.md, The Effect chain and Empty slots). Fully wet, the same
/// edit is heard, so the render does follow it.
#[test]
fn remove_part_from_a_chain_slot_at_mix_0_changes_no_sample() {
    let (plain, removed) = remove_effect_2(0.0);
    assert_eq!(removed, plain);
    let (plain, removed) = remove_effect_2(1.0);
    assert_ne!(removed, plain, "fully wet, the dynamics leave");
}

/// An Additive in a Sound source slot, with a Constant of 0.25 into the slot's
/// `phase_mod`, at the top level.
const PM_SLOT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Phase mod slot"),
    modules: [
        PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": 0.25}),
        PatchModule(id: 2, kind: "core.osc.additive@2"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.source@1", part: Some(2)))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "phase_mod")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)
"#;

/// Swapping a Sound source slot from an Additive to an Oscillator keeps its `phase_mod` cable:
/// once the fade is done, the Constant feeds the Oscillator's `phase_mod`, because
/// `phase_mod` is part of the role (oscillators.md, Phase modulation).
#[test]
fn a_swap_from_additive_to_oscillator_keeps_the_pm_cable() {
    let (mut parts, mut hierarchy) = load(PM_SLOT);
    let layout = |_: u32| Layout::default();
    let constant = ModuleId(1);
    let feeds_pm = |parts: &EngineParts, kind: &str| {
        let graph = parts.controller.graph();
        graph.cables().any(|(from, to)| {
            from.module == constant
                && graph.node(to.module).is_some_and(|node| {
                    node.descriptor.id == kind && node.descriptor.inputs[to.port].name == "phase_mod"
                })
        })
    };
    assert!(
        feeds_pm(&parts, osc::ADDITIVE.id),
        "the Additive's phase_mod is fed before the swap"
    );
    hierarchy
        .swap_to_module(&mut parts.controller, &layout, ModuleId(9), &osc::OSCILLATOR.kind())
        .expect("the Oscillator fills Sound source");
    hierarchy.sync(&mut parts.controller).expect("syncs");
    parts.controller.commit().expect("commits");
    let mut left = vec![0.0; FRAMES];
    let mut right = vec![0.0; FRAMES];
    parts.engine.process(&mut left, &mut right);
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).expect("syncs");
    parts.controller.commit().expect("commits");
    assert!(
        feeds_pm(&parts, osc::OSCILLATOR.id),
        "the Oscillator's phase_mod is fed after the swap"
    );
    assert!(!feeds_pm(&parts, osc::ADDITIVE.id), "the Additive is gone");
}
