//! A tile that a setting made larger, so that it is in the way of a
//! neighbour, goes to a free place (free-places.md, A tile that grows).
//!
//! An edit's start notes the size of each tile, and its end compares them,
//! before the undo step is made, so the move is part of the step. Undo,
//! opening a patch, and MIDI make no such edit, so they move nothing. What
//! MIDI changed while an edit was open is told apart as undo tells it: a
//! mapped parameter that the player did not set.

use crate::{App, scene};
use kudelma_canvas::{GRID, GrownTile, Scene, free_growth};
use kudelma_core::ModuleId;
use kudelma_patch::ModulePath;
use kudelma_ui_core::{Rect, Size, Vector};
use std::collections::{BTreeMap, BTreeSet};

/// What growth keeps between the start and the end of an edit, and for the
/// canvas and the status line after it.
#[derive(Debug, Default)]
pub(crate) struct Growth {
    /// The tiles at the start of the edit in progress.
    watch: Option<Watch>,
    /// The last tile of the shown level that made room, and a number that is
    /// new for each, for [`kudelma_canvas::CanvasModel::grown_request`].
    pub(crate) shown: (u64, Option<GrownTile>),
    /// What the status line says once the message is applied, after the
    /// edit's own words.
    words: Vec<String>,
}

/// The tiles an edit can make larger: those of the shown level, and of each
/// level above, where the sub-patch the player is in has its tile.
#[derive(Debug)]
struct Watch {
    levels: Vec<(ModulePath, Sizes)>,
    modes: Vec<(u32, usize, i64)>,
}

/// Each tile's size, and the size the player gave it, if any.
type Sizes = BTreeMap<u32, (Size, Option<(u8, u8)>)>;

impl App {
    /// Notes the tile sizes at the start of an edit. Does nothing while one
    /// is open.
    pub(crate) fn watch_growth(&mut self) {
        if self.session.growth.watch.is_some() {
            return;
        }
        let shown = &self.session.level;
        let sizes = |scene: &Scene| -> Sizes {
            let given = |id: u32| self.session.sizes.get(&id).copied();
            let tiles = scene.modules().iter();
            tiles.map(|m| (m.id, (m.bounds().size(), given(m.id)))).collect()
        };
        let above = (0..shown.0.len()).map(|n| {
            let level = shown.prefix(n);
            let sizes = sizes(&self.scene_of(&level));
            (level, sizes)
        });
        let watch = Watch {
            levels: above.chain([(shown.clone(), sizes(&self.session.scene))]).collect(),
            modes: scene::mode_key(&self.session.controller),
        };
        self.session.growth.watch = Some(watch);
    }

    /// The tiles of `level` as they are now, also when the canvas shows
    /// another level.
    pub(crate) fn scene_of(&self, level: &ModulePath) -> Scene {
        scene::build(
            &self.session.controller,
            &self.session.hierarchy,
            level,
            &self.session.positions,
            &self.session.sizes,
        )
    }

    /// Ends the watch: each tile that the player's edit made larger, and
    /// that is now in the way of another, goes alone to the nearest free
    /// place. Called as the edit's step is recorded.
    pub(crate) fn make_room(&mut self) {
        let Some(watch) = self.session.growth.watch.take() else {
            return;
        };
        let modes = scene::mode_key(&self.session.controller);
        if modes != self.session.mode_key {
            // A value alone does not rebuild the tiles until it is shown.
            self.refresh_values();
        }
        let played = self.played_by_midi(&watch.modes, &modes);
        for (level, sizes) in &watch.levels {
            self.make_room_in(level, sizes, &played);
        }
    }

