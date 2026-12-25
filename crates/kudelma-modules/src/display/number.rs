//! `core.display.number` (MT-VIEW-01): a signal's value as a number on the
//! module's panel, in the unit "Show as" picks. Spec:
//! `docs/design/panel-widgets.md`, Number.

use kudelma_core::signal::pitch;
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel,
    PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, input_index,
    param_index,
};

/// The choices of "Show as", in their order on the select list. Value is
/// first and the default, so a new Number on an LFO or a knob's signal
/// reads a number, not a made-up note.
const SHOW_AS: &[&str] = &["Value", "Note", "Pitch in Hz", "Peak dB", "Percent"];
/// The plain value, the first of [`SHOW_AS`].
const VALUE: usize = 0;
/// A pitch as a note name.
const NOTE: usize = 1;
/// A pitch as a frequency.
const HZ: usize = 2;
/// The falling peak level in decibels.
const DB: usize = 3;
/// The number times 100.
const PERCENT: usize = 4;

/// How fast the dB peak falls: 60 dB a second, the whole range of the
/// house meter in about a second (panels.md, Meter widget).
const FALL_DB_PER_SECOND: f64 = 60.0;
/// A peak below this, -120 dB, counts as silence and reads as no level.
/// *Why:* a peak falling for ever would reach the slow subnormal numbers
/// and never read silence.
const SILENCE: f32 = 1e-6;
/// What the readout says with no cable in `in`.
const NOT_CONNECTED: &str = "Not connected";

