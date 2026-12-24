//! Icons view's map of the level on screen (zoom-to-icons.md): the
//! tightened layout of the tiles' places, drawn with the library picture's
//! lines, handed to the canvas as plain data.
//!
//! It is worked out only while the canvas is zoomed out far enough to need
//! it, and again only when the tiles' places or the cables, the level, or
//! the style change, so a patch played at the default zoom never pays for
//! it, and a value turned while zoomed out builds nothing.

use crate::App;
use kudelma_canvas::{IconLine, IconMap, IconStep, IconTile, Scene};
use kudelma_core::Controller;
use kudelma_patch::{Hierarchy, ModulePath};
use kudelma_picture::{Drawing, Level, Step, Tight, TightRoom};
use kudelma_style::Style;
use kudelma_ui_core::Rect;

/// Icons view's map, and what it was built from.
#[derive(Debug, Default)]
pub(crate) struct Icons {
    /// What the map shown or asked for is drawn from: the scene's
    /// structure ([`structure`]), the level's key, and the style's
    /// fingerprint. A change elsewhere, such as a value, builds no new map
    /// (rule 4).
    looked: Option<(u64, u64, u64)>,
    /// The map, while one is wanted.
    pub(crate) map: Option<IconMap>,
    /// True while the canvas shows icons view.
    pub(crate) shown: bool,
    /// The last map asked for. Its number is the map's key, and a map that
    /// comes back for an older one is dropped.
    request: u64,
    /// How many times the level was read for a map, so a test can check
    /// that a value change reads nothing.
    #[cfg(test)]
    plans: u64,
}

/// A hash of what icons view's map is drawn from in `scene`: each tile's
/// id, title, place, and size, and each cable's ends. A value, a light, or
/// a meter changes the scene's generation but none of these, so the map is
/// not built again for it. It is one pass over the tiles and cables, cheap
/// enough for the window's thread.
pub(crate) fn structure(scene: &Scene) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for module in scene.modules() {
        module.id.hash(&mut hasher);
        module.title.hash(&mut hasher);
        let bounds = module.bounds();
        for value in [bounds.x, bounds.y, bounds.width, bounds.height] {
            value.to_bits().hash(&mut hasher);
        }
    }
    for cable in scene.cables() {
        (cable.from, cable.to).hash(&mut hasher);
    }
    hasher.finish()
}

/// The level and the tiles' places, read on the window's thread; the
/// tightened layout and the drawing are worked out from them as background
/// work ([`build`]).
struct Plan {
    /// The level as the picture sees it.
    level: Level,
    /// Each tile's place, in the level's order.
    rects: Vec<Rect>,
    /// The cables between tiles, by their places in the level's order.
    pairs: Vec<(usize, usize)>,
}

/// What `level` holds as `scene` shows its tiles: the level as the picture
/// sees it, the tiles' places in its order, and the cables between them.
fn plan(controller: &Controller, hierarchy: &Hierarchy, level: &ModulePath, scene: &Scene) -> Plan {
    let mut level = Level::of(controller, hierarchy, level.clone());
    // Only what the canvas shows: a tile it has no place for has no icon.
    level.tiles.retain(|tile| scene.module(tile.id).is_some());
    let rects: Vec<Rect> = level
        .tiles
        .iter()
        .filter_map(|tile| scene.module(tile.id).map(|module| module.bounds()))
        .collect();
    let at = |id: u32| level.tiles.iter().position(|tile| tile.id == id);
    let pairs: Vec<(usize, usize)> = level
        .links
        .iter()
        .filter_map(|link| Some((at(link.from)?, at(link.to)?)))
        .collect();
    Plan { level, rects, pairs }
}

/// The map `plan` gives, in `style`, with `key`: the tightened layout,
/// then the drawing. The lines take the time, so this runs as background
/// work in the app.
fn build(plan: &Plan, style: &Style, key: u64) -> IconMap {
    let room = TightRoom {
        column_gap: kudelma_style::tile::COLUMN_GAP,
        row_gap: kudelma_style::tile::ROW_GAP,
    };
    let tight = Tight::new(&plan.rects, &plan.pairs, room);
    let level = &plan.level;
    let drawing = Drawing::placed(level, style, &tight);
    let icons = level
        .tiles
        .iter()
        .zip(drawing.tiles)
        .map(|(tile, drawn)| IconTile {
            module: tile.id,
            square: drawn.square,
            name: drawn.lines,
            // The hover text shows the name alone (rule 20).
            title: tile.name.clone(),
            icon: drawn.icon,
        })
        .collect();
    let lines = drawing
        .lines
        .into_iter()
        .map(|line| IconLine {
            start: line.start,
            steps: line
                .steps
                .into_iter()
                .map(|step| match step {
                    Step::Line(to) => IconStep::Line(to),
                    Step::Curve(points) => IconStep::Curve(points),
                })
                .collect(),
            colour: line.colour,
            width: line.width,
            dash: line.dash,
        })
        .collect();
    IconMap {
        key,
        size: drawing.size,
        text_size: drawing.text_size,
        icons,
        lines,
    }
}