    /// [`App::make_room`] for the tiles of one level.
    fn make_room_in(&mut self, level: &ModulePath, before: &Sizes, played: &BTreeSet<u32>) {
        let shown = *level == self.session.level;
        let list = |scene: &Scene| -> (Vec<(u32, Rect)>, Vec<String>) {
            let tiles = scene.modules().iter();
            tiles.map(|m| ((m.id, m.bounds()), m.title.clone())).unzip()
        };
        let (mut tiles, names) = if shown {
            list(&self.session.scene)
        } else {
            list(&self.scene_of(level))
        };
        for i in 0..tiles.len() {
            let (id, after) = tiles[i];
            let Some(&(size, given)) = before.get(&id) else {
                continue;
            };
            let grew = after.width > size.width || after.height > size.height;
            // A size the player drags is held back at the neighbour instead.
            let resized = given != self.session.sizes.get(&id).copied();
            if !grew || resized || played.contains(&id) {
                continue;
            }
            let others: Vec<Rect> = tiles.iter().filter(|t| t.0 != id).map(|t| t.1).collect();
            let by = free_growth(Rect::new(after.position(), size), after, &others);
            if by == Vector::ZERO {
                continue;
            }
            let to = Rect::new(after.position() + by, after.size());
            tiles[i].1 = to;
            self.shift_positions(&[id], by);
            if shown {
                self.session.scene.move_modules(&[id], by);
                let growth = &mut self.session.growth;
                growth.shown = (growth.shown.0 + 1, Some(GrownTile { from: after, to }));
            }
            let name = &names[i];
            let up = self.session.level.0.len().saturating_sub(level.0.len());
            self.session.growth.words.push(moved_text(name, by, up));
        }
    }

    /// The tiles whose panel MIDI changed since `before`: those that hold a
    /// mapped parameter which moved and which the player did not set.
    fn played_by_midi(&self, before: &[(u32, usize, i64)], now: &[(u32, usize, i64)]) -> BTreeSet<u32> {
        let before: BTreeSet<_> = before.iter().collect();
        let graph = self.session.controller.graph();
        let mapped: BTreeSet<(u32, usize)> = graph.midi_mappings().map(|(_, m)| (m.target.0, m.param)).collect();
        let hierarchy = &self.session.hierarchy;
        now.iter()
            .filter(|key| !before.contains(key))
            .filter(|(module, index, _)| {
                mapped.contains(&(*module, *index)) && !self.session.edits.touched(*module, *index)
            })
            .flat_map(|(module, ..)| {
                // The module's own tile, and that of each sub-patch round it.
                let path = hierarchy.path_of(ModuleId(*module));
                let above = (1..path.0.len()).filter_map(move |n| hierarchy.surface_tile(&path.prefix(n)));
                above.chain([ModuleId(*module)])
            })
            .flat_map(|id| [Some(id), hierarchy.slot_of_part(id)])
            .flatten()
            .map(|id| id.0)
            .collect()
    }

    /// Says where a tile that grew went, after what its edit says, on the
    /// status line and to a screen reader.
    pub(crate) fn say_growth(&mut self) {
        let words = std::mem::take(&mut self.session.growth.words);
        if words.is_empty() {
            return;
        }
        // The count of loops is no word of the edit's.
        if self.alerts.status() == self.loops_text() {
            self.alerts.announce(words.join(" "));
        } else {
            self.alerts.announce_after(&words.join(" "));
        }
    }

    /// Forgets a move that undo takes back in the same action.
    pub(crate) fn forget_growth(&mut self) {
        self.session.growth.words.clear();
        self.session.growth.shown.1 = None;
    }
}

/// What the status line says of tile `name` that grew and moved by `by`, on
/// the level `up` levels above the shown one.
fn moved_text(name: &str, by: Vector, up: usize) -> String {
    let part = |length: f32, less: &str, more: &str| {
        let steps = (length.abs() / GRID).round();
        let word = if steps == 1.0 { "step" } else { "steps" };
        (steps > 0.0).then(|| format!("{steps} {word} {}", if length < 0.0 { less } else { more }))
    };
    let way: Vec<String> = [part(by.x, "left", "right"), part(by.y, "up", "down")]
        .into_iter()
        .flatten()
        .collect();
    let level = match up {
        0 => String::new(),
        1 => ", one level up".to_string(),
        n => format!(", {n} levels up"),
    };
    format!("{name} grew and moved {} to stay clear{level}.", way.join(" and "))
}

#[cfg(test)]
mod tests;
