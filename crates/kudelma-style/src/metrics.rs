//! Sizes worked out from the chrome's tokens, as functions, so the app
//! writes no arithmetic of sizes where it lays out (visual-system.md, How
//! the app reads it).

use crate::{JackShape, Style};
use kudelma_ui_core::{Point, Rect, Size};

/// The edges of a tile's level-of-detail steps, as zooms: each a size on
/// screen over its size at 100% (visual-system.md, Level of detail, How
/// the step is chosen). A zoom at or above an edge is in that step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetailZooms {
    /// The Full step's edge: port labels at `canvas.detail.full` on
    /// screen.
    pub full: f32,
    /// The Reduced step's edge. Below it is the header-and-jacks step.
    pub reduced: f32,
    /// The zoom from which the title is drawn as text, not a bar.
    pub title: f32,
    /// The zoom from which the header's icon is drawn.
    pub icon: f32,
}

impl Style {
    /// The room a scroll container keeps at its right for its bar,
    /// scrolling or not: the thumb and the inset on either side of it
    /// (ui-layer.md, section 5, rule 12).
    pub const fn scroll_gutter(&self) -> f32 {
        let scroll = &self.chrome.scroll;
        scroll.inset + scroll.width + scroll.inset
    }

    /// The right padding of content inside a scroll container whose other
    /// sides are `horizontal`: `horizontal` less the gutter the container
    /// keeps, and never below none, so the content's margins match whether
    /// it scrolls or not (Brylie's decision, 2026-11-27).
    pub fn scroll_right(&self, horizontal: f32) -> f32 {
        (horizontal - self.scroll_gutter()).max(0.0)
    }

    /// How far a face keeps its handles in from its edges, at 100% zoom: the
    /// handle's half size, the focus ring's gap and width, and the face's
    /// focus inset, so a focused handle at the end of its axis keeps its
    /// whole ring inside the face (module-faces.md, A face as a focus
    /// stop).
    pub const fn face_handle_margin(&self) -> f32 {
        self.faces.handle.size * 0.5 + self.chrome.focus.gap + self.chrome.focus.width + self.faces.focus_inset
    }

    /// The edges of the level-of-detail steps, as zooms, worked out once
    /// from two tokens each and never rounded.
    pub const fn detail_zooms(&self) -> DetailZooms {
        let detail = &self.canvas.detail;
        let text = &self.canvas.text;
        DetailZooms {
            full: detail.full / text.label,
            reduced: detail.reduced / text.label,
            title: detail.title / text.title,
            icon: detail.icon / self.icons.header,
        }
    }

    /// The zoom a patch opens at: port labels at `canvas.detail.opening` on
    /// screen, which is above the Full step's edge, so a patch opens at
    /// Full and stays there for a step or more of zooming out
    /// (visual-system.md, Default zoom).
    pub const fn default_zoom(&self) -> f32 {
        self.canvas.detail.opening / self.canvas.text.label
    }

    /// How far a lamp beside a jack moves that side's port labels in: its
    /// cell, and the gap between a word and its neighbour, so a label does
    /// not run into the lamp (module-faces.md, A lamp beside one jack).
    pub fn port_lamp_room(&self) -> f32 {
        self.faces.lamp.cell + self.chrome.space.gap
    }

    /// How far along its row a port's label starts from the jack's centre
    /// (round G, G5): the port row's box starts past the activity ring
    /// and its gap, the focus ring takes its width inside the box, and the
    /// label starts `canvas.label_inset` inside the ring. A ring that is
    /// not drawn still keeps its room, so a label does not move when a
    /// signal starts.
    pub fn label_start(&self, shape: JackShape) -> f32 {
        self.activity_ring(shape) * 0.5 + self.canvas.ring.gap + self.chrome.focus.width + self.canvas.label_inset
    }

    /// The box a port's row draws its hover outline and focus ring on, in
    /// world units (visual-system.md, Jacks, The port row's marks): across
    /// the row from `chrome.focus.gap` below its top to as far above its
    /// bottom, and along it from the jack's activity ring and
    /// `canvas.ring.gap` past it to `chrome.focus.gap` short of `far`, the
    /// tile's middle. `jack` is the jack's centre and `row` the row's
    /// height. `px` is one screen pixel in world units: the gaps are screen
    /// pixels, so they stay their size at every zoom, and give way to none
    /// when the row on screen has no room for them. An output's box is the
    /// input's, mirrored.
    pub fn row_box(&self, shape: JackShape, jack: Point, far: f32, row: f32, px: f32) -> Rect {
        let gap = self.chrome.focus.gap * px;
        let across = gap.min(row * 0.25);
        let near = self.activity_ring(shape) * 0.5 + self.canvas.ring.gap * px;
        let length = ((far - jack.x).abs() - near - gap).max(0.0);
        let start = if far >= jack.x {
            jack.x + near
        } else {
            jack.x - near - length
        };
        Rect::new(
            Point::new(start, jack.y - row * 0.5 + across),
            Size::new(length, row - 2.0 * across),
        )
    }
}

#[cfg(test)]
mod tests;
