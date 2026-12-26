//! An unpatched `reset` input follows the song
//! ([ADR-0105](../../../docs/adr/0105-an-unpatched-reset-follows-the-song.md),
//! clock.md, An unpatched Reset follows the song): a return to bar 1 starts
//! again each module that steps, counts, or draws from a seeded sequence.

use crate::common;

use common::{busy_without_reset, fed, registry_with_reader, walk_value};
use kudelma_core::{InputKey, ModuleDescriptor, PortDefault, TimeSignature, TransportSettings, input, output, param};
use kudelma_modules::{clock, gate, lfo, logic, phase, rand, transport};
use kudelma_test::{Harness, Render, Signal};

/// The `reset` inputs that keep a default of 0, each with its reason.
const KEEPS_GOING: &[(InputKey, &str)] = &[
    (
        input!(phase::PHASE, "reset"),
        "a restart in the middle of a cycle clicks",
    ),
    (
        input!(lfo::LFO, "reset"),
        "a restart in the middle of a wave clicks, and an LFO on the bar is in line already",
    ),
    (input!(clock::QUANTISE, "reset"), "a restart drops the event it holds"),
    (input!(gate::REPEATER, "reset"), "a restart drops the repeats"),
    (input!(gate::SHAPER, "reset"), "a restart drops the gate"),
    (
        input!(transport::TRANSPORT, "reset"),
        "a switch jack: a cable takes over from its button (ADR-0076)",
    ),
];

/// The modules whose `reset` input follows the song: 23 by ADR-0105, and the
/// Attractor, Chaos Steps, and the Start and Reset Hub, which did before it.
const FOLLOWERS: usize = 26;

/// The frame of the return to bar 1, in the middle of a bar and off every
/// block boundary.
const RETURN: usize = 30_011;

/// Frames in one second, the harness's sample rate.
const RATE: f64 = 48_000.0;

/// The `reset` input of `descriptor`, if it has one.
fn reset_input(descriptor: &'static ModuleDescriptor) -> Option<InputKey> {
    descriptor.input_keys().find(|key| key.name() == "reset")
}

/// Every module with a `reset` input that follows the song.
fn followers() -> Vec<&'static ModuleDescriptor> {
    registry_with_reader()
        .iter()
        .filter(|d| reset_input(d).is_some_and(|key| key.spec().default == PortDefault::TransportReset))
        .collect()
}

/// Every `reset` input reads the transport reset, or stands in
/// [`KEEPS_GOING`] with its reason. A new module fails here until its spec
/// decides.
#[test]
fn every_reset_input_has_a_decided_default() {
    for descriptor in registry_with_reader().iter() {
        let Some(reset) = reset_input(descriptor) else {
            continue;
        };
        let expected = if KEEPS_GOING.iter().any(|&(key, _)| key == reset) {
            PortDefault::Value(0.0)
        } else {
            PortDefault::TransportReset
        };
        assert_eq!(reset.spec().default, expected, "{}", descriptor.id);
    }
    assert_eq!(followers().len(), FOLLOWERS, "the modules ADR-0105 names");
}

/// `descriptor` with every parameter moved, busy inputs, and a running
/// transport that returns to bar 1 on frame [`RETURN`]. `reset` gives the
/// signal on a cable in `reset`; `None` leaves it with no cable.
fn over_a_return(descriptor: &'static ModuleDescriptor, reset: Option<Signal>) -> Harness {
    let harness = busy_without_reset(fed(Harness::new(descriptor).seconds(1.0), descriptor, 1), descriptor)
        .transport(TransportSettings {
            running: true,
            ..TransportSettings::default()
        })
        .transport_reset_at(RETURN as f64 / RATE);
    let harness = descriptor
        .param_keys()
        .fold(harness, |h, key| h.param(key, walk_value(descriptor, key.spec())));
    match (reset, reset_input(descriptor)) {
        (Some(signal), Some(key)) => harness.input(key, signal),
        _ => harness,
    }
}

/// True when every output of `a` and `b` is the same, bit for bit.
fn same(a: &Render, b: &Render) -> bool {
    a.outputs()
        .iter()
        .zip(b.outputs())
        .all(|(a, b)| a.iter().zip(b.iter()).all(|(x, y)| x.to_bits() == y.to_bits()))
}

