use super::*;

/// The value of `choice` at A and B.
fn f(choice: Choice, a: f32, b: f32) -> f32 {
    choice.apply(a, b)
}

/// Asserts `got` is within 1e-6 of `want`, naming the case.
fn near(got: f32, want: f32, case: &str) {
    assert!((got - want).abs() <= 1e-6, "{case}: got {got}, want {want}");
}

/// The choice list and the enum agree, so a saved value means one function.
#[test]
fn every_name_has_its_function() {
    assert_eq!(NAMES.len(), Choice::ALL.len());
    for (index, choice) in Choice::ALL.into_iter().enumerate() {
        assert_eq!(Choice::from_value(index as f32), choice);
    }
    assert_eq!(Choice::from_value(f32::NAN), Choice::Power);
    assert_eq!(Choice::from_value(99.0), Choice::Cosine);
}

/// Power and Root keep A's sign, so a bipolar signal stays bipolar and a
/// negative A never gives NaN.
#[test]
fn power_and_root_keep_the_sign() {
    near(f(Choice::Power, 0.5, 2.0), 0.25, "0.5^2");
    near(f(Choice::Power, -0.5, 2.0), -0.25, "-0.5^2");
    near(f(Choice::Power, 0.7, 1.0), 0.7, "B 1 passes A");
    near(f(Choice::Root, 0.25, 2.0), 0.5, "square root");
    near(f(Choice::Root, -0.25, 2.0), -0.5, "negative square root");
    near(f(Choice::Root, -8.0, 3.0), -2.0, "cube root");
    near(f(Choice::Root, 0.6, 1e-10), 0.0, "B near 0");
}

/// Power and Root at A = ±0 give 0, as sign(0) is 0. With a negative B, an
/// A within 1e-9 of 0 gives 0, the same guard as Divide, so a signal
/// crossing 0 never jumps to the largest number.
#[test]
fn power_and_root_at_zero_give_zero() {
    for choice in [Choice::Power, Choice::Root] {
        for a in [0.0, -0.0] {
            for b in [0.0, 2.0, -1.0] {
                assert_eq!(f(choice, a, b), 0.0, "{choice:?} at A {a}, B {b}");
            }
        }
        for a in [1e-10, -1e-10] {
            for b in [-1.0, -0.5] {
                assert_eq!(f(choice, a, b), 0.0, "{choice:?} at A {a}, B {b}");
            }
        }
    }
    near(f(Choice::Power, 1e-10, 0.0), 1.0, "a tiny positive A to the power 0");
    near(f(Choice::Power, 0.5, -1.0), 2.0, "0.5^-1 away from 0");
    near(f(Choice::Power, -0.5, -1.0), -2.0, "-0.5^-1 keeps the sign");
    near(f(Choice::Root, 0.25, -2.0), 2.0, "0.25^(1/-2)");
}

/// Exponential and Logarithm use base e, and Logarithm reads A below 1e-9
/// as 1e-9.
#[test]
fn exponential_and_logarithm_use_base_e() {
    near(f(Choice::Exponential, 1.0, 5.0), std::f32::consts::E, "e^1");
    near(f(Choice::Exponential, 0.0, 5.0), 1.0, "e^0");
    near(f(Choice::Logarithm, std::f32::consts::E, 5.0), 1.0, "ln e");
    let floor = (1e-9_f64).ln() as f32;
    near(f(Choice::Logarithm, 0.0, 5.0), floor, "ln 0");
    near(f(Choice::Logarithm, -3.0, 5.0), floor, "ln of a negative");
    assert!(floor > -20.73);
}

