//! Solo on the Mixer and the Stereo Mixer (`docs/design/p1-modules.md`,
//! Mixer): while any strip is soloed only soloed strips are heard, and mute
//! wins over solo.

use kudelma_core::{input, output, param};
use kudelma_modules::mix::{self, strip_heard};
use kudelma_test::{Harness, Signal};

/// Every mute and solo state of two strips: (mute1, mute2, solo1, solo2).
fn states() -> impl Iterator<Item = [bool; 4]> {
    (0..16u8).map(|bits| std::array::from_fn(|n| bits & (1 << n) != 0))
}

/// A Mixer with 0.25 on input 1 and 0.5 on input 2, in `state`.
fn mixer(state: [bool; 4]) -> Harness {
    let on = |b: bool| if b { 1.0 } else { 0.0 };
    Harness::new(&mix::MIXER)
        .frames(1024)
        .input(input!(mix::MIXER, "in1"), Signal::constant(0.25))
        .input(input!(mix::MIXER, "in2"), Signal::constant(0.5))
        .param(param!(mix::MIXER, "mute1"), on(state[0]))
        .param(param!(mix::MIXER, "mute2"), on(state[1]))
        .param(param!(mix::MIXER, "solo1"), on(state[2]))
        .param(param!(mix::MIXER, "solo2"), on(state[3]))
}

/// The rule itself: mute wins, and any solo silences the strips not soloed.
#[test]
fn mute_wins_and_solo_silences_the_rest() {
    assert!(strip_heard(false, false, false));
    assert!(!strip_heard(true, false, false));
    assert!(strip_heard(false, true, true));
    assert!(!strip_heard(false, false, true));
    assert!(!strip_heard(true, true, true));
}

/// For each of the 16 mute and solo states of two strips, the settled
/// output is the sum of the strips the rule says are heard.
#[test]
fn each_of_the_16_states_matches_the_rule() {
    for state in states() {
        let any_solo = state[2] || state[3];
        let heard = |n: usize| strip_heard(state[n], state[n + 2], any_solo);
        let want = if heard(0) { 0.25 } else { 0.0 } + if heard(1) { 0.5 } else { 0.0 };
        let render = mixer(state).render();
        let got = *render.output(output!(mix::MIXER, "out")).last().unwrap();
        assert_eq!(got, want, "state {state:?}");
    }
}

/// Each state, reached by changes during the render, gives the same output
/// at block sizes 1 and many: the solos fade with the mute's smoother.
#[test]
fn each_state_is_the_same_at_every_block_size() {
    for state in states() {
        let on = |b: bool| if b { 1.0 } else { 0.0 };
        Harness::new(&mix::MIXER)
            .seconds(0.02)
            .input(input!(mix::MIXER, "in1"), Signal::phase(100.0))
            .input(input!(mix::MIXER, "in2"), Signal::phase(150.0))
            .param_at(0.005, param!(mix::MIXER, "mute1"), on(state[0]))
            .param_at(0.007, param!(mix::MIXER, "mute2"), on(state[1]))
            .param_at(0.009, param!(mix::MIXER, "solo1"), on(state[2]))
            .param_at(0.011, param!(mix::MIXER, "solo2"), on(state[3]))
            .check_block_sizes();
    }
}

/// The Stereo Mixer follows the same rule on both sides: soloing strip 2
/// silences strip 1.
#[test]
fn the_stereo_mixer_solos_on_both_sides() {
    let render = Harness::new(&mix::STEREO_MIXER)
        .frames(1024)
        .stereo_input(
            input!(mix::STEREO_MIXER, "in1"),
            [Signal::constant(0.5), Signal::constant(0.5)],
        )
        .stereo_input(
            input!(mix::STEREO_MIXER, "in2"),
            [Signal::constant(0.25), Signal::constant(0.125)],
        )
        .param(param!(mix::STEREO_MIXER, "solo2"), 1.0)
        .render();
    let out = output!(mix::STEREO_MIXER, "out");
    let left = *render.voice_output(out, 0, 0).last().unwrap();
    let right = *render.voice_output(out, 0, 1).last().unwrap();
    assert_eq!((left, right), (0.25, 0.125));
}

/// A solo change fades over 5 ms, as a mute does, so it never clicks.
#[test]
fn a_solo_fades_like_a_mute() {
    let render = Harness::new(&mix::MIXER)
        .frames(2048)
        .input(input!(mix::MIXER, "in1"), Signal::constant(1.0))
        .input(input!(mix::MIXER, "in2"), Signal::constant(0.0))
        .param_at(0.01, param!(mix::MIXER, "solo2"), 1.0)
        .render();
    let out = render.output(output!(mix::MIXER, "out"));
    let start = 480;
    assert_eq!(out[start - 1], 1.0);
    assert!(out[start + 60] > 0.0 && out[start + 60] < 1.0, "{}", out[start + 60]);
    assert_eq!(*out.last().unwrap(), 0.0);
}

/// A Mixer loaded with a solo on is silent on the other strips from its
/// first frame: smoothing starts at the values (live-patching.md, rule 7).
#[test]
fn a_solo_saved_in_a_patch_is_heard_from_the_first_frame() {
    let render = Harness::new(&mix::MIXER)
        .frames(64)
        .input(input!(mix::MIXER, "in1"), Signal::constant(1.0))
        .param(param!(mix::MIXER, "solo2"), 1.0)
        .render();
    let out = render.output(output!(mix::MIXER, "out"));
    assert!(out.iter().all(|&v| v == 0.0), "first frames {:?}", &out[..4]);
}

/// A reset of a soloed Mixer gives the same output as a fresh one.
#[test]
fn a_soloed_mixer_resets_clean() {
    Harness::new(&mix::MIXER)
        .seconds(0.02)
        .input(input!(mix::MIXER, "in1"), Signal::phase(100.0))
        .input(input!(mix::MIXER, "in2"), Signal::phase(150.0))
        .param(param!(mix::MIXER, "solo2"), 1.0)
        .check_reset();
}
