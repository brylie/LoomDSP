//! The role colours of ADR-0052: what each colour means, by its role name
//! (visual-system.md, Signal colours and shapes).

crate::group! {
    /// The twelve role colours, and the two tints that some of them take
    /// when they are drawn as text.
    pub struct Roles {
        /// An audio signal: its jacks and cables.
        audio: Colour,
        /// A modulation signal: its jacks and cables.
        modulation: Colour,
        /// A pitch signal: its jacks and cables.
        pitch: Colour,
        /// A gate signal: its jacks and cables.
        gate: Colour,
        /// A phase signal: its jacks and cables.
        phase: Colour,
        /// A value the player can edit: a knob's arc, a handle, a value
        /// beside its control.
        value: Colour,
        /// A modulation assignment: the arc on a modulated knob, the lines
        /// to its source.
        assignment: Colour,
        /// Keyboard focus: the focus ring.
        focus: Colour,
        /// Selection: the outline round a selected module or cable.
        selection: Colour,
        /// A warning or an error mark.
        warning: Colour,
        /// A light at full brightness, and the ring of a port carrying
        /// signal.
        light_on: Colour,
        /// A light at brightness 0: the ring of an unlit lamp.
        light_off: Colour,
        /// Phase drawn as text, since the Phase colour is under 4.5:1 on
        /// the tile.
        phase_text: Colour,
        /// The Modulation tint: a second Modulation input on a face, dashed,
        /// so A and B differ by line and lightness, never by hue (G24).
        modulation_text: Colour,
        /// A warning's or an error's text on a tile or a raised fill: the
        /// app's error text mixed a quarter of the way to white.
        warning_text: Colour,
    }
}

impl Roles {
    /// The twelve role colours by name, without the text tints: the colours
    /// the floors check apart.
    pub fn twelve(&self) -> [(&'static str, kudelma_ui_core::Color); 12] {
        [
            ("audio", self.audio),
            ("modulation", self.modulation),
            ("pitch", self.pitch),
            ("gate", self.gate),
            ("phase", self.phase),
            ("value", self.value),
            ("assignment", self.assignment),
            ("focus", self.focus),
            ("selection", self.selection),
            ("warning", self.warning),
            ("light_on", self.light_on),
            ("light_off", self.light_off),
        ]
    }
}
