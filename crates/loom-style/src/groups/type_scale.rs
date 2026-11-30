//! The app's text sizes (visual-system.md, Type scale).

crate::group! {
    /// The type scale, in logical pixels.
    pub struct TypeScale {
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
        /// The marker of a toggle, checkbox, or radio button.
        switch: Size,
        /// The line height, as a multiple of the text size.
        line_height: Ratio,
    }
}