/// The map of `level` as `scene` shows its tiles, in `style`, with `key`,
/// built at once.
#[cfg(test)]
pub(crate) fn icon_map(
    controller: &Controller,
    hierarchy: &Hierarchy,
    level: &ModulePath,
    scene: &Scene,
    style: &Style,
    key: u64,
) -> IconMap {
    build(&plan(controller, hierarchy, level, scene), style, key)
}

impl App {
    /// Asks for icons view's map when the canvas needs it: while it shows
    /// icons view, or is zoomed out past the edge on the way back in, so
    /// the map is there when the zoom passes the Reduced step. Farther in,
    /// the map is dropped. The lines take long to work out in a large
    /// patch, so the map is built as background work, and the canvas
    /// shows the tiles, or the map it had, until it comes.
    pub(crate) fn refresh_icons(&mut self) {
        let style = self.drawn_style();
        let icons = &mut self.session.icons;
        let zoom = self.session.cameras.get(&self.session.level).map(|camera| camera.zoom);
        let wanted = icons.shown || zoom.is_some_and(|zoom| zoom < kudelma_canvas::tiles_edge());
        if !wanted {
            icons.map = None;
            icons.looked = None;
            // A map still being built is dropped when it comes.
            icons.request += 1;
            return;
        }
        let looked = (
            structure(&self.session.scene),
            self.session.level_key,
            style.fingerprint(),
        );
        if icons.looked == Some(looked) {
            return;
        }
        icons.looked = Some(looked);
        icons.request += 1;
        #[cfg(test)]
        {
            icons.plans += 1;
        }
        let request = icons.request;
        let plan = plan(
            &self.session.controller,
            &self.session.hierarchy,
            &self.session.level,
            &self.session.scene,
        );
        self.effect(kudelma_ui::Effects::job(move |waker| {
            let map = build(&plan, style, request);
            let _ = waker.send(crate::Message::IconMap {
                request,
                map: Box::new(map),
            });
        }));
    }

    /// Icons view's map for `request` came: it is shown, unless a newer
    /// one was asked for or icons view is no longer wanted.
    pub(crate) fn icon_map_built(&mut self, request: u64, map: IconMap) {
        if request == self.session.icons.request {
            self.session.icons.map = Some(map);
        }
    }

    /// The canvas went to icons view or back: notes it, and says so once,
    /// politely, with the focused module at its new level (zoom-to-icons.md,
    /// rule 19).
    pub(crate) fn icons_view_changed(&mut self, icons: bool) {
        self.session.icons.shown = icons;
        self.refresh_icons();
        // A focused port has the focus again on the way in only if the
        // focus stayed on its module: an arrow to another icon moved it.
        if !icons
            && let Some(port) = self.session.outline.focus_port
            && self.session.selection.iter().any(|&module| module != port.module)
        {
            self.session.outline.focus_port = None;
        }
        let view = if icons { "Icons" } else { "Tiles" };
        let structure = &self.session.patch_map.structure;
        let module = self.focused_tile().or_else(|| {
            let mut selected = self.session.selection.iter();
            match (selected.next(), selected.next()) {
                (Some(&one), None) => Some(one),
                _ => None,
            }
        });
        let level = match module.and_then(|module| Some((module, structure.tiles.get(&module)?))) {
            Some((module, tile)) => {
                let about = crate::outline::neighbours(structure, module);
                if about.is_empty() {
                    format!("{}.", tile.name)
                } else {
                    format!("{}. {about}", tile.name)
                }
            }
            // The counts of this level, not of the whole patch the status
            // bar counts, so it says which.
            None => format!(
                "{}. {}, {} at this level.",
                self.session.document.name(),
                crate::outline::count(structure.tiles.len(), "module"),
                crate::outline::count(structure.cables.len(), "cable"),
            ),
        };
        self.alerts.announce(format!("{view}. {level}"));
    }
}

#[cfg(test)]
mod tests;
