use super::*;
use kudelma_core::ModuleConfig;
use kudelma_core::testing::run;

/// A Macro at `value`, as the `Controller` starts one.
fn knob(value: f32) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = MACRO.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 512,
    });
    m.set_param(Macro::VALUE, value);
    m.reset();
    m
}

/// `frames` frames of `module`'s output.
fn render(module: &mut dyn Module, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames];
    run(module, 48_000.0, &[], &[], &mut [&mut out], &[]);
    out
}

/// The output equals the knob (spec, acceptance).
#[test]
fn the_output_equals_the_knob() {
    assert!(render(knob(0.6).as_mut(), 64).iter().all(|&value| value == 0.6));
}

/// A turn of the knob glides over about 5 ms, so it never steps, and arrives.
#[test]
fn a_turn_of_the_knob_is_smoothed() {
    let mut macro_knob = knob(0.0);
    macro_knob.set_param(Macro::VALUE, 1.0);
    let out = render(macro_knob.as_mut(), 4_800);
    assert!(out[0] < 0.1, "{}", out[0]);
    assert!(out.windows(2).all(|pair| pair[1] >= pair[0]), "it must only rise");
    assert!(out[4_799] > 0.999, "{}", out[4_799]);
}

/// On "0 to 1", the default, the output runs from 0 to 1, so it is unipolar. A
/// knob at 0 then leaves every parameter it is assigned to where it is,
/// whatever polarity the assignment takes from it.
#[test]
fn the_output_is_unipolar_by_default() {
    assert_eq!(MACRO.outputs[0].polarity(), kudelma_core::Polarity::Unipolar);
    assert_eq!(MACRO.outputs[0].range_at(&MACRO, &[]), (0.0, 1.0));
    assert_eq!(
        MACRO.spec_at(Macro::VALUE, &[]).map(|s| (s.min, s.max)),
        Some((0.0, 1.0))
    );
}

/// On "-1 to 1", the output declares -1 to 1 and is bipolar, and the knob
/// spans -1 to 1, so its arc starts from 0 (ADR-0095).
#[test]
fn the_output_follows_the_range() {
    let held = [0.0, 1.0];
    assert_eq!(MACRO.outputs[0].range_at(&MACRO, &held), (-1.0, 1.0));
    assert_eq!(
        MACRO.outputs[0].polarity_at(&MACRO, &held),
        kudelma_core::Polarity::Bipolar
    );
    let spec = MACRO
        .spec_at(Macro::VALUE, &held)
        .expect("BUG: MACRO declares Value at Macro::VALUE");
    assert_eq!((spec.min, spec.max), (-1.0, 1.0));
}

/// The output equals a negative knob on "-1 to 1".
#[test]
fn the_output_equals_a_negative_knob() {
    assert!(render(knob(-0.4).as_mut(), 64).iter().all(|&value| value == -0.4));
}

/// The help page names both spans and both polarities.
#[test]
fn the_help_page_names_both_ranges() {
    assert_eq!(
        MACRO.range_text_at_defaults(Macro::VALUE).as_deref(),
        Some("0 to 1, or -1 to 1 on \"-1 to 1\"")
    );
    let reference = MACRO.reference();
    assert_eq!(
        reference.outputs[0].polarity_text(),
        "by Range: unipolar on \"0 to 1\", bipolar on \"-1 to 1\""
    );
}
