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

    /// The jack shape of the role (ADR-0052, rule 2): Audio a circle,
    /// Modulation a diamond, Pitch a pill, Gate a square, and Phase a ring
    /// with a hand, so each type differs by shape as well as colour
    /// (NFR-UX-03).
    pub const fn jack(self) -> crate::JackShape {
        match self {
            Self::Audio => crate::JackShape::Circle,
            Self::Modulation => crate::JackShape::Diamond,
            Self::Pitch => crate::JackShape::Pill,
            Self::Gate => crate::JackShape::Square,
            Self::Phase => crate::JackShape::PhaseRing,
        }
    }

    /// The role's name, as the role table and the token paths say it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Modulation => "modulation",
            Self::Pitch => "pitch",
            Self::Gate => "gate",
            Self::Phase => "phase",
        }
    }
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

    /// Swatch `index` (0 to 7), in the palette's order: Red, Slate, Blue,
    /// Violet, Brown, Olive, Green, Grey, for the user colours of
    /// FR-CANVAS-07.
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

    /// The fill of a dragged control's ghost: the control's body at
    /// `canvas.panel_edit.ghost` (visual-system.md, Selection and focus).
    pub const fn ghost_fill(&self) -> Color {
        with_alpha(self.surfaces.control_body, self.canvas.panel_edit.ghost)
    }

    /// The ghost of a dragged control over the panel: [`Style::ghost_fill`]
    /// laid over `surfaces.tile`. The drop outline and its arrow are checked
    /// on it (visual-system.md, Selection and focus).
    pub fn ghost_on_tile(&self) -> Color {
        mix(
            self.surfaces.tile,
            self.surfaces.control_body,
            self.canvas.panel_edit.ghost,
        )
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

    /// Phase Wrap and Fold's 0 to 1 zone: the Phase colour at
    /// `faces.line.zone_alpha` (G22).
    pub const fn face_zone(&self) -> Color {
        with_alpha(self.roles.phase, self.faces.line.zone_alpha)
    }

    /// A face's band: the modulation assignment colour at
    /// `faces.band_alpha` (module-faces.md, The band; G11).
    pub const fn face_band(&self) -> Color {
        with_alpha(self.roles.assignment, self.faces.band_alpha)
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

    /// A turned-off assignment's colour: the assignment colour at
    /// `canvas.assignment_off_alpha` of its alpha.
    pub fn assignment_off(&self) -> Color {
        let on = self.roles.assignment;
        with_alpha(on, on.a * self.canvas.assignment_off_alpha)
    }

    /// A scope's line at the Reduced step, as bright as its signal's
    /// `level`: from light off (0) to the signal's colour (1).
    pub fn signal_level(&self, role: SignalRole, level: f32) -> Color {
        mix(self.roles.light_off, self.signal(role), level)
    }

    /// A trace display's lighter line, a level history's peak or a
    /// spectrum's hold: light on mixed toward the text.
    pub fn trace_bright(&self) -> Color {
        mix(self.roles.light_on, self.surfaces.text, self.canvas.trace_bright_mix)
    }

    /// A level history's columns: light off mixed toward light on.
    pub fn trace_dim(&self) -> Color {
        mix(self.roles.light_off, self.roles.light_on, self.canvas.trace_dim_mix)
    }

    /// An XY scope's line fading with its `age`, from the canvas (0) to light on
    /// (1).
    pub fn trace_fade(&self, age: f32) -> Color {
        mix(self.surfaces.canvas, self.roles.light_on, age)
    }
}

#[cfg(test)]
mod tests;
