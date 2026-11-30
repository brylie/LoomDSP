//! Colours made from tokens: each a named function on [`Style`], whose
//! factor is a token or a live value (visual-system.md, How the definition
//! is built). `mix` is private to this crate, so no code outside it can
//! write a mix where a colour is drawn; the compiler enforces it.

use crate::Style;
use loom_ui_core::Color;

/// A signal type's role: what a port's jack and a cable's strip carry
/// (ADR-0007, ADR-0052). The canvas's scene holds a role, never a colour,
/// and [`Style::signal`] turns it into its colour when the canvas builds
/// its GPU data, so a new style reaches every built tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignalRole {
    /// An audio signal.
    Audio,
    /// A modulation signal, a level included.
    Modulation,
    /// A pitch signal.
    Pitch,
    /// A gate signal, a trigger included.
    Gate,
    /// A phase signal.
    Phase,
}

impl SignalRole {
    /// Every role, in the role table's order.
    pub const ALL: [Self; 5] = [Self::Audio, Self::Modulation, Self::Pitch, Self::Gate, Self::Phase];
}

/// A meter's zone, chosen by the meter from its level (panels.md, Meter
/// widget). The thresholds are measuring, not style, so they stay with the
/// meter; the zone's colour is the style's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterZone {
    /// Below the middle zone: light on.
    Low,
    /// The middle zone: today the editable value's orange.
    Middle,
    /// The loudest zone: the warning red.
    High,
}

/// `a` mixed toward `b` by `t`, every channel and the alpha, `t` from 0
/// (`a`) to 1 (`b`).
pub(crate) fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

/// `colour` with its alpha replaced by `alpha`.
const fn with_alpha(colour: Color, alpha: f32) -> Color {
    Color { a: alpha, ..colour }
}

impl Style {
    /// A signal role's colour, from the role table.
    pub fn signal(&self, role: SignalRole) -> Color {
        match role {
            SignalRole::Audio => self.roles.audio,
            SignalRole::Modulation => self.roles.modulation,
            SignalRole::Pitch => self.roles.pitch,
            SignalRole::Gate => self.roles.gate,
            SignalRole::Phase => self.roles.phase,
        }
    }

    /// Swatch `index` (0 to 7), in `Family::ALL` order.
    pub fn swatch(&self, index: usize) -> Color {
        self.swatches.base.all()[index]
    }

    /// Swatch `index`'s lighter tint: its colour mixed toward white by
    /// `swatches.tint_mix`. A tint takes dark text.
    pub fn swatch_tint(&self, index: usize) -> Color {
        mix(self.swatch(index), Color::WHITE, self.swatches.tint_mix)
    }

    /// The 16 swatches users pick from (FR-CANVAS-07): the eight colours,
    /// then their tints.
    pub fn swatches(&self) -> [Color; 16] {
        std::array::from_fn(|i| if i < 8 { self.swatch(i) } else { self.swatch_tint(i - 8) })
    }

    /// The colours kept for one meaning each, which no swatch may look
    /// like: editable values, modulation assignments, lights, focus, and
    /// warnings.
    pub fn reserved(&self) -> [Color; 5] {
        [
            self.roles.value,
            self.roles.assignment,
            self.roles.light_on,
            self.roles.focus,
            self.roles.warning,
        ]
    }

    /// A modulation card's fill: the raised fill at `chrome.card_alpha`.
    pub const fn card_fill(&self) -> Color {
        with_alpha(self.chrome.raised, self.chrome.card_alpha)
    }

    /// A modulation card's border: the edge at `chrome.card_alpha`.
    pub const fn card_border(&self) -> Color {
        with_alpha(self.chrome.edge, self.chrome.card_alpha)
    }

    /// The veil over a control that is out of use, such as one in an empty
    /// slot: the tile at `canvas.veil`.
    pub const fn veil(&self) -> Color {
        with_alpha(self.surfaces.tile, self.canvas.veil)
    }

    /// A light's fill at `brightness`, from light off (0) to light on (1).
    pub fn light(&self, brightness: f32) -> Color {
        mix(self.roles.light_off, self.roles.light_on, brightness)
    }

    /// A meter's colour in `zone`.
    pub fn meter(&self, zone: MeterZone) -> Color {
        match zone {
            MeterZone::Low => self.roles.light_on,
            MeterZone::Middle => self.canvas.meter_mid,
            MeterZone::High => self.roles.warning,
        }
    }

    /// A clock mark's colour on a transport input: the module's `accent`
    /// mixed toward the dim text by `canvas.clock_mark_mix`, at
    /// `canvas.clock_mark_alpha` (panels.md, Clock mark on transport
    /// inputs). #944 replaces it with the dim text.
    pub fn clock_mark(&self, accent: Color) -> Color {
        let mixed = mix(accent, self.surfaces.text_dim, self.canvas.clock_mark_mix);
        with_alpha(mixed, self.canvas.clock_mark_alpha)
    }

    /// A turned-off assignment's colour: the assignment colour at
    /// `canvas.assignment_off_alpha` of its alpha.
    pub fn assignment_off(&self) -> Color {
        let on = self.roles.assignment;
        with_alpha(on, on.a * self.canvas.assignment_off_alpha)
    }

    /// A family `accent` mixed toward the text by `canvas.family_tint_mix`:
    /// a meter bar from zero and a shape preview's line. #944 removes it.
    pub fn family_tint(&self, accent: Color) -> Color {
        mix(accent, self.surfaces.text, self.canvas.family_tint_mix)
    }

    /// A scope's bright trace: light on mixed toward the text.
    pub fn trace_bright(&self) -> Color {
        mix(self.roles.light_on, self.surfaces.text, self.canvas.trace_bright_mix)
    }

    /// A scope's dim trace: light off mixed toward light on.
    pub fn trace_dim(&self) -> Color {
        mix(self.roles.light_off, self.roles.light_on, self.canvas.trace_dim_mix)
    }

    /// A scope trace fading with its `age`, from the canvas (0) to light on
    /// (1).
    pub fn trace_fade(&self, age: f32) -> Color {
        mix(self.surfaces.canvas, self.roles.light_on, age)
    }
}

#[cfg(test)]
mod tests;
