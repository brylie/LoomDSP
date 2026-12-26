//! Showing a tile that is, or went, outside the view: the least pan that
//! brings it in, and the slide of a tile that grew and made room
//! (free-places.md, A tile that grows).

use super::*;

/// A tile that grew from a setting and went to a free place: where it would
/// have stood, and where it stands. For [`CanvasModel::grown_request`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrownTile {
    /// The grown tile on its old place.
    pub from: Rect,
    /// The tile where it stands now.
    pub to: Rect,
}

/// What the canvas keeps of the last tile that grew.
#[derive(Debug, Default)]
pub(super) struct Grown {
    /// The request key last seen.
    key: Option<u64>,
    /// The outline that slides, while it does.
    slide: Option<Slide>,
}

/// An outline on its way from the old place to the new one. Drawn over the
/// canvas, so no canvas data is rebuilt while it moves.
#[derive(Debug, Clone, Copy)]
struct Slide {
    tile: GrownTile,
    start: Instant,
    now: Instant,
}

impl Slide {
    /// The outline now: fast at first and slow at the end, so the eye is led
    /// to the new place.
    fn outline(&self) -> Rect {
        let whole = kudelma_style::limits::TILE_SLIDE.as_secs_f32();
        let left = 1.0 - ((self.now - self.start).as_secs_f32() / whole).min(1.0);
        let back = (self.tile.from.position() - self.tile.to.position()) * left.powi(3);
        Rect::new(self.tile.to.position() + back, self.tile.to.size())
    }
}

impl Grown {
    /// True while an outline slides.
    pub(super) fn slides(&self) -> bool {
        self.slide.is_some()
    }

    /// Moves the outline on to `now`, and ends it once it has arrived.
    /// Returns whether there was one.
    pub(super) fn step(&mut self, now: Instant) -> bool {
        let Some(slide) = &mut self.slide else {
            return false;
        };
        slide.now = now;
        if now - slide.start >= kudelma_style::limits::TILE_SLIDE {
            self.slide = None;
        }
        true
    }
}

impl<'a> CanvasModel<'a> {
    /// Shows a tile that grew and moved when a request with a new key
    /// arrives: its outline slides to the new place, and the view pans the
    /// least that shows it, if the tile left it. With reduced motion nothing
    /// slides.
    pub fn grown_request(mut self, key: u64, tile: Option<GrownTile>) -> Self {
        self.grown_request = (key, tile);
        self
    }

    /// Acts on a new [`CanvasModel::grown_request`]. One that stood before
    /// the canvas first looked is over.
    pub(super) fn show_grown(&self, state: &mut CanvasInput, bounds: Rect, now: Instant, out: &mut Reaction) {
        let (key, tile) = self.grown_request;
        let new = state.grown.key.replace(key).is_some_and(|seen| seen != key);
        let Some(tile) = tile.filter(|_| new && state.icons.is_none()) else {
            return;
        };
        if !self.reduced_motion {
            state.grown.slide = Some(Slide { tile, start: now, now });
        }
        // A tile that was out of view before did not leave it.
        if state.camera.visible(bounds.size()).intersects(tile.from)
            && let Some(camera) = reveal_clear_of(
                state.camera,
                tile.to,
                tile.to,
                Rect::new(Point::ORIGIN, bounds.size()),
                self.map_in_view(state.camera, bounds),
            )
        {
            state.camera = camera;
            state.animation = None;
            self.emit(out, CanvasEvent::Camera(camera));
        }
        out.redraw();
    }

    /// The box of the patch map over the canvas, in the canvas's own
    /// coordinates.
    pub(super) fn map_in_view(&self, camera: Camera, bounds: Rect) -> Option<Rect> {
        self.map
            .and_then(|map| map.bounds(self.scene, camera, bounds))
            .map(|map| Rect::new(Point::new(map.x - bounds.x, map.y - bounds.y), map.size()))
    }

    /// The dashed outline of a tile that grew, on its way to its new place.
    pub(super) fn grown_outline(&self, state: &CanvasInput) -> Option<Rect> {
        state.grown.slide.as_ref().map(Slide::outline)
    }
}

/// Where the camera goes to show `tile` (and its focused `part`) in `view`,
/// clear of the patch map floating over the canvas's corner, or `None` when
/// no pan is needed (canvas-accessibility.md, section 6a, rule 42).
///
/// The map is a box in the bottom-right corner, so what it leaves free is
/// not one rectangle. The full view is tried first; if the tile would then
/// sit under the map, the view above the map and the view left of it are
/// tried, and the one that pans less while keeping the tile clear wins. A
/// tile no cut clears takes the cut that pans less.
pub(super) fn reveal_clear_of(camera: Camera, tile: Rect, part: Rect, view: Rect, map: Option<Rect>) -> Option<Camera> {
    let margin = crate::camera::REVEAL_MARGIN;
    let screen = |camera: Camera| {
        let start = camera.to_screen(Point::new(tile.x, tile.y));
        Rect::new(start, Size::new(tile.width * camera.zoom, tile.height * camera.zoom))
    };
    let try_view = |view: Rect| {
        let mut moved = camera;
        moved.reveal(tile, part, view, margin);
        moved
    };
    let full = try_view(view);
    let Some(map) = map.filter(|map| screen(full).intersects(*map)) else {
        return (full != camera).then_some(full);
    };
    let above = Rect::new(view.position(), Size::new(view.width, (map.y - view.y).max(0.0)));
    let left = Rect::new(view.position(), Size::new((map.x - view.x).max(0.0), view.height));
    let distance = |moved: Camera| moved.origin.distance(camera.origin);
    let mut cuts = [try_view(above), try_view(left)];
    cuts.sort_by(|a, b| distance(*a).total_cmp(&distance(*b)));
    let best = cuts
        .iter()
        .copied()
        .find(|moved| !screen(*moved).intersects(map))
        .unwrap_or(cuts[0]);
    (best != camera).then_some(best)
}

#[cfg(test)]
mod tests;
