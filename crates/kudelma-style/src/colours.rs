//! Colours made from tokens: each a named function on [`Style`], whose
//! factor is a token or a live value (visual-system.md, How the definition
//! is built). `mix` is private to this crate, so no code outside it can
//! write a mix where a colour is drawn; the compiler enforces it.

use crate::Style;
use crate::floors::MARK_CONTRAST;
use crate::measure::contrast_ratio;
use kudelma_ui_core::Color;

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

    /// A live step of a grown row, by its `age` from 0, the row before the
    /// newest, to 1, the oldest the face draws (module-faces.md, The rows
    /// form).
    pub fn grown_row(&self, age: f32) -> Color {
        let rows = &self.faces.rows;
        let share = rows.young + (rows.old - rows.young) * age.clamp(0.0, 1.0);
        mix(self.surfaces.face_well, self.roles.modulation, share)
    }

    /// The fill of the body behind a string, which glows with its `share` of the
    /// sound, from 0 to 1 (module-faces.md, The body form).
    pub const fn body_glow(&self, share: f32) -> Color {
        with_alpha(self.faces.body.glow, share.clamp(0.0, 1.0))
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

    /// The veil over a control that is out of use, such as one in an empty
    /// slot: the tile at `canvas.veil`.
    pub const fn veil(&self) -> Color {
        with_alpha(self.surfaces.tile, self.canvas.veil)
    }

    /// The glow of a handle under the pointer: the value colour at
    /// `faces.handle.glow_alpha` (module-faces.md, The look of a handle).
    pub const fn handle_glow(&self) -> Color {
        with_alpha(self.roles.value, self.faces.handle.glow_alpha)
    }

    /// A curve's turns drawn as one band: the Audio colour at
    /// `faces.curve.turn_alpha` (module-faces.md, The signal form).
    pub const fn turn_band(&self) -> Color {
        with_alpha(self.roles.audio, self.faces.curve.turn_alpha)
    }

    /// The part of a band of turns the sound uses: the "now" white at
    /// `faces.curve.turn_alpha` (module-faces.md, The signal form).
    pub const fn turn_band_now(&self) -> Color {
        with_alpha(self.faces.now, self.faces.curve.turn_alpha)
    }

    /// Phase Wrap and Fold's 0 to 1 zone: the Phase colour at
    /// `faces.line.zone_alpha` (G22).
    pub const fn face_zone(&self) -> Color {
        with_alpha(self.roles.phase, self.faces.line.zone_alpha)
    }

    /// A time trace's zone, such as a window or a hold zone: the
    /// Modulation tint at `faces.line.zone_alpha` (module-faces.md, The
    /// time trace).
    pub const fn trace_zone(&self) -> Color {
        with_alpha(self.roles.modulation_text, self.faces.line.zone_alpha)
    }

    /// The span a time trace's output can reach: the Modulation tint at
    /// `faces.trace.span_alpha`, fainter than a zone.
    pub const fn trace_span(&self) -> Color {
        with_alpha(self.roles.modulation_text, self.faces.trace.span_alpha)
    }

    /// The fill under the line of a crowded response curve's peaks: the Audio
    /// colour at `faces.curve.fill_alpha` (module-faces.md, A curve with many
    /// teeth).
    pub const fn face_teeth(&self) -> Color {
        with_alpha(self.roles.audio, self.faces.curve.fill_alpha)
    }

    /// A face's band: the modulation assignment colour at
    /// `faces.band_alpha` (module-faces.md, The band; G11).
    pub const fn face_band(&self) -> Color {
        with_alpha(self.roles.assignment, self.faces.band_alpha)
    }

    /// The opacity a cable carrying `role` rests at, behind the tiles and out
    /// of focus: `canvas.cable_dim`, or more where the colour would fall
    /// under 3:1 on the canvas (visual-system.md, Cables at rest). It never
    /// changes with hover or selection, so moving the pointer only changes
    /// the cables it points at, never the whole patch.
    pub fn cable_rest(&self, role: SignalRole) -> f32 {
        let colour = self.signal(role);
        let reads = |opacity: f32| {
            let drawn = mix(self.surfaces.canvas, colour, opacity);
            contrast_ratio(drawn, self.surfaces.canvas) >= MARK_CONTRAST
        };
        // Whole hundredths, so the same colours give the same opacity on
        // every platform.
        let least = (self.canvas.cable_dim * 100.0).round() as u32;
        (least..100)
            .map(|hundredths| hundredths as f32 / 100.0)
            .find(|&opacity| reads(opacity))
            .unwrap_or(1.0)
    }

    /// A light's colour at `brightness`, from light off (0) to light on (1).
    pub fn light(&self, brightness: f32) -> Color {
        mix(self.roles.light_off, self.roles.light_on, brightness)
    }

    /// A lamp's fill at `brightness`: none while it is dark, so a dark lamp
    /// is a ring and a lit one a disc (visual-system.md, Signal colours and
    /// shapes). Its ring is [`Style::light`].
    pub const fn lamp_fill(&self, brightness: f32) -> Color {
        with_alpha(self.roles.light_on, brightness)
    }

    /// A meter's colour in `zone`.
    pub fn meter(&self, zone: MeterZone) -> Color {
        match zone {
            MeterZone::Low => self.roles.light_on,
            MeterZone::Middle => self.canvas.meter_mid,
            MeterZone::High => self.roles.warning,
        }
    }

    /// A meter's one fill for a value that is not a level, such as gain
    /// reduction: dim text, with no zones, since red means a fault
    /// (panel-widgets.md, Meter on a display value).
    pub const fn meter_neutral(&self) -> Color {
        self.surfaces.text_dim
    }

    /// A turned-off assignment's colour: the assignment colour at
    /// `canvas.assignment_off_alpha` of its alpha.
    pub fn assignment_off(&self) -> Color {
        let on = self.roles.assignment;
        with_alpha(on, on.a * self.canvas.assignment_off_alpha)
    }

    /// A fader slot's meter bar: the audio colour at
    /// `canvas.slot_meter_alpha` (module-faces.md, Levels).
    pub fn slot_meter(&self) -> Color {
        let audio = self.roles.audio;
        with_alpha(audio, audio.a * self.canvas.slot_meter_alpha)
    }

    /// The shade over a fader slot whose strip is not heard: black at
    /// `canvas.slot_silenced`.
    pub fn slot_silenced(&self) -> Color {
        Color::rgba(0.0, 0.0, 0.0, self.canvas.slot_silenced)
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

    /// A time trace's input line, what goes in: its signal's colour mixed
    /// toward the face's well by its role's share, the lowest that keeps
    /// 3:1 (module-faces.md, The time trace).
    pub fn trace_faint(&self, role: SignalRole) -> Color {
        let t = &self.faces.trace;
        let share = match role {
            SignalRole::Audio => t.faint_audio,
            SignalRole::Modulation => t.faint_modulation,
            SignalRole::Pitch => t.faint_pitch,
            SignalRole::Gate => t.faint_gate,
            SignalRole::Phase => t.faint_phase,
        };
        mix(self.surfaces.face_well, self.signal(role), share)
    }

    /// A signal's colour at `share` of its strength over a face's well: a
    /// state space's still shape, and its path as it ages (module-faces.md,
    /// The shape form).
    pub fn face_fade(&self, role: SignalRole, share: f32) -> Color {
        mix(self.surfaces.face_well, self.signal(role), share)
    }

    /// The colour of a table's wave that does not play, at `place` in the
    /// table, from 0 for the first, in front, to 1 for the last
    /// (module-faces.md, A table's waves).
    pub fn stack_wave(&self, place: f32) -> Color {
        let [near, far] = self.faces.stack.shades;
        mix(near, far, place.clamp(0.0, 1.0))
    }

    /// An older dot of an orbit over an image, from grey (0) to the newest
    /// of them (1), which stays dimmer than the white of the point now.
    pub fn orbit(&self, age: f32) -> Color {
        mix(
            self.surfaces.text_dim,
            self.faces.now,
            age * self.faces.state.orbit_near,
        )
    }

    /// An XY scope's line fading with its `age`, from the canvas (0) to its
    /// signal's colour (1).
    pub fn trace_fade(&self, role: SignalRole, age: f32) -> Color {
        mix(self.surfaces.canvas, self.signal(role), age)
    }
}

#[cfg(test)]
mod tests;
