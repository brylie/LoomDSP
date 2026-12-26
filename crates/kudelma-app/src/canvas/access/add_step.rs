//! The accessibility node of a step grid's "+" cell (panel-widgets.md, Step
//! grid, The + cell).

use super::*;

impl GridNodes<'_> {
    /// The "+" cell's node, after the cells: a button that adds a step,
    /// whose description says which one. None while the grid has no "+".
    pub(super) fn add_add_step(&self, nodes: &mut CustomNodes, window: &dyn Fn(WorldRect) -> Rect) {
        let place = (self.origin).and_then(|origin| self.view.add_step(origin, &self.cells.data));
        let Some(rect) = place else {
            return;
        };
        let step = self.cells.data.number(self.cells.drawn(0));
        let access = Access::new(Role::Button, kudelma_canvas::ADD_STEP)
            .description(format!("Adds step {step}."))
            .action(Action::Click);
        let place = window(WorldRect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        });
        let built = add(nodes, &piece_id(self.id, self.kind, Piece::AddStep), access, place);
        if self.focusable {
            built.focusable();
        }
    }
}
