//! Reference renders of the mix set's modules.

use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.mix.mixer`: three inputs, one muted.
#[test]
fn mixer() {
    Harness::new(&mix::MIXER)
        .seconds(0.02)
        .input(input!(mix::MIXER, "in1"), Signal::phase(100.0))
        .input(input!(mix::MIXER, "in2"), Signal::constant(0.25))
        .input(input!(mix::MIXER, "in3"), Signal::constant(0.5))
        .param(param!(mix::MIXER, "level1"), 0.5)
        .param(param!(mix::MIXER, "level2"), 2.0)
        .param(param!(mix::MIXER, "mute3"), 1.0)
        .check(reference!("mixer"));
}

/// Reference render for `core.mix.stereo`: a stereo pair balanced to the
/// right, a mono tone panned half left, and a third input muted.
#[test]
fn stereo_mixer() {
    Harness::new(&mix::STEREO_MIXER)
        .seconds(0.02)
        .stereo_input(
            input!(mix::STEREO_MIXER, "in1"),
            [Signal::phase(100.0), Signal::phase(150.0)],
        )
        .input(
            input!(mix::STEREO_MIXER, "in2"),
            Signal::from_fn(|frame| (frame as f32 * 0.03).sin()),
        )
        .input(input!(mix::STEREO_MIXER, "in3"), Signal::constant(0.5))
        .param(param!(mix::STEREO_MIXER, "pan1"), 0.5)
        .param(param!(mix::STEREO_MIXER, "pan2"), -0.5)
        .param(param!(mix::STEREO_MIXER, "level2"), 0.5)
        .param(param!(mix::STEREO_MIXER, "mute3"), 1.0)
        .check(reference!("stereo_mixer"));
}

/// Reference render for `core.mix.crossfade`: equal power at mix 0.25.
#[test]
fn crossfade() {
    Harness::new(&mix::CROSSFADE)
        .seconds(0.02)
        .input(input!(mix::CROSSFADE, "a"), Signal::phase(100.0))
        .input(input!(mix::CROSSFADE, "b"), Signal::constant(0.5))
        .param(param!(mix::CROSSFADE, "mix"), 0.25)
        // Equal power, as this reference was made; a new Crossfade is Linear.
        .param(param!(mix::CROSSFADE, "curve"), 0.0)
        .check(reference!("crossfade"));
}

/// Reference render for the left channel of Join.
#[test]
fn join() {
    Harness::new(&mix::JOIN)
        .seconds(0.02)
        .input(
            input!(mix::JOIN, "left"),
            Signal::from_fn(|frame| (frame as f32 * 0.01).sin()),
        )
        .input(
            input!(mix::JOIN, "right"),
            Signal::from_fn(|frame| (frame as f32 * 0.02).sin()),
        )
        .check(reference!("join"));
}

/// Reference render for Split with a mono input.
#[test]
fn split() {
    Harness::new(&mix::SPLIT)
        .seconds(0.02)
        .input(
            input!(mix::SPLIT, "in"),
            Signal::from_fn(|frame| (frame as f32 * 0.01).sin()),
        )
        .check(reference!("split"));
}

/// Reference render for `core.mix.pan`: a mono tone swept by a slow ramp on
/// the `pan` jack from the knob's place half left.
#[test]
fn pan() {
    Harness::new(&mix::PAN)
        .seconds(0.02)
        .input(
            input!(mix::PAN, "in"),
            Signal::from_fn(|frame| (frame as f32 * 0.03).sin()),
        )
        .input(input!(mix::PAN, "pan"), Signal::from_fn(|frame| frame as f32 / 480.0))
        .param(param!(mix::PAN, "pan"), -0.5)
        .check(reference!("pan"));
}

/// Reference render for `core.mix.mid-side-split` and `core.mix.mid-side-join`:
/// a stereo pair split into mid and side, and two tones joined into a stereo
/// cable.
#[test]
fn mid_side() {
    Harness::new(&mix::MID_SIDE_SPLIT)
        .seconds(0.02)
        .stereo_input(
            input!(mix::MID_SIDE_SPLIT, "in"),
            [Signal::phase(100.0), Signal::phase(150.0)],
        )
        .check(reference!("mid_side_split"));
    Harness::new(&mix::MID_SIDE_JOIN)
        .seconds(0.02)
        .input(
            input!(mix::MID_SIDE_JOIN, "mid"),
            Signal::from_fn(|frame| (frame as f32 * 0.03).sin() * 0.5),
        )
        .input(
            input!(mix::MID_SIDE_JOIN, "side"),
            Signal::from_fn(|frame| (frame as f32 * 0.07).sin() * 0.25),
        )
        .check(reference!("mid_side_join"));
}

/// Reference render for `core.mix.width`: a stereo pair of two phases made
/// half again as wide.
#[test]
fn width() {
    Harness::new(&mix::WIDTH)
        .seconds(0.02)
        .stereo_input(input!(mix::WIDTH, "in"), [Signal::phase(100.0), Signal::phase(150.0)])
        .param(param!(mix::WIDTH, "width"), 1.5)
        .check(reference!("width"));
}

/// Reference render for solo on `core.mix.mixer`: input 2 soloed, input 3
/// soloed and muted, so only input 2 is heard; input 1 is soloed part way.
#[test]
fn mixer_solo() {
    Harness::new(&mix::MIXER)
        .seconds(0.02)
        .input(input!(mix::MIXER, "in1"), Signal::phase(100.0))
        .input(input!(mix::MIXER, "in2"), Signal::phase(150.0))
        .input(input!(mix::MIXER, "in3"), Signal::constant(0.5))
        .param(param!(mix::MIXER, "solo2"), 1.0)
        .param(param!(mix::MIXER, "solo3"), 1.0)
        .param(param!(mix::MIXER, "mute3"), 1.0)
        .param_at(0.01, param!(mix::MIXER, "solo1"), 1.0)
        .check(reference!("mixer_solo"));
}
