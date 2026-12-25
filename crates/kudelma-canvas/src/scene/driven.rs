//! The tiles whose readings move with the sound, a toggle that a cable decides
//! over among them (panel-widgets.md, A toggle a cable drives).

use super::{ModuleView, Scene, WidgetView, next_generation};

impl Scene {
    /// Marks the tiles with a toggle that a cable decides over, which moves
    /// with the sound as a light does (panel-widgets.md, A toggle a cable
    /// drives).
    pub fn with_driven_tiles(mut self, tiles: impl IntoIterator<Item = u32>) -> Self {
        self.driven_tiles = tiles.into_iter().collect();
        self.generation = next_generation();
        self
    }

    /// True for a tile that draws live readings, so it is reported while it
    /// is on screen.
    pub fn reads_live(&self, tile: &ModuleView) -> bool {
        self.driven_tiles.contains(&tile.id) || tile.panel.widgets.iter().any(WidgetView::reads_live)
    }
}
