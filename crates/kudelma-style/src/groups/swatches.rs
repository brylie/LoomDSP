//! The user colours of FR-CANVAS-07 (visual-system.md, What stays of the
//! family colours).

crate::group! {
    /// The eight swatch colours and the mix that makes their tints.
    pub struct Swatches {
        /// The eight colours, by name.
        base: (SwatchBase),
        /// How far a tint mixes its colour toward white.
        tint_mix: Ratio,
    }
}

crate::group! {
    /// The eight swatch colours, the user colours of FR-CANVAS-07. Since
    /// #944 no header reads one: headers are neutral, and a family shows
    /// by its icon.
    pub struct SwatchBase {
        /// Red.
        red: Colour,
        /// Slate.
        slate: Colour,
        /// Blue.
        blue: Colour,
        /// Violet.
        violet: Colour,
        /// Brown.
        brown: Colour,
        /// Olive.
        olive: Colour,
        /// Green.
        green: Colour,
        /// Grey.
        grey: Colour,
    }
}

impl SwatchBase {
    /// The eight colours in order: the order of `Family::ALL`.
    pub fn all(&self) -> [kudelma_ui_core::Color; 8] {
        [
            self.red,
            self.slate,
            self.blue,
            self.violet,
            self.brown,
            self.olive,
            self.green,
            self.grey,
        ]
    }
}
