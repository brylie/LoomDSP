//! Pan and zoom.

use kudelma_ui_core::{Point, Rect, Size, Vector};

/// Smallest manual zoom. Below this, tiles are a few pixels wide.
pub const MIN_ZOOM: f32 = 0.1;
/// Largest zoom.
pub const MAX_ZOOM: f32 = 4.0;
/// Space kept around a framed patch, in logical pixels.
const FRAME_MARGIN: f32 = 40.0;
/// Space kept between a tile revealed for the focus and the canvas's edge,
/// in logical pixels ([`Camera::reveal`]). Smaller than [`FRAME_MARGIN`],
/// so a reveal pans the least (Brylie's decision, 2026-11-29).
pub const REVEAL_MARGIN: f32 = 16.0;

/// Maps world coordinates to positions inside the canvas widget.
///
/// `screen = (world - origin) * zoom`, in logical pixels relative to the
/// widget's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// World point shown at the widget's top-left corner.
    pub origin: Point,
    /// Logical pixels per world unit.
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            origin: Point::ORIGIN,
            zoom: 1.0,
        }
    }
}

impl Camera {
    /// World point to widget-relative screen point.
    pub fn to_screen(&self, world: Point) -> Point {
        Point::new(
            (world.x - self.origin.x) * self.zoom,
            (world.y - self.origin.y) * self.zoom,
        )
    }

    /// Widget-relative screen point to world point.
    pub fn to_world(&self, screen: Point) -> Point {
        Point::new(
            screen.x / self.zoom + self.origin.x,
            screen.y / self.zoom + self.origin.y,
        )
    }

    /// The world rectangle visible in a widget of this size.
    pub fn visible(&self, size: Size) -> Rect {
        Rect::new(self.origin, Size::new(size.width / self.zoom, size.height / self.zoom))
    }

    /// Moves the view by a screen offset (for example a mouse drag).
    pub fn pan(&mut self, screen_delta: Vector) {
        self.origin -= screen_delta * (1.0 / self.zoom);
    }

    /// Centres the view on a world point without changing the zoom.
    pub(crate) fn centre(&mut self, world: Point, size: Size) {
        self.origin = world - Vector::new(size.width, size.height) * (0.5 / self.zoom);
    }

    /// Zooms by `factor`, keeping the world point under `screen` in place.
    pub fn zoom_at(&mut self, screen: Point, factor: f32) {
        let anchor = self.to_world(screen);
        self.zoom = (self.zoom * factor).clamp(self.zoom.min(MIN_ZOOM), MAX_ZOOM);
        self.origin = Point::new(anchor.x - screen.x / self.zoom, anchor.y - screen.y / self.zoom);
    }

    /// Sets the zoom to `zoom`, keeping the world point under `screen` in
    /// place. Cmd/Ctrl+0 uses it to go back to 100%.
    pub fn zoom_to(&mut self, screen: Point, zoom: f32) {
        let anchor = self.to_world(screen);
        // Set exactly, not by a factor, so 100% is exactly 1.0.
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.origin = Point::new(anchor.x - screen.x / self.zoom, anchor.y - screen.y / self.zoom);
    }

    /// Shows all of `world` inside a widget of this size, with a margin.
    /// Never zooms in past the default zoom, so a small patch frames at the
    /// zoom it opens at (visual-system.md, Default zoom).
    pub fn frame(&mut self, world: Rect, size: Size) {
        let zoom_x = (size.width - 2.0 * FRAME_MARGIN).max(1.0) / world.width.max(1.0);
        let zoom_y = (size.height - 2.0 * FRAME_MARGIN).max(1.0) / world.height.max(1.0);
        self.zoom = zoom_x.min(zoom_y).min(crate::input::DEFAULT_ZOOM);
        let centre = world.center();
        self.origin = Point::new(
            centre.x - size.width / (2.0 * self.zoom),
            centre.y - size.height / (2.0 * self.zoom),
        );
    }

    /// Like [`frame`](Self::frame), but never below `readable`, the zoom
    /// where port labels and captions are drawn. A patch too big to fit
    /// at that zoom shows its left edge, where its sources are placed, and
    /// its top edge if it is also too tall; the user pans to the rest.
    /// *Why:* a patch that opens with every label turned into a bar shows
    /// a new user no words at all (panels.md, Level of detail).
    pub fn frame_readable(&mut self, world: Rect, size: Size, readable: f32) {
        self.frame(world, size);
        if self.zoom >= readable {
            return;
        }
        self.zoom = readable.clamp(MIN_ZOOM, MAX_ZOOM);
        let left = world.x - FRAME_MARGIN / self.zoom;
        let top = if world.height * self.zoom + 2.0 * FRAME_MARGIN <= size.height {
            world.center_y() - size.height / (2.0 * self.zoom)
        } else {
            world.y - FRAME_MARGIN / self.zoom
        };
        self.origin = Point::new(left, top);
    }

