//! A text field's or a text area's place in the layout: its text, measured
//! as a text's is, one line at least one em wide so an empty field still
//! has room for its caret. Its editor, clipboard, and screen reader
//! actions are the rest of `field.rs`, and its keys are `field/keys.rs`.

use crate::layout::{Arrange, Grow, Leaf, TextLeaf, TextSource};
use kudelma_ui_core::{Color, TextStyle};

/// What a field element holds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FieldBlock {
    /// Its text, as the app last set it.
    pub(crate) text: String,
    /// How it is set.
    pub(crate) style: TextStyle,
    /// It is a text area, of many lines.
    pub(crate) many: bool,
    /// Its placeholder and its colour, shown while it is empty.
    pub(crate) placeholder: Option<(String, Color)>,
    /// How far inside its box its caret stays when it scrolls.
    pub(crate) caret_margin: f32,
}

/// Nothing to arrange: its text is its content.
pub(crate) fn arrange(_field: &FieldBlock) -> Arrange {
    Arrange::Leaf
}

/// A measured leaf of its text, which wraps to its width in a text area so
/// it grows with its lines. Its record joins the layout's fields.
pub(crate) fn grow(field: FieldBlock, grow: &mut Grow<'_>) -> Option<Leaf> {
    let FieldBlock {
        text,
        style,
        many,
        placeholder,
        caret_margin,
    } = field;
    grow.fields.push(grow.index);
    let source = TextSource {
        text,
        spans: Vec::new(),
        style,
        wrap: many,
        colour: None,
        quiet: false,
        live: false,
        cut: false,
        field: true,
        placeholder,
        caret_margin,
    };
    Some(Leaf::Text(TextLeaf::new(source, grow.inset)))
}

/// A text area, for the tests that check every block kind.
#[cfg(test)]
pub(crate) fn sample() -> FieldBlock {
    FieldBlock {
        text: "Notes".to_owned(),
        style: crate::layout::tests::STYLE,
        many: true,
        placeholder: None,
        caret_margin: 4.0,
    }
}
