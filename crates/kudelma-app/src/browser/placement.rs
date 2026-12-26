//! Puts the tiles an edit adds on a free place. The rule itself is in
//! `kudelma-canvas` (`free_place.rs`, free-places.md); this gives it the
//! finished tiles, with their exposed controls and the ports of empty slots.

use crate::App;
use kudelma_canvas::{BrowserPlacement, group_bounds, is_free, nearest_free};
use kudelma_core::ModuleId;
use kudelma_patch::ModulePath;
use kudelma_ui_core::{Rect, Vector};
use std::collections::BTreeSet;

impl App {
    /// Selects and places the new tile within the add's undo step. The
    /// commit builds its actual bounds before a free place is looked for.
    pub(crate) fn commit_added_tile(&mut self, id: ModuleId, placement: BrowserPlacement) -> bool {
        let (start, view) = match placement {
            BrowserPlacement::Pointer(point) => (point, None),
            BrowserPlacement::Toolbar(view) => (super::snap(view.center()), Some(view)),
        };
        self.session.positions.insert(id.0, (start.x, start.y));
        self.session.selection = BTreeSet::from([id.0]);
        let sent = self.commit();
        self.move_to_free_place(&[id.0], view);
        sent
    }

    /// Moves the tiles `ids` of the shown level, whole, to the free place
    /// nearest to where they stand, or with a `view`, nearest to its middle
    /// and inside it when they fit. They keep their places relative to each
    /// other. Call it after the commit that built their bounds.
    pub(crate) fn move_to_free_place(&mut self, ids: &[u32], view: Option<Rect>) {
        let by = free_offset(&self.session.scene, ids, view);
        self.shift_positions(ids, by);
        if by != Vector::ZERO {
            self.session.scene.move_modules(ids, by);
        }
    }

    /// Moves tile `id` of `level`, which the canvas may not show, to the
    /// free place nearest to where it stands.
    pub(crate) fn move_to_free_place_in(&mut self, level: &ModulePath, id: u32) {
        if *level == self.session.level {
            self.move_to_free_place(&[id], None);
            return;
        }
        let scene = self.scene_of(level);
        self.shift_positions(&[id], free_offset(&scene, &[id], None));
    }

    /// Moves the saved positions of `ids` by `by`.
    pub(crate) fn shift_positions(&mut self, ids: &[u32], by: Vector) {
        for id in ids {
            if let Some((x, y)) = self.session.positions.get_mut(id) {
                *x += by.x;
                *y += by.y;
            }
        }
    }
}

/// How far the tiles `ids` of `scene` are from their free place.
fn free_offset(scene: &kudelma_canvas::Scene, ids: &[u32], view: Option<Rect>) -> Vector {
    let bounds = |moves: bool| -> Vec<Rect> {
        let tiles = scene.modules().iter().filter(|tile| ids.contains(&tile.id) == moves);
        tiles.map(|tile| tile.bounds()).collect()
    };
    let (group, others) = (bounds(true), bounds(false));
    let Some(start) = group_bounds(&group).map(Rect::position) else {
        return Vector::ZERO;
    };
    // A free place stays as it is, also off the grid.
    if view.is_none() && is_free(&group, &others) {
        return Vector::ZERO;
    }
    let wished = view.map_or(start, Rect::center);
    nearest_free(&group, &others, wished, view) - start
}

#[cfg(test)]
mod tests;
