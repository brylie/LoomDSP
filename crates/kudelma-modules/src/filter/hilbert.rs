//! `core.filter.hilbert`: the Hilbert Pair (MT-FILTER-10), two outputs with
//! the same level and phases 90 degrees apart, and their envelope. Spec:
//! `docs/design/filters.md`, Hilbert Pair, rules 41 to 45. The algorithm is
//! [`kudelma_dsp::filter::hilbert`].

use kudelma_core::{
    Channels, Module, ModuleDescriptor, ModuleRole, Panel, PanelRead, PortDefault, PortIo, PortRange, PortSpec,
    ProcessContext, SignalType,
};
use kudelma_dsp::filter::hilbert::Hilbert as Pair;

/// `core.filter.hilbert`.
pub static HILBERT: ModuleDescriptor = ModuleDescriptor {
    id: "core.filter.hilbert",
    version: 1,
    name: "Hilbert Pair",
    category: "Filter",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Splits a signal into two outputs with the same level and a phase 90 degrees apart, for frequency shifting and for an envelope that does not ripple.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "The audio to split.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[
        PortSpec {
            name: "real",
            label: "Real",
            signal: SignalType::Audio,
            description: "The input, with its phase moved.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "imaginary",
            label: "Imaginary",
            signal: SignalType::Audio,
            description: "The same, 90 degrees behind Real at every frequency in the band.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "envelope",
            label: "Envelope",
            signal: SignalType::Modulation,
            description: "The input's amplitude, the length of Real and Imaginary together, without the ripple of a rectifier.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
    ],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Hilbert::new())),
    panel: Panel::EMPTY.spoken(spoken_line),
    displays: &[],
    data: &[],
    roles: &[],
};

/// "Hilbert Pair. 90 degrees from 20 Hz up." (rule 45).
fn spoken_line(_read: &PanelRead<'_>) -> String {
    "Hilbert Pair. 90 degrees from 20 Hz up.".to_string()
}

/// State for `core.filter.hilbert`: one channel.
#[derive(Clone)]
struct Hilbert {
    pair: Pair,
}

impl Hilbert {
    fn new() -> Self {
        Self { pair: Pair::new() }
    }
}

impl Module for Hilbert {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.pair = other.pair;
        true
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        // `split` binds by position: `in`, then `real`, `imaginary`, and
        // `envelope`.
        let ([input], [real, imaginary, envelope]) = io.split::<1, 3>();
        for i in 0..input.len() {
            let outputs = self.pair.tick(super::guard_ringing(input[i]));
            real[i] = outputs.real;
            imaginary[i] = outputs.imaginary;
            envelope[i] = outputs.envelope();
        }
    }

    fn reset(&mut self) {
        self.pair.reset();
    }
}

#[cfg(test)]
mod tests;
