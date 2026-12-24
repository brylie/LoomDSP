use super::*;
use crate::math;
use kudelma_core::testing::run;
use kudelma_core::{ModuleConfig, param_index};

const RATE: f32 = 48_000.0;

/// A swap fade at 48 kHz.
fn fade() -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = FADE.role else {
        unreachable!()
    };
    create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_800,
    })
}

/// The fade's kind is the one `kudelma-patch` adds during a swap.
#[test]
fn the_fade_kind_matches_the_patch_crate() {
    assert_eq!(FADE.kind(), kudelma_patch::slot::FADE_KIND);
    assert_eq!((SWAP_FADE_SECONDS * RATE).round() as usize, 480);
}

/// Over 10 ms the fade moves from A alone to B alone on a quarter circle,
/// so the squared gains sum to 1 at every frame, and then it outputs B
/// exactly and reports done (sub-patches.md, How a swap crossfades).
#[test]
fn the_fade_is_equal_power_and_ends_on_b_exactly() {
    let mut fade = fade();
    let frames = 600;
    let a = vec![1.0; frames];
    let b = vec![-0.5; frames];
    let mut out = vec![0.0; frames];
    let mut displays = [0.0];
    fade.displays(&mut displays);
    assert_eq!(displays[0], 0.0, "not done before the first frame");
    run(fade.as_mut(), RATE, &[&a, &b], &[true, true], &mut [&mut out], &[]);
    assert_eq!(out[0], 1.0, "the first frame is A alone");
    for (i, value) in out.iter().enumerate().take(480) {
        let theta = std::f32::consts::FRAC_PI_2 * i as f32 / 480.0;
        let expected = theta.cos() - 0.5 * theta.sin();
        assert!((value - expected).abs() < 1e-5, "frame {i}: {value} vs {expected}");
        let (gain_b, gain_a) = theta.sin_cos();
        assert!((gain_a * gain_a + gain_b * gain_b - 1.0).abs() < 1e-5);
    }
    assert!(out[480..].iter().all(|v| *v == -0.5), "B exactly once done");
    fade.displays(&mut displays);
    assert_eq!(displays[0], 1.0);
}

/// The fade counts per sample, so two short calls give the same output as
/// one long one (block-size invariance), and `reset` starts it again.
#[test]
fn the_fade_is_block_size_invariant() {
    let a = vec![0.8; 500];
    let b = vec![0.2; 500];
    let mut whole = vec![0.0; 500];
    let mut one = fade();
    run(one.as_mut(), RATE, &[&a, &b], &[true, true], &mut [&mut whole], &[]);
    let mut parts = vec![0.0; 500];
    let mut two = fade();
    let (first, second) = parts.split_at_mut(123);
    run(
        two.as_mut(),
        RATE,
        &[&a[..123], &b[..123]],
        &[true, true],
        &mut [first],
        &[],
    );
    run(
        two.as_mut(),
        RATE,
        &[&a[123..], &b[123..]],
        &[true, true],
        &mut [second],
        &[],
    );
    assert_eq!(whole, parts);
    two.reset();
    let mut again = vec![0.0; 1];
    run(
        two.as_mut(),
        RATE,
        &[&a[..1], &b[..1]],
        &[true, true],
        &mut [&mut again],
        &[],
    );
    assert_eq!(again[0], 0.8, "after reset the fade starts from A");
}

/// The swap fade's kind names the module ID that live patching rule 9
/// treats as a mixer, so a rename cannot leave the two apart.
#[test]
fn the_fade_kind_names_the_core_mixer_id() {
    assert_eq!(FADE_KIND, format!("{}@1", kudelma_core::cable_fade::SWAP_FADE_MODULE));
}

/// Every module rule 9 treats as a mixer is registered, so the core's list
/// cannot name a module that does not exist.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: checks the core's list of structure module IDs against the registry (ADR-0080)"
)]
fn every_mixer_is_registered() {
    let registry = crate::registry();
    for id in kudelma_core::cable_fade::MIXERS
        .iter()
        .chain([&kudelma_core::cable_fade::MEMBER_MODULE])
    {
        assert!(registry.get(id).is_some(), "{id}");
    }
}