/// The roundings step by B's size, halves away from 0, and pass A when B
/// is near 0.
#[test]
fn roundings_step_by_b() {
    near(f(Choice::Round, 0.3, 0.25), 0.25, "round");
    near(f(Choice::Round, 0.375, 0.25), 0.5, "half up");
    near(f(Choice::Round, -0.375, 0.25), -0.5, "half away from 0");
    near(f(Choice::Round, 2.5, 1.0), 3.0, "whole numbers by default");
    near(f(Choice::RoundDown, 0.49, 0.25), 0.25, "round down");
    near(f(Choice::RoundDown, -0.1, 0.25), -0.25, "round down a negative");
    near(f(Choice::RoundUp, 0.26, 0.25), 0.5, "round up");
    near(
        f(Choice::RoundUp, 0.3, -0.25),
        0.5,
        "a negative step rounds by its size",
    );
    near(f(Choice::Round, 0.123, 0.0), 0.123, "B 0 passes A");
}

/// The functions of one value, and the two-value ones.
#[test]
fn the_other_functions() {
    near(f(Choice::Absolute, -0.4, 9.0), 0.4, "absolute");
    near(f(Choice::Sign, -0.4, 9.0), -1.0, "sign of a negative");
    near(f(Choice::Sign, 0.0, 9.0), 0.0, "sign of 0");
    near(f(Choice::Sign, -0.0, 9.0), 0.0, "sign of -0");
    near(f(Choice::Sign, 3.0, 9.0), 1.0, "sign of a positive");
    near(f(Choice::Minimum, 0.2, -0.3), -0.3, "minimum");
    near(f(Choice::Maximum, 0.2, -0.3), 0.2, "maximum");
    near(f(Choice::Mean, 0.2, -0.4), -0.1, "mean");
    near(f(Choice::Sine, 0.25, 9.0), 1.0, "sine of a quarter cycle");
    near(f(Choice::Cosine, 0.5, 9.0), -1.0, "cosine of half a cycle");
}

/// The functions that do not use B give the same value for any B.
#[test]
fn b_is_ignored_where_unused() {
    for choice in Choice::ALL.into_iter().filter(|c| !c.uses_b()) {
        for a in [-2.0, -0.3, 0.0, 0.7, 5.0] {
            assert_eq!(
                f(choice, a, 1.0).to_bits(),
                f(choice, a, -37.0).to_bits(),
                "{choice:?} at {a}"
            );
        }
    }
}

/// No finite input makes infinity, in any function.
#[test]
fn finite_inputs_never_give_infinity() {
    let values = [
        0.0,
        -0.0,
        1e-9,
        -1e-9,
        1e-30,
        1.0,
        -1.0,
        1e30,
        -1e30,
        f32::MAX,
        -f32::MAX,
    ];
    for choice in Choice::ALL {
        for a in values {
            for b in values {
                let out = f(choice, a, b);
                assert!(!out.is_infinite(), "{choice:?} at {a}, {b} gave {out}");
            }
        }
    }
}

/// A NaN on A gives NaN, as IEEE does, in the functions that use A alone.
#[test]
fn nan_gives_nan() {
    for choice in Choice::ALL.into_iter().filter(|c| !c.uses_b()) {
        assert!(f(choice, f32::NAN, 1.0).is_nan(), "{choice:?}");
    }
}

/// A parameter index other than `function` changes nothing.
#[test]
fn an_unknown_parameter_changes_nothing() {
    let mut module = Function { choice: Choice::Root };
    module.set_param(FUNCTION.params.len(), 0.0);
    assert_eq!(module.choice, Choice::Root);
}

/// An assignment on `function` picks the function on each frame: Power on
/// the first two frames, then Cosine, which gives 1 at A = 0.
#[test]
fn a_modulated_function_applies_on_its_frame() {
    let mut module = Function { choice: Choice::Power };
    let a = [0.0; 4];
    let b = [1.0; 4];
    let function = [0.0, 0.0, 13.0, 13.0];
    let mut out = vec![0.0; 4];
    kudelma_core::testing::run_assigned(
        &mut module,
        48_000.0,
        &[&a, &b],
        &[true, true],
        &mut [out.as_mut_slice()],
        &[(Function::FUNCTION, &function)],
    );
    assert_eq!(Choice::from_value(13.0), Choice::Cosine);
    assert_eq!(out, [0.0, 0.0, 1.0, 1.0]);
}
