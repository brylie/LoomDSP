//! Sizes worked out from the chrome's tokens, as functions, so the app
//! writes no arithmetic of sizes where it lays out (visual-system.md, How
//! the app reads it).

use crate::Style;

impl Style {
    /// The room a scroll container keeps at its right for its bar,
    /// scrolling or not: the thumb and the inset on either side of it
    /// (ui-layer.md, section 5, rule 12).
    pub const fn scroll_gutter(&self) -> f32 {
        let scroll = &self.chrome.scroll;
        scroll.inset + scroll.width + scroll.inset
    }

    /// The right padding of content inside a scroll container whose other
    /// sides are `horizontal`: `horizontal` less the gutter the container
    /// keeps, and never below none, so the content's margins match whether
    /// it scrolls or not (Brylie's decision, 2026-11-27).
    pub fn scroll_right(&self, horizontal: f32) -> f32 {
        (horizontal - self.scroll_gutter()).max(0.0)
    }
}

#[cfg(test)]
mod tests;
