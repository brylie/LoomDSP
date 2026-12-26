//! Which modules follow the transport, for the sweeps that run each module
//! a second time on a playing transport (module-test-harness.md, "Playing
//! runs").
//!
//! A module that never calls `ctx.transport()` and has no input with a
//! transport port default renders the same on a stopped and a playing
//! transport at the same tempo. Its stopped run already proves the claim, so
//! the playing sweeps leave it out. The guard test
//! `transport_readers::every_transport_reader_is_listed` keeps [`READERS`]
//! complete.

use kudelma_core::{ModuleDescriptor, ModuleRole, PortDefault};
use kudelma_modules::{clock, env, fx, gate, lfo, note, phase, seq, time, transport};

/// Every module source file under `crates/kudelma-modules/src` that calls
/// `ctx.transport()`, with the name of each module descriptor it declares
/// and the descriptor. A file that reads the transport for a module
/// declared elsewhere lists that module, with its name.
pub const READERS: &[(&str, &[(&str, &ModuleDescriptor)])] = &[
    ("clock.rs", &[("CLOCK", &clock::CLOCK)]),
    ("clock/quantise.rs", &[("QUANTISE", &clock::QUANTISE)]),
    ("env/function.rs", &[("FUNCTION_GENERATOR", &env::FUNCTION_GENERATOR)]),
    ("env/segment.rs", &[("SEGMENT_ENVELOPE", &env::SEGMENT_ENVELOPE)]),
    (
        "fx/buffer_repeat.rs",
        &[("BUFFER_REPEAT", &fx::buffer_repeat::BUFFER_REPEAT)],
    ),
    ("fx/delay.rs", &[("DELAY", &fx::delay::DELAY)]),
    (
        "fx/modulated_delay.rs",
        &[("MODULATED_DELAY", &fx::modulated_delay::MODULATED_DELAY)],
    ),
    ("fx/phaser.rs", &[("PHASER", &fx::phaser::PHASER)]),
    ("gate.rs", &[("EUCLID", &gate::EUCLID)]),
    ("gate/automaton.rs", &[("AUTOMATON", &gate::AUTOMATON)]),
    ("gate/markov.rs", &[("MARKOV", &gate::MARKOV)]),
    ("gate/repeater.rs", &[("REPEATER", &gate::REPEATER)]),
    ("gate/shaper.rs", &[("SHAPER", &gate::SHAPER)]),
    ("lfo.rs", &[("LFO", &lfo::LFO)]),
    ("note/arpeggiator.rs", &[("ARPEGGIATOR", &note::ARPEGGIATOR)]),
    ("note/chord.rs", &[("CHORD_SEQUENCER", &note::CHORD_SEQUENCER)]),
    ("note/hold.rs", &[("HOLD", &note::HOLD)]),
    ("note/repeat.rs", &[("REPEAT", &note::REPEAT)]),
    (
        "phase/cycle.rs",
        &[
            ("SCALE", &phase::SCALE),
            ("SHIFT", &phase::SHIFT),
            ("WARP", &phase::WARP),
            ("MIRROR", &phase::MIRROR),
            ("SPLIT", &phase::SPLIT),
        ],
    ),
    (
        "phase.rs",
        &[
            ("WRAP", &phase::WRAP),
            ("SCALE", &phase::SCALE),
            ("SHIFT", &phase::SHIFT),
        ],
    ),
    ("phase/span.rs", &[("SPAN", &phase::SPAN)]),
    ("seq/lanes.rs", &[("LANES", &seq::LANES)]),
    ("time.rs", &[("DELAY", &time::DELAY), ("ALLPASS", &time::ALLPASS)]),
    ("transport.rs", &[("TRANSPORT", &transport::TRANSPORT)]),
];

/// True when an unpatched input with this default reads the transport.
fn reads_transport(default: PortDefault) -> bool {
    match default {
        PortDefault::BarPhase | PortDefault::BeatPhase | PortDefault::Playing | PortDefault::TransportReset => true,
        PortDefault::Value(_) | PortDefault::OwnPhase => false,
    }
}

/// True when `descriptor` can render differently on a playing transport than
/// on a stopped one: it is the Transport, it is in [`READERS`], or one of its
/// inputs has a transport port default. The playing sweeps run these
/// modules only.
pub fn follows_transport(descriptor: &ModuleDescriptor) -> bool {
    matches!(descriptor.role, ModuleRole::Transport { .. })
        || READERS
            .iter()
            .flat_map(|(_, modules)| modules.iter())
            .any(|(_, module)| module.id == descriptor.id)
        || descriptor.inputs.iter().any(|port| reads_transport(port.default))
}
