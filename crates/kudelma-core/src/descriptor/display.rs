//! Display value descriptions: range, format, and how a value travels.

use super::format::note_text;
use super::panel::PanelText;

/// One value a module publishes for the lights on its panel (ADR-0013).
///
/// Write it as a struct literal, so every field is named and a missing one
/// is a compile error, as for [`PortSpec`](super::PortSpec):
///
/// ```
/// use kudelma_core::{DisplayKind, DisplayRange, DisplaySpec};
///
/// const GATE: DisplaySpec = DisplaySpec {
///     name: "gate",
///     label: "Gate",
///     description: "Lit while a key is held.",
///     kind: DisplayKind::Level,
///     range: DisplayRange::UNIT,
///     text: None,
/// };
/// ```
///
/// The name is the stable ID that panels and [`Module::displays`](crate::Module::displays)
/// use. The label is the light's caption, and the description its hover
/// text. Spec: `docs/design/port-and-parameter-text.md`, Display values.
#[derive(Debug, Clone, Copy)]
pub struct DisplaySpec {
    /// Stable name that panel widgets bind to.
    pub name: &'static str,
    /// Short display name, for example "Gate". The caption of its light.
    pub label: &'static str,
    /// What the value shows, in one short sentence that fits a tooltip.
    pub description: &'static str,
    /// How the engine stores it and the UI reads it.
    pub kind: DisplayKind,
    /// The values it can take, for a meter bound to it.
    pub range: DisplayRange,
    /// The value's own words, as the Delay's Echo time says "1/8 dotted,
    /// 375 ms" or "held at 8.0 s", from the module's displays and
    /// parameters. A readout bound to it says them, on the module's tile
    /// and on a sub-patch surface that exposes it, so the words go where
    /// the value goes (module-faces.md, The taps face). `None` reads the
    /// value in its [`DisplayRange`]'s format.
    pub text: Option<PanelText>,
}

impl PartialEq for DisplaySpec {
    /// Display values compare their description. Their own words are
    /// compared by whether there are some: function addresses are not
    /// stable identities.
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.label == other.label
            && self.description == other.description
            && self.kind == other.kind
            && self.range == other.range
            && self.text.is_some() == other.text.is_some()
    }
}

/// The values a display value can take. A meter bound to the value spans this
/// range. If the range holds 0, the meter's bar starts from there. Spec:
/// `docs/design/panel-widgets.md`, Meter on a display value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplayRange {
    /// The lowest value.
    pub min: f32,
    /// The highest value.
    pub max: f32,
    /// The unit in hover text and on a readout, such as "dB". May be empty.
    pub unit: &'static str,
    /// How a readout writes the value.
    pub format: DisplayFormat,
}

/// How a readout writes a display value (panel-widgets.md, Readout).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DisplayFormat {
    /// A plain number with this many decimals, and the unit.
    Number {
        /// Digits after the decimal point.
        decimals: u8,
    },
    /// A pitch as a note name and cents, at 0.1 per octave with 0.0 as middle
    /// C, such as "A4 +12¢".
    Note,
    /// A name for each whole value, counted from the range's lowest.
    Choices(&'static [&'static str]),
}

impl DisplayRange {
    /// From 0 to 1 with no unit: a brightness, or a level as a factor.
    pub const UNIT: Self = Self {
        min: 0.0,
        max: 1.0,
        unit: "",
        format: DisplayFormat::Number { decimals: 2 },
    };

    /// The range of a [`DisplayKind::Gate`] mask of `gates` gates, from 1
    /// to 16: from 0 to 2ⁿ − 1, whole numbers, so a single gate's range is
    /// [`DisplayRange::UNIT`]'s 0 to 1. The registry reads a Gate display's
    /// gate count from its range (`docs/design/telemetry.md`, Gate values,
    /// rule 7).
    pub const fn gates(gates: u8) -> Self {
        assert!(gates >= 1 && gates <= 16, "a gate mask holds 1 to 16 gates");
        Self {
            min: 0.0,
            max: ((1_u32 << gates) - 1) as f32,
            unit: "",
            format: DisplayFormat::Number { decimals: 0 },
        }
    }

