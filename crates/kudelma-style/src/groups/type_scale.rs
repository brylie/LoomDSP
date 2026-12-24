//! The app's text: its font family and sizes (visual-system.md, Type scale).

crate::group! {
    /// The type scale: the font family, and the sizes in logical pixels.
    pub struct TypeScale {
        /// The interface's font family: the one Kudelma bundles, so text
        /// measures the same on every platform (ADR-0098).
        family: FontFamily,
        /// Table cells, row details, captions.
        small: Size,
        /// Running text, hover text, the status bar.
        body: Size,
        /// Buttons, fields, pick lists, toggles, checkboxes.
        control: Size,
        /// Section headings, the patch name.
        heading: Size,
        /// Help and dialog titles.
        title: Size,
        /// The marker of a toggle or a checkbox.
        switch: Size,
        /// The line height, as a multiple of the text size.
        line_height: Ratio,
    }
}
