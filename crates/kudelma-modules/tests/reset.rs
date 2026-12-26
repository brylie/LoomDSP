//! `reset()` returns a module to its start, for every module (module test
//! harness, Reset returns a module to its start). Panic and a transport reset
//! rely on it, and the `Controller` calls it once after a module's first values
//! are set, so a module made with values other than its built-in ones does not
//! glide to them (live patching spec, rule 7).

use crate::common;

use common::transport_readers::follows_transport;
use common::{
    assert_plays, busy_each, choice_failures, fed, in_part, in_parts, pulses, selector, walk_value, walked_modules,
};
use kudelma_core::{MidiEvent, ModuleDescriptor, TransportSettings, input, param};
use kudelma_modules::{gate, lfo};
use kudelma_test::Harness;

/// A one-second harness for `descriptor` with every parameter away from its
/// default and a note left held across `reset()`, so MIDI Note's state is
/// tested.
fn harness(descriptor: &'static ModuleDescriptor, running: bool) -> Harness {
    let start = fed(Harness::new(descriptor).seconds(1.0), descriptor, 1);
    descriptor
        .param_keys()
        .fold(start, |h, key| h.param(key, walk_value(descriptor, key.spec())))
        .midi([MidiEvent::note_on(100, 0, 60, 100)])
        .transport(TransportSettings {
            running,
            ..TransportSettings::default()
        })
}

/// A busy signal on every input, each at its own frequency.
fn on_busy_inputs(harness: Harness, descriptor: &'static ModuleDescriptor) -> Harness {
    busy_each(harness, descriptor)
}

/// The one setting whose state `reset()` keeps: an LFO's wave in Time, which
/// lasts from a minute to days, goes on through a panic (panic.md, What panic
/// does; `lfo::tests::panic_leaves_a_wave_in_time_where_it_is`).
fn keeps_its_place(failure: &str) -> bool {
    failure.starts_with(&format!("rate_mode = 1: {}: ", lfo::LFO.id))
}

/// One message per failing option of each DSP module in `ALL`, and of the
/// Buffer Reader with its audio (buffer-reader.md, rule 22), in part `part`
/// of them ([`in_part`]), naming its setting and module, on the harness
/// `build` makes. With `playing`, only the modules that follow the
/// transport: any other renders as it does stopped, which the stopped
/// sweeps check (module-test-harness.md, "Playing runs").
fn failing(part: usize, playing: bool, build: impl Fn(&'static ModuleDescriptor) -> Harness) -> Vec<String> {
    in_part(walked_modules(), part)
        .filter(|descriptor| !playing || follows_transport(descriptor))
        .flat_map(|descriptor| {
            assert_plays(&build(descriptor), descriptor);
            choice_failures(
                descriptor,
                |spec| walk_value(descriptor, spec),
                || build(descriptor),
                Harness::check_reset,
            )
        })
        .filter(|failure| !keeps_its_place(failure))
        .collect()
}

/// Panics with the IDs of every module in part `part` whose reset leaves
/// state, on the harness `build` makes.
fn check(part: usize, playing: bool, build: impl Fn(&'static ModuleDescriptor) -> Harness) {
    let failed = failing(part, playing, build);
    assert!(failed.is_empty(), "reset() leaves state in:\n{}", failed.join("\n"));
}

in_parts!(
    /// With a busy signal on every input, on a stopped transport.
    reset_clears_every_module_on_busy_inputs_when_stopped,
    |part| check(part, false, |d| on_busy_inputs(harness(d, false), d))
);

in_parts!(
    /// With a busy signal on every input, on a running transport, so state
    /// that only moves during playback is covered too.
    reset_clears_every_module_on_busy_inputs_when_playing,
    |part| check(part, true, |d| on_busy_inputs(harness(d, true), d))
);

in_parts!(
    /// With every input on its port default, on a stopped transport.
    reset_clears_every_module_on_default_inputs_when_stopped,
    |part| check(part, false, |d| harness(d, false))
);

in_parts!(
    /// With every input on its port default, on a running transport, so a
    /// module also clears what it gathers from the bar phase and the play
    /// state.
    reset_clears_every_module_on_default_inputs_when_playing,
    |part| check(part, true, |d| harness(d, true))
);

/// A Selector's reset goes back to the wait and the start of the picks, with a
/// different value on each input so a wrong pick shows.
#[test]
fn reset_clears_selector_picks_and_wait() {
    for mode in [0.0, 2.0] {
        selector(mode).check_reset();
    }
}

/// A clocked Euclidean rhythm's reset goes back to the wait, so its first clock
/// plays step 0 again.
#[test]
fn reset_clears_a_clocked_euclidean_rhythm() {
    Harness::new(&gate::EUCLID)
        .frames(2_000)
        .param(param!(gate::EUCLID, "source"), 1.0)
        .param(param!(gate::EUCLID, "steps"), 8.0)
        .param(param!(gate::EUCLID, "hits"), 3.0)
        .input(input!(gate::EUCLID, "clock"), pulses(500))
        .check_reset();
}