    /// The number of gates a [`DisplayKind::Gate`] mask of this range holds,
    /// or `None` for a range no mask has: one that does not run from 0 to
    /// 2ⁿ − 1, for n from 1 to 16.
    pub fn gate_count(&self) -> Option<u8> {
        let top = self.max as u32 + 1;
        let whole = self.max.fract() == 0.0 && self.max >= 1.0 && self.max <= 65_535.0;
        (self.min == 0.0 && whole && top.is_power_of_two()).then(|| top.trailing_zeros() as u8)
    }

    /// What a readout shows for `value`. Text that does not name a number,
    /// such as for NaN, is "--", because a readout never fails.
    pub fn text(&self, value: f32) -> String {
        if !value.is_finite() {
            return "--".to_string();
        }
        match self.format {
            // A time reads in the one format for seconds (module-faces.md,
            // rule 8).
            DisplayFormat::Number { .. } if self.unit == "s" => super::seconds_text(f64::from(value), None),
            DisplayFormat::Number { decimals } => {
                let digits = usize::from(decimals);
                let number = format!("{value:.digits$}");
                // A small negative value rounds to "-0.0". Around silence the
                // text would flip between that and "0.0".
                let number = match number.strip_prefix('-') {
                    Some(rest) if !rest.contains(|c: char| matches!(c, '1'..='9')) => rest,
                    _ => number.as_str(),
                };
                // A negative number shows the true minus sign (U+2212).
                let number = super::minus_signs(number);
                if self.unit.is_empty() {
                    number
                } else {
                    format!("{number} {}", self.unit)
                }
            }
            DisplayFormat::Note => note_text(value),
            DisplayFormat::Choices(names) => {
                let index = (value - self.min).round().max(0.0) as usize;
                names
                    .get(index.min(names.len().saturating_sub(1)))
                    .copied()
                    .unwrap_or("--")
                    .to_string()
            }
        }
    }

    /// Where `value` falls in the range, from 0 to 1.
    pub fn position(&self, value: f32) -> f32 {
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    /// The value at `position`, the opposite of [`DisplayRange::position`].
    pub fn value(&self, position: f32) -> f32 {
        self.min + position * (self.max - self.min)
    }

    /// Where a meter's bar starts, from 0 to 1: the position of 0, or the
    /// bottom of the range if the range does not hold 0.
    pub fn zero(&self) -> f32 {
        self.position(0.0)
    }
}

/// How a display value travels from the engine to a light.
/// Spec: `docs/design/panels.md`, Lights for one-sample triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayKind {
    /// The latest value: each block replaces the last one.
    Level,
    /// A trigger: the module writes 1.0 if a trigger arrived in the block,
    /// else 0.0. The display table keeps a 1.0 until the UI reads it, so a
    /// one-sample trigger between two frames still lights the light.
    Trigger,
    /// Up to 16 gates that can each be high for a very short time, as a
    /// mask: the module writes a whole number whose bit k is set if gate k
    /// was high at any frame of the block, so a single gate writes 1.0 or
    /// 0.0. The display table shows each gate as "high now, or high since
    /// the last read", so a held gate stays lit and a gate shorter than a
    /// frame still lights its light (`docs/design/telemetry.md`, Gate
    /// values).
    Gate,
    /// The latest value, as [`Level`](Self::Level), which each voice can
    /// publish too, for a face that shows every voice
    /// (`docs/design/telemetry.md`, Voice values). A module has at most one.
    Voices,
}

impl DisplayKind {
    /// True for a latest value, which each block replaces: a
    /// [`Level`](Self::Level), or [`Voices`](Self::Voices), which is a
    /// level from voice 1 wherever one value is read. False for a latched
    /// trigger or gate.
    pub const fn is_latest(self) -> bool {
        matches!(self, Self::Level | Self::Voices)
    }

    /// True for a latched value, a [`Trigger`](Self::Trigger) or a
    /// [`Gate`](Self::Gate): reading it takes its latch, so only the UI's
    /// light watcher may read it, and it shows only as a light.
    pub const fn latches(self) -> bool {
        !self.is_latest()
    }
}

/// Most voices whose values the engine stores for one module: the most a
/// cable carries. A module with more counts the rest
/// (`docs/design/telemetry.md`, Voice values).
pub const MAX_VOICE_VALUES: usize = 16;

/// Most display values one module can publish: enough for the multi-lane
/// sequencer's four playing steps and its line-up place and length.
pub const MAX_DISPLAYS: usize = 8;

#[cfg(test)]
mod tests;
