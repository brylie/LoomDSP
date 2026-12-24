//! Reference renders of the display set's modules.

use super::*;
use kudelma_core::{input, output, param};

#[test]
fn meter() {
    // A pass-through: the reference is its input, a 220 Hz sine at half level.
    let render = Harness::new(&display::METER)
        .seconds(0.02)
        .input(
            input!(display::METER, "in"),
            Signal::from_fn(|frame| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .check(reference!("meter"));
    let expected: Vec<f32> = (0..render.frames())
        .map(|frame| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin())
        .collect();
    assert_eq!(render.output(output!(display::METER, "out")), expected.as_slice());
}

/// The Number passes its input through, whatever Show as says: the choice
/// only changes the text on its panel. The reference is its input, a 220 Hz
/// sine at half level, shown in dB.
#[test]
fn number() {
    let sine = |frame: usize| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin();
    let render = Harness::new(&display::NUMBER)
        .seconds(0.02)
        .input(input!(display::NUMBER, "in"), Signal::from_fn(sine))
        .param(param!(display::NUMBER, "show"), 3.0)
        .check(reference!("number"));
    let expected: Vec<f32> = (0..render.frames()).map(sine).collect();
    assert_eq!(render.output(output!(display::NUMBER, "out")), expected.as_slice());
}

#[test]
fn xy() {
    // Two pass-throughs, whatever the parameters: they only tell the app how
    // to draw. The references are its inputs.
    let x = |frame: usize| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin();
    let y = |frame: usize| 0.25 * (frame as f32 * 330.0 / 48_000.0 * std::f32::consts::TAU).cos();
    let render = Harness::new(&display::XY)
        .seconds(0.02)
        .param(param!(display::XY, "range"), 2.0)
        .param(param!(display::XY, "rotate"), 1.0)
        .input(input!(display::XY, "x"), Signal::from_fn(x))
        .input(input!(display::XY, "y"), Signal::from_fn(y))
        .check(reference!("xy"));
    let expected: Vec<f32> = (0..render.frames()).map(x).collect();
    assert_eq!(render.output(output!(display::XY, "x")), expected.as_slice());
    let expected: Vec<f32> = (0..render.frames()).map(y).collect();
    assert_eq!(render.output(output!(display::XY, "y")), expected.as_slice());
}

#[test]
fn spectrum() {
    // A pass-through, whatever its parameters: they only change the drawing,
    // and the FFT runs in the app. The reference is its input.
    let sine = |frame: usize| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin();
    let render = Harness::new(&display::SPECTRUM)
        .seconds(0.02)
        .param(param!(display::SPECTRUM, "tilt"), 1.0)
        .param(param!(display::SPECTRUM, "peak_hold"), 1.0)
        .input(input!(display::SPECTRUM, "in"), Signal::from_fn(sine))
        .check(reference!("spectrum"));
    let expected: Vec<f32> = (0..render.frames()).map(sine).collect();
    assert_eq!(render.output(output!(display::SPECTRUM, "out")), expected.as_slice());
}

#[test]
fn scope() {
    // A pass-through, whatever its parameters: they only tell the app how to
    // draw. The reference is its input, a 220 Hz sine at half level.
    let sine = |frame: usize| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin();
    let render = Harness::new(&display::SCOPE)
        .seconds(0.02)
        .param(param!(display::SCOPE, "window"), 0.5)
        .param(param!(display::SCOPE, "auto"), 0.0)
        .param(param!(display::SCOPE, "threshold"), 0.3)
        .input(input!(display::SCOPE, "in"), Signal::from_fn(sine))
        .check(reference!("scope"));
    let expected: Vec<f32> = (0..render.frames()).map(sine).collect();
    assert_eq!(render.output(output!(display::SCOPE, "out")), expected.as_slice());
}