/// Every structure port, parameter, and display name the core and the
/// flattener use names a real one on its module, so a rename here cannot
/// leave them apart (ADR-0080: these names are an edge).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: checks the core's and the flattener's structure names against the descriptors (ADR-0080)"
)]
fn every_structure_name_is_on_its_module() {
    use kudelma_core::cable_fade::{
        ADDED_OUT, MEMBER_PARAM, SELECT_FADE_PARAM, SELECT_MEMBER_INPUT, SELECT_MEMBERS_PARAM, SPREAD_SUM_COPIES_PARAM,
        SUM_FACTOR_PARAM, SWAP_FADE_DONE, SWAP_FADE_LAW_PARAM,
    };
    use kudelma_patch::modes::{SPREAD_SOURCE_KIND, SPREAD_SOURCE_OUT, SPREAD_SOURCE_VALUE_PARAM};
    let params = [
        (&modes::SUM, SUM_FACTOR_PARAM),
        (&modes::SELECT, SELECT_MEMBERS_PARAM),
        (&modes::SELECT, SELECT_FADE_PARAM),
        (&modes::SPREAD_SUM, SPREAD_SUM_COPIES_PARAM),
        (&modes::MEMBER, MEMBER_PARAM),
        (&math::CONSTANT, SPREAD_SOURCE_VALUE_PARAM),
        (&FADE, SWAP_FADE_LAW_PARAM),
    ];
    for (descriptor, name) in params {
        assert!(
            descriptor.param_index(name).is_some(),
            "{}: no parameter `{name}`",
            descriptor.id
        );
    }
    assert!(modes::SELECT.input_index(SELECT_MEMBER_INPUT).is_some());
    for descriptor in [&modes::SUM, &modes::SPREAD_SUM, &modes::SELECT, &modes::MEMBER] {
        assert!(
            descriptor.output_index(ADDED_OUT).is_some(),
            "{}: no output `{ADDED_OUT}`",
            descriptor.id
        );
    }
    assert!(math::CONSTANT.output_index(SPREAD_SOURCE_OUT).is_some());
    assert!(INPUT.output_index(kudelma_patch::subpatch::INPUT_OUT).is_some());
    assert!(OUTPUT.input_index(kudelma_patch::subpatch::OUTPUT_IN).is_some());
    assert!(FADE.display_index(SWAP_FADE_DONE).is_some());
    assert_eq!(math::CONSTANT.kind(), SPREAD_SOURCE_KIND);
}

/// Under the Linear law the gains sum to 1, so A and B that both hold 0.5
/// give 0.5 at every frame, and the fade still ends on B exactly
/// (sub-patches.md, How a swap crossfades, point 6; #698).
#[test]
fn the_linear_fade_keeps_a_shared_value_and_ends_on_b_exactly() {
    let mut fade = fade();
    fade.set_param(param_index!(FADE, "law"), 1.0);
    let frames = 600;
    let shared = vec![0.5; frames];
    let mut out = vec![0.0; frames];
    run(
        fade.as_mut(),
        RATE,
        &[&shared, &shared],
        &[true, true],
        &mut [&mut out],
        &[],
    );
    for (i, value) in out.iter().enumerate() {
        assert!((value - 0.5).abs() < 1e-6, "frame {i}: {value}");
    }
    let a = vec![1.0; frames];
    let b = vec![-0.5; frames];
    let mut fade = self::fade();
    fade.set_param(param_index!(FADE, "law"), 1.0);
    run(fade.as_mut(), RATE, &[&a, &b], &[true, true], &mut [&mut out], &[]);
    assert_eq!(out[0], 1.0, "the first frame is A alone");
    // a·(1 − p) + b·p at the middle, p = 0.5.
    assert!((out[240] - 0.25).abs() < 1e-6, "{}", out[240]);
    assert!(out[480..].iter().all(|&v| v == -0.5), "B alone after the fade");
}

/// A law value from a hand-edited file always picks one of the two laws:
/// 1 is Linear, and anything else, NaN included, Equal power.
#[test]
fn any_law_value_plays_a_valid_law() {
    let law = param_index!(FADE, "law");
    let frames = 600;
    let a = vec![1.0; frames];
    let b = vec![-0.5; frames];
    let mut equal_power = vec![0.0; frames];
    run(
        fade().as_mut(),
        RATE,
        &[&a, &b],
        &[true, true],
        &mut [&mut equal_power],
        &[],
    );
    for value in [f32::NAN, -3.0, 0.0, 2.0, 7.5] {
        let mut module = fade();
        module.set_param(law, value);
        let mut out = vec![0.0; frames];
        run(module.as_mut(), RATE, &[&a, &b], &[true, true], &mut [&mut out], &[]);
        assert_eq!(out, equal_power, "law {value} plays Equal power");
    }
}