/// With no cable in `reset`, each module plays over a return to bar 1 what
/// it plays with a trigger on that frame, at every block size.
#[test]
fn a_return_to_bar_1_is_a_trigger_in_reset() {
    let failed: Vec<&str> = followers()
        .into_iter()
        .filter(|descriptor| {
            let unpatched = over_a_return(descriptor, None).check_block_sizes();
            let trigger = Signal::from_fn(|frame| f32::from(u8::from(frame == RETURN)));
            !same(&unpatched, &over_a_return(descriptor, Some(trigger)).render())
        })
        .map(|descriptor| descriptor.id)
        .collect();
    assert!(failed.is_empty(), "differ from a trigger in reset: {failed:?}");
}

/// A trigger on each beat of a song at 120 BPM that starts on frame 0 and
/// again on frame `from`.
fn beats(from: usize) -> Signal {
    Signal::from_fn(move |frame| {
        let song = if frame < from { frame } else { frame - from };
        f32::from(u8::from(song.is_multiple_of(24_000)))
    })
}

/// A Counter, a Clock Divide, and a Random, each on a beat clock, with the
/// output the tests read.
fn song_modules() -> [(Harness, kudelma_core::OutputKey, InputKey); 3] {
    [
        (
            Harness::new(&logic::COUNTER)
                .param(param!(logic::COUNTER, "steps"), 8.0)
                .input(input!(logic::COUNTER, "trigger"), beats(AGAIN)),
            output!(logic::COUNTER, "phase"),
            input!(logic::COUNTER, "reset"),
        ),
        (
            Harness::new(&logic::DIVIDE)
                .param(param!(logic::DIVIDE, "division"), 4.0)
                .input(input!(logic::DIVIDE, "clock"), beats(AGAIN)),
            output!(logic::DIVIDE, "trigger"),
            input!(logic::DIVIDE, "reset"),
        ),
        (
            Harness::new(&rand::RANDOM).input(input!(rand::RANDOM, "trigger"), beats(AGAIN)),
            output!(rand::RANDOM, "out"),
            input!(rand::RANDOM, "reset"),
        ),
    ]
}

/// The frame the song of [`song_modules`] starts again, in the middle of a
/// beat.
const AGAIN: usize = 5 * 24_000 + 7_001;

/// A running transport at 120 BPM.
fn playing(numerator: u32) -> TransportSettings {
    TransportSettings {
        tempo: 120.0,
        time_signature: TimeSignature::new(numerator, 4),
        running: true,
    }
}

/// After a return to bar 1 each module plays what it played from the first
/// start, and a Constant at 0 in `reset` keeps it going.
#[test]
fn a_song_from_the_top_plays_the_same() {
    for held in [false, true] {
        for (harness, out, reset) in song_modules() {
            let mut harness = harness
                .frames(2 * AGAIN)
                .transport(playing(4))
                .transport_reset_at(AGAIN as f64 / RATE);
            if held {
                harness = harness.input(reset, Signal::constant(0.0));
            }
            let render = harness.render();
            let (first, again) = render.output(out).split_at(AGAIN);
            assert_eq!(first == again, !held, "{out:?}, reset held at 0: {held}");
        }
    }
}

/// A new time signature is a jump and no return to bar 1, so a module goes
/// on as with a Constant at 0 in `reset`.
#[test]
fn a_new_time_signature_resets_nothing() {
    for index in 0..song_modules().len() {
        let [open, held] = [false, true].map(|held| {
            let [a, b, c] = song_modules();
            let (harness, out, reset) = match index {
                0 => a,
                1 => b,
                _ => c,
            };
            let mut harness = harness
                .frames(2 * AGAIN)
                .transport(playing(4))
                .transport_at(AGAIN as f64 / RATE, playing(3));
            if held {
                harness = harness.input(reset, Signal::constant(0.0));
            }
            harness.render().output(out).to_vec()
        });
        assert!(open == held, "module {index} was reset by a new time signature");
    }
}
