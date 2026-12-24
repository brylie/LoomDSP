//! A crossing grid's nodes for a screen reader (panel-widgets.md, Crossing
//! grid, Screen reader): a group for each row, named for its input, and in
//! it, for each crossing, a slider of its level and a toggle button of its
//! mute.

use super::{add as add_node, inside, slider_value, typed_access};
use crate::a11y::tree::{CrossingsDetail, Detail, Piece, piece_id};
use crate::snapshot::Rect as WorldRect;
use kudelma_canvas::{CanvasTyped, CrossingsView, WidgetViewKind};
use kudelma_ui::CustomNodes;
use kudelma_ui::access::{Access, Action, Role, Value};
use kudelma_ui_core::{Point, Rect, Size, UiId};

/// Adds a crossing grid's nodes, when `detail` is a crossing grid's, and
/// returns true; otherwise adds nothing and returns false. `control` is
/// true for a grid that takes the keys, `menu` for one that offers the
/// tile's menu, and `typed` is the grid's open level field.
pub(super) fn add(
    nodes: &mut CustomNodes,
    (id, detail, rect): (&UiId, &Detail, Option<WorldRect>),
    (control, menu, typed): (bool, bool, Option<&CanvasTyped>),
    (window, bounds): (&dyn Fn(WorldRect) -> Rect, Rect),
) -> bool {
    let (WidgetViewKind::Crossings(view), Some(cells)) = (&detail.kind, &detail.crossings) else {
        return false;
    };
    let grid = CrossingNodes {
        id,
        kind: &detail.kind,
        view,
        detail: cells,
        rect,
        focusable: control,
        menu,
        field: typed.filter(|typed| typed.cell.is_some()),
    };
    grid.add(nodes, window, bounds);
    true
}

/// The crossing grid `kind` drawn at `rect` in the world, as nodes under
/// its own node `id`.
struct CrossingNodes<'a> {
    /// The grid's own node.
    id: &'a UiId,
    /// The grid as the canvas draws it.
    kind: &'a WidgetViewKind,
    /// Its rows, columns, and names.
    view: &'a CrossingsView,
    /// Each crossing now.
    detail: &'a CrossingsDetail,
    /// The grid's place in the world, if it is drawn.
    rect: Option<WorldRect>,
    /// True when its sliders take keyboard focus: a control that is not
    /// turned off.
    focusable: bool,
    /// True when each slider offers the tile's context menu.
    menu: bool,
    /// The open field typing one crossing's level, which takes its
    /// slider's place.
    field: Option<&'a CanvasTyped>,
}

impl CrossingNodes<'_> {
    /// Adds the rows and, in each, its crossings' sliders and switches. A
    /// node has the place of its cell, or `bounds` when the grid is not
    /// drawn. Only a level's slider is a focus stop: the keys reach a mute
    /// on its cell with Space, as the hover text says.
    fn add(&self, nodes: &mut CustomNodes, window: &dyn Fn(WorldRect) -> Rect, bounds: Rect) {
        let style = crate::canvas::canvas_style();
        let grid = self
            .rect
            .map(|rect| Rect::new(Point::new(rect.x, rect.y), Size::new(rect.width, rect.height)));
        let place = |cell: usize| {
            grid.map_or(bounds, |grid| {
                // A node stands where its crossing is drawn now.
                let rotation = self.detail.cells.turn.rotation;
                let rect = kudelma_canvas::crossing_rect(grid, self.view, cell, rotation, style);
                window(WorldRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                })
            })
        };
        let columns = self.view.columns.len();
        for (row, heading) in self.view.rows.iter().enumerate() {
            // A row's group covers its cells.
            let first = place(self.view.cell(row, 0));
            let last = place(self.view.cell(row, columns.saturating_sub(1)));
            let group = Access::new(Role::Group, heading.clone()).size_of_set(columns);
            add_node(
                nodes,
                &piece_id(self.id, self.kind, Piece::Lane(row)),
                group,
                first.union(last),
            );
            for column in 0..columns {
                let cell = self.view.cell(row, column);
                let id = piece_id(self.id, self.kind, Piece::Crossing { cell, mute: false });
                if let Some(typed) = self.field.filter(|typed| typed.cell == Some((row, column))) {
                    let name = self.view.names.get(cell).map_or("", String::as_str);
                    add_node(
                        nodes,
                        &id.clone().with("field"),
                        typed_access(name, typed),
                        typed.bounds,
                    )
                    .text_field(typed.text.clone(), typed.anchor, typed.caret)
                    .stands_in_for(inside(&id));
                } else {
                    let level = add_node(nodes, &id, self.level(cell), place(cell));
                    if self.focusable {
                        level.focusable();
                    }
                }
                add_node(
                    nodes,
                    &piece_id(self.id, self.kind, Piece::Crossing { cell, mute: true }),
                    self.mute(cell),
                    place(cell),
                );
            }
        }
    }

    /// The slider of crossing `cell`'s level: named for the crossing,
    /// valued in its level's units, and described in its knob's words,
    /// then "Muted" while it is muted, "Modulated" while an assignment
    /// moves it, and the output it feeds now while the grid is turned, as
    /// its hover text says: "−6.0 dB. Muted. Now feeds out 2".
    fn level(&self, cell: usize) -> Access {
        let name = self.view.names.get(cell).cloned().unwrap_or_default();
        let state = self.detail.cells.cells.get(cell);
        let position = state.map_or(0.0, |state| state.position);
        let mut words = state.map_or_else(String::new, |state| state.text.clone());
        if state.is_some_and(|state| state.muted) {
            words.push_str(". Muted");
        }
        if state.is_some_and(|state| state.modulated) {
            words.push_str(". Modulated");
        }
        if let Some(feeds) = kudelma_canvas::crossing_feeds_now(self.view, cell, self.detail.cells.turn.rotation) {
            words.push_str(&format!(". {feeds}"));
        }
        let mut access = Access::new(Role::Slider, name)
            .value(slider_value(self.kind, self.detail.level.as_ref(), position))
            .action(Action::Increment)
            .action(Action::Decrement)
            .action(Action::SetValue)
            .description(words);
        if self.menu {
            access = access.action(Action::ShowContextMenu);
        }
        access
    }

    /// The toggle button of crossing `cell`'s mute, "Mute in 1 to out 2",
    /// pressed while it is muted: a two-state button, as a mixer strip's
    /// "M" is (ADR-0093). It offers its cell's menu, as the level does.
    fn mute(&self, cell: usize) -> Access {
        let name = self.view.names.get(cell).map_or_else(String::new, |name| {
            let mut letters = name.chars();
            let first = letters
                .next()
                .map(|c| c.to_lowercase().collect::<String>())
                .unwrap_or_default();
            format!("Mute {first}{}", letters.as_str())
        });
        let muted = self.detail.cells.cells.get(cell).is_some_and(|state| state.muted);
        let access = Access::new(Role::Button, name)
            .value(Value::On(muted))
            .action(Action::Click);
        if self.menu {
            access.action(Action::ShowContextMenu)
        } else {
            access
        }
    }
}