/// `core.display.number`: the input's value as text. Passes the input
/// through, so it can sit inline or hang off an output.
pub static NUMBER: ModuleDescriptor = ModuleDescriptor {
    id: "core.display.number",
    version: 1,
    name: "Number Display",
    category: "Display",
    family: kudelma_core::Family::Interface,
    description: "A readout that shows its input as a number: a value, a pitch as a note or in Hz, or a level in dB. \
                  Passes the input through unchanged.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Modulation,
        description: "The signal to read.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The input, unchanged.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "show",
        label: "Show as",
        description: "How to write the number: the plain value, a pitch as a note name or in Hz, the falling peak \
                      level in dB, or the value as a percent.",
        min: 0.0,
        max: (SHOW_AS.len() - 1) as f32,
        default: VALUE as f32,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(SHOW_AS)],
    role: ModuleRole::Dsp(|config| Box::new(Number::new(config.sample_rate))),
    panel: Panel::new(
        7,
        5,
        &[
            Widget::readout_text(0, 0, 7, "value", text).high(2),
            Widget::select(0, 2, "show").wide(7),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "value",
            label: "Value",
            description: "The input's value, in the unit Show as picks. It reads Not connected when no cable reaches \
                          it.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: -1.0,
                max: 1.0,
                unit: "",
                format: DisplayFormat::Number { decimals: 3 },
            },
            text: Some(text),
        },
        DisplaySpec {
            name: "connected",
            label: "Connected",
            description: "1 while a cable is in In, 0 without one.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 1.0,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
        DisplaySpec {
            name: "shown_as",
            label: "Shown as",
            description: "The Show as choice the readout uses now: the knob's choice, or the choice an assignment \
                          moves it to.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: (SHOW_AS.len() - 1) as f32,
                unit: "",
                format: DisplayFormat::Choices(SHOW_AS),
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// The readout's text, from the value, whether `in` has a cable, and Show
/// as. Show as is the choice the module played, from its `shown_as`
/// display, not the knob's, so a modulated choice reads as it plays, and
/// the value and its unit come from the same block, unless a read overlaps
/// a write. Runs on the UI thread.
pub(crate) fn text(read: &PanelRead<'_>) -> String {
    let value = read.displays.first().copied().unwrap_or(f32::NAN);
    let connected = read.displays.get(1).is_some_and(|c| *c >= 0.5);
    if !connected {
        // Words, not "--": a screen reader speaks the readout's text.
        return NOT_CONNECTED.to_string();
    }
    let show = read.displays.get(2).map_or(VALUE, |s| s.round().max(0.0) as usize);
    let number = |value: f32, decimals: u8, unit: &'static str| {
        DisplayRange {
            min: 0.0,
            max: 1.0,
            unit,
            format: DisplayFormat::Number { decimals },
        }
        .text(value)
    };
    match show {
        NOTE => DisplayRange {
            min: 0.0,
            max: 1.0,
            unit: "",
            format: DisplayFormat::Note,
        }
        .text(value),
        HZ if value.is_finite() => {
            // Two decimals below 10 Hz, so an LFO rate such as 0.25 Hz reads
            // as it is set. The switch is on the rounded value, so 9.996 Hz
            // reads "10.0 Hz", not "10.00 Hz".
            let hz = pitch::to_hz(value);
            number(hz, if hz < 9.995 { 2 } else { 1 }, "Hz")
        }
        HZ => "--".to_string(),
        // The house gain text, "−6.0 dB", and "−∞ dB" at silence.
        DB if value.is_finite() => kudelma_core::decibel_text(if value < SILENCE { 0.0 } else { value }),
        DB => "--".to_string(),
        PERCENT => true_minus(number(value * 100.0, 1, "%")),
        // Value, and a choice past the list from an old patch.
        _ => true_minus(number(value, 3, "")),
    }
}

/// The text with a leading minus made a true minus sign (U+2212), so Value
/// and Percent match Peak dB's "−6.0 dB" on the same readout.
fn true_minus(text: String) -> String {
    // Only a sign before a digit: "--" stays the text for no number.
    match text.strip_prefix('-') {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => format!("\u{2212}{rest}"),
        _ => text,
    }
}

/// The Number's state: the latest sample, the falling peak, and whether a
/// cable is in `in`.
#[derive(Clone)]
struct Number {
    /// The latest input sample.
    last: f32,
    /// The peak of the input's size, falling at [`FALL_DB_PER_SECOND`].
    peak: f32,
    /// What the peak is multiplied by each sample.
    fall: f32,
    /// Whether `in` had a cable in the last call.
    connected: bool,
    /// The Show as choice from the knob, through [`Module::set_param`].
    show: usize,
    /// The Show as choice at the last frame of the last call: the knob's,
    /// or the one an assignment moved it to.
    shown_as: usize,
}

impl Number {
    /// Index of `in`.
    const IN: usize = input_index!(NUMBER, "in");
    /// Index of `show`.
    const SHOW: usize = param_index!(NUMBER, "show");

    /// A Number at `sample_rate`, reading silence.
    fn new(sample_rate: f32) -> Self {
        let fall = 10f64.powf(-FALL_DB_PER_SECOND / 20.0 / f64::from(sample_rate)) as f32;
        Self {
            last: 0.0,
            peak: 0.0,
            fall,
            connected: false,
            show: VALUE,
            shown_as: VALUE,
        }
    }
}

impl Module for Number {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        self.connected = io.is_connected(Self::IN);
        if let Some(last) = io.frames().checked_sub(1) {
            let show = io.param_at_or(Self::SHOW, last, self.show as f32);
            self.shown_as = show.round().max(0.0) as usize;
        }
        let ([input], [out]) = io.split::<1, 1>();
        out.copy_from_slice(input);
        for &x in input.iter() {
            // A peak that rises at once and falls at a fixed rate, sample by
            // sample, so it is the same at any block size. A value that is
            // not finite does not enter it, so the peak recovers.
            let size = if x.is_finite() { x.abs() } else { 0.0 };
            self.peak = (self.peak * self.fall).max(size);
            if self.peak < SILENCE {
                self.peak = 0.0;
            }
        }
        if let Some(&x) = input.last() {
            self.last = x;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::SHOW {
            self.show = value.round().max(0.0) as usize;
            self.shown_as = self.show;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = if self.shown_as == DB { self.peak } else { self.last };
        values[1] = if self.connected { 1.0 } else { 0.0 };
        values[2] = self.shown_as as f32;
    }

    fn reset(&mut self) {
        self.last = 0.0;
        self.peak = 0.0;
    }
}

#[cfg(test)]
mod tests;
