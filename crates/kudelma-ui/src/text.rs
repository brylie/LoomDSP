//! A text: words, measured by the host and wrapped or not, with links in
//! it and pieces set apart (ui-layer.md, section 5). A live text shows the
//! live value table's words within the room of its sample.
//!
//! Its node is a measured leaf (`layout::TextLeaf`), shared with a field's
//! text. Painting it is the layout's (`draw.rs`).

use crate::element::Link;
use crate::layout::{Arrange, Grow, Leaf, TextLeaf, TextSource};
use kudelma_ui_core::{Color, Span, TextStyle};

/// What a text element holds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TextBlock {
    /// The words, or a live text's sample.
    pub(crate) text: String,
    /// How its pieces are set; empty for plain text.
    pub(crate) spans: Vec<Span>,
    /// Its links, each a stop of its own.
    pub(crate) links: Vec<Link>,
    /// How it is set.
    pub(crate) style: TextStyle,
    /// Lines break to fit the width.
    pub(crate) wrap: bool,
    /// Its colour, or `None` for the panel style's.
    pub(crate) colour: Option<Color>,
    /// It is quiet text ([`crate::Element::quiet`]).
    pub(crate) quiet: bool,
    /// Its words are the live value table's.
    pub(crate) live: bool,
    /// One line, cut in the middle with "…" when its box is narrower than
    /// it, so both ends stay seen ([`crate::Element::cut_middle`]).
    pub(crate) cut: bool,
}

/// Nothing to arrange: its words are its content.
pub(crate) fn arrange(_text: &TextBlock) -> Arrange {
    Arrange::Leaf
}

/// A measured leaf of its words. Its links are added after its record,
/// and a live text's record joins the live labels.
pub(crate) fn grow(text: TextBlock, grow: &mut Grow<'_>) -> Option<Leaf> {
    let TextBlock {
        text,
        spans,
        links,
        style,
        wrap,
        colour,
        quiet,
        live,
        cut,
    } = text;
    grow.links = links;
    if live {
        grow.live_labels.push(grow.index);
    }
    let source = TextSource {
        text,
        spans,
        style,
        wrap,
        colour,
        quiet,
        live,
        cut,
        field: false,
        placeholder: None,
        caret_margin: 0.0,
    };
    Some(Leaf::Text(TextLeaf::new(source, grow.inset)))
}

/// A live text that wraps, for the tests that check every block kind.
#[cfg(test)]
pub(crate) fn sample() -> TextBlock {
    TextBlock {
        text: "Sample".to_owned(),
        spans: Vec::new(),
        links: Vec::new(),
        style: crate::layout::tests::STYLE,
        wrap: true,
        colour: None,
        quiet: false,
        live: true,
        cut: false,
    }
}
