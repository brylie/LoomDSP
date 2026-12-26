//! What a screen reader meets on a select: its combo box, and while it is
//! open, its list box and options (ui-layer.md, section 7, rules 15 and 32).

use super::{Designed, View, add, inside};
use crate::a11y::tree::{Piece, list_id, piece_id, tile_id};
use kudelma_canvas::{CanvasList, WidgetViewKind};
use kudelma_ui::CustomNodes;
use kudelma_ui::access::{Access, Action, Role, States};
use kudelma_ui_core::UiId;

/// A select's node, with its list open or closed: a combo box that offers
/// Collapse or Expand, and while open controls its list, with the
/// highlighted option as its active descendant (ui-layer.md, section 7,
/// rules 15 and 32; the WAI-ARIA select-only combobox pattern,
/// <https://www.w3.org/WAI/ARIA/apg/patterns/combobox/>).
pub(super) fn select_access(access: Access, id: &UiId, kind: &WidgetViewKind, open: Option<&CanvasList>) -> Access {
    let states = States {
        expanded: Some(open.is_some()),
        ..States::default()
    };
    let access = access.states(states);
    match open {
        Some(list) => access
            .action(Action::Collapse)
            .active_descendant(piece_id(id, kind, Piece::Option(list.option())))
            .controlling(list_id(id)),
        None => access.action(Action::Expand),
    }
}

/// A select whose list is open, as [`add_list`] reads it.
pub(super) struct SelectList<'a> {
    /// The select's ID.
    pub(super) id: &'a UiId,
    /// Its kind, which keys its options' IDs ([`piece_id`]).
    pub(super) kind: &'a WidgetViewKind,
    /// The name its list box takes.
    pub(super) name: &'a str,
    /// Its choices, in order.
    pub(super) options: &'a [String],
}

/// Adds the open list of `select`: a list box beside the select in its
/// tile or in the pane, as the pattern places it, and its options, each
/// named by its choice. Widget `index` of the tile is the select.
pub(super) fn add_list(
    select: &SelectList<'_>,
    open: &CanvasList,
    designed: &Designed<'_>,
    index: usize,
    nodes: &mut CustomNodes,
) {
    let SelectList {
        id,
        kind,
        name,
        options,
    } = *select;
    let list = list_id(id);
    let access = Access::new(Role::ListBox, name.to_owned()).size_of_set(open.rows.len());
    let built = add(nodes, &list, access, open.bounds);
    // The pane's tile has no node: there the list is in the pane itself. On
    // the canvas it is in the tile, also when a slot's part is what `id` is
    // under: a part has no node of its own.
    let holder = match View::of(id) {
        Some(View::Pane | View::Larger) => Vec::new(),
        _ => inside(&tile_id(designed.tile.id)),
    };
    built.held_in(holder);
    designed.hold(index, built);
    for (at, &place) in open.rows.iter().enumerate() {
        let Some(option) = options.get(place) else {
            continue;
        };
        let access = Access::new(Role::ListBoxOption, option.clone())
            .states(States {
                selected: at == open.highlight,
                ..States::default()
            })
            .position_in_set(at)
            .action(Action::Click);
        add(
            nodes,
            &piece_id(id, kind, Piece::Option(place)),
            access,
            open.row_bounds(at),
        );
    }
}
