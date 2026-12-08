//! Tests for the kind registry: every kind is in it once, in one family,
//! and each says how it arranges its children.

use super::*;
use crate::flow::Flow;

/// Each kind's sample goes to its own family, as the same kind: the
/// registry's two sections and `Kind::split` agree, and no kind is in both
/// families or none.
#[test]
fn every_kind_goes_to_one_family_as_itself() {
    let kinds = Kind::samples();
    assert_eq!(kinds.len(), Widget::samples().len() + Block::samples().len());
    let (mut widgets, mut blocks) = (Vec::new(), Vec::new());
    for kind in kinds {
        match kind.split() {
            Part::Widget(widget) => widgets.push(widget),
            Part::Block(block) => blocks.push(block),
        }
    }
    assert_eq!(widgets, Widget::samples());
    assert_eq!(blocks, Block::samples());
}

/// Each flow arranges its children as its name says.
#[test]
fn each_flow_arranges_as_named() {
    for (flow, arrange) in [
        (Flow::Row, Arrange::Row),
        (Flow::Column, Arrange::Column),
        (Flow::Stack, Arrange::Stack),
        (Flow::Space, Arrange::Leaf),
        (Flow::CheckBox, Arrange::Labelled),
    ] {
        assert_eq!(Kind::Flow(flow).arrange(), arrange, "{flow:?}");
    }
}

/// A radio group is a column of its radios, and a radio, a select, and a
/// check box's row each sit a mark beside a label at the top; a kind that
/// only draws arranges nothing.
#[test]
fn the_labelled_kinds_arrange_beside_their_labels() {
    use crate::radio::RadioPart;
    assert_eq!(Kind::Radio(RadioPart::Group).arrange(), Arrange::Choices);
    assert_eq!(
        Kind::Radio(RadioPart::Radio { selected: true }).arrange(),
        Arrange::Labelled
    );
    assert_eq!(Kind::Select(crate::select::sample()).arrange(), Arrange::Labelled);
    assert_eq!(Kind::CheckMark(true).arrange(), Arrange::Leaf);
}
