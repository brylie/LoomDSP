use super::*;
use kudelma_modules::chaos::ATTRACTOR;

/// What Attractor's face draws.
fn draw() -> StateDraw {
    ATTRACTOR
        .face()
        .and_then(|(_, face)| face.state_space())
        .expect("a state space face")
}

/// Attractor's parameters at their defaults, on Hénon or Lorenz.
fn params(henon: bool) -> Vec<f32> {
    let mut values: Vec<f32> = ATTRACTOR.params.iter().map(|p| p.default).collect();
    let system = ATTRACTOR.param_index("system").expect("System");
    values[system] = f32::from(u8::from(henon));
    values
}

/// The live words are the wing and both coordinates, read back from the
/// trace's newest point; Hénon's name its own outputs.
#[test]
fn the_words_say_the_wing_and_the_point() {
    let trace = Trace {
        points: vec![[0.9, 0.9], [0.3, 0.53]],
        ..Trace::default()
    };
    let words = live_words(&ATTRACTOR, &draw(), &params(false), Some(&trace));
    assert_eq!(words, ["Left wing.", "X minus 0.40, Z 0.53."]);
    let words = live_words(&ATTRACTOR, &draw(), &params(true), Some(&trace));
    assert_eq!(words, ["Left half.", "X minus 0.40, Y 0.53."]);
}

/// Before the module has run, there is no point to name.
#[test]
fn no_trace_says_nothing() {
    assert!(live_words(&ATTRACTOR, &draw(), &params(false), None).is_empty());
}