    /// Shows one tile, the world rectangle `tile`, as close as it fits with
    /// a margin, at a zoom from `least` to `most`. A tile that does not fit
    /// at `least` shows its left or top edge, so its header stays in view
    /// (visual-system.md, One module at a time).
    pub fn fit_between(&mut self, tile: Rect, size: Size, least: f32, most: f32) {
        let margins = 2.0 * FRAME_MARGIN;
        let zoom_x = (size.width - margins).max(1.0) / tile.width.max(1.0);
        let zoom_y = (size.height - margins).max(1.0) / tile.height.max(1.0);
        let zoom = zoom_x.min(zoom_y).min(most).max(least).clamp(MIN_ZOOM, MAX_ZOOM);
        let start = |start: f32, length: f32, view: f32| {
            if length * zoom + margins <= view {
                start + length / 2.0 - view / (2.0 * zoom)
            } else {
                start - FRAME_MARGIN / zoom
            }
        };
        self.zoom = zoom;
        self.origin = Point::new(
            start(tile.x, tile.width, size.width),
            start(tile.y, tile.height, size.height),
        );
    }
}

impl Camera {
    /// Pans the least distance that shows all of `tile`, a world
    /// rectangle, inside a view of `view`, a rectangle in widget
    /// coordinates: the focus moved to a part of that tile by a key, a
    /// screen reader, or a focus effect (WCAG 2.2, SC 2.4.11). A tile
    /// already shown whole does not move the camera; one that must move
    /// ends `margin` logical pixels in from the edges it crossed. The zoom
    /// never changes. Returns whether the
    /// camera moved.
    ///
    /// On an axis where the tile does not fit, its left or top edge goes
    /// to the margin, as framing a patch too big to fit shows its left and
    /// top edges (`frame_readable`), unless that leaves `part`, the world
    /// rectangle of the focused part, outside: then the least pan that
    /// shows the whole part, so the focus is never hidden. Waiting on
    /// Brylie's answer.
    pub fn reveal(&mut self, tile: Rect, part: Rect, view: Rect, margin: f32) -> bool {
        let zoom = self.zoom;
        // Already shown whole, margin or not: nothing moves. A tile bigger
        // than the view counts as shown while its focused part is.
        let shown = Rect::new(
            self.to_world(view.position()),
            Size::new(view.width / zoom, view.height / zoom),
        );
        let inside = |rect: Rect| {
            rect.x >= shown.x
                && rect.y >= shown.y
                && rect.x + rect.width <= shown.x + shown.width
                && rect.y + rect.height <= shown.y + shown.height
        };
        let fits = tile.width <= shown.width && tile.height <= shown.height;
        if inside(tile) || (!fits && inside(part)) {
            return false;
        }
        // The view in world units, inset by the margin.
        let inset = |start: f32, length: f32| {
            let room = (length - 2.0 * margin).max(0.0);
            let from = if room > 0.0 { start + margin } else { start };
            (from, if room > 0.0 { room } else { length })
        };
        let (view_x, room_x) = inset(view.x, view.width);
        let (view_y, room_y) = inset(view.y, view.height);
        let axis = |origin: f32, view: f32, room: f32, tile: (f32, f32), part: (f32, f32)| -> f32 {
            // The world range shown on this axis.
            let shown = origin + view / zoom;
            let length = room / zoom;
            let least = |start: f32, size: f32| {
                if start < shown {
                    start - shown
                } else if start + size > shown + length {
                    start + size - (shown + length)
                } else {
                    0.0
                }
            };
            if tile.1 <= length {
                return origin + least(tile.0, tile.1);
            }
            // Too big: its start at the margin, unless the part then falls
            // out of the view; a part bigger than the view shows its start.
            if part.0 >= tile.0 && part.0 + part.1 <= tile.0 + length {
                tile.0 - view / zoom
            } else {
                origin + least(part.0, part.1.min(length))
            }
        };
        let before = self.origin;
        self.origin = Point::new(
            axis(
                self.origin.x,
                view_x,
                room_x,
                (tile.x, tile.width),
                (part.x, part.width),
            ),
            axis(
                self.origin.y,
                view_y,
                room_y,
                (tile.y, tile.height),
                (part.y, part.height),
            ),
        );
        self.origin != before
    }
}

#[cfg(test)]
mod tests;
