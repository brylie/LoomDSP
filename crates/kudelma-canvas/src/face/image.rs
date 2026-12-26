//! A face's image: one brightness for each point, worked out by the app and
//! drawn in one rectangle behind the face's lines (ADR-0107). The style turns
//! a brightness into a colour, so the image holds none.

use super::FaceLayout;
use bytemuck::{Pod, Zeroable};
use kudelma_style::{DARK, SignalRole, Style};
use kudelma_ui::paint::packed;
use kudelma_ui_core::{Point, Rect, Size};
use std::sync::Arc;

/// An image: a square of points.
#[derive(Clone, PartialEq, Eq)]
pub struct FaceImage {
    /// Points on each side.
    side: u32,
    /// How bright each point is, row by row from the top left: from 1 to 255,
    /// or 0 for inside.
    values: Vec<u8>,
}

impl FaceImage {
    /// An image of `side` by `side` points, or `None` when `values` holds
    /// another number of them or none.
    pub fn new(side: u32, values: Vec<u8>) -> Option<Self> {
        (side > 0 && values.len() == side as usize * side as usize).then_some(Self { side, values })
    }

    /// Points on each side.
    pub fn side(&self) -> u32 {
        self.side
    }

    /// The brightness of every point.
    pub fn values(&self) -> &[u8] {
        &self.values
    }
}

impl std::fmt::Debug for FaceImage {
    /// Its size alone: its points are hundreds of thousands.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FaceImage({} by {})", self.side, self.side)
    }
}

/// An image as the GPU draws it: its place and its colours.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct ImageInstance {
    /// Left, top, width, height, in world units.
    place: [f32; 4],
    /// The colour of brightness 0.
    inside: [f32; 4],
    /// The colours of brightness 1 and 255.
    far: [f32; 4],
    near: [f32; 4],
    /// The corners' radius in world units, and three unused.
    params: [f32; 4],
}

/// One image on screen: the tile and widget it belongs to, and its place.
#[derive(Debug, Clone)]
pub(crate) struct DrawnImage {
    pub key: (u32, usize),
    pub instance: ImageInstance,
    pub image: Arc<FaceImage>,
}

impl FaceLayout {
    /// Where the face's image goes: its whole well.
    fn image_place(&self) -> Rect {
        let inset = DARK.faces.well.inset;
        Rect::new(
            Point::new(self.area.x + inset, self.area.y),
            Size::new((self.area.width - 2.0 * inset).max(0.0), self.area.height),
        )
    }

    /// Where the image's edges are on the plot's axes, as left, bottom,
    /// right, and top: a little under 0 and over 1, as the well is larger
    /// than the plot. Rounded, so a tile that moves makes no new image.
    pub fn image_edges(&self) -> [f32; 4] {
        let (well, plot) = (self.image_place(), self.plot);
        let (width, height) = (plot.width.max(1.0), plot.height.max(1.0));
        [
            (well.x - plot.x) / width,
            (plot.y + plot.height - well.y - well.height) / height,
            (well.x + well.width - plot.x) / width,
            (plot.y + plot.height - well.y) / height,
        ]
        .map(|edge| (edge * 1024.0).round() / 1024.0)
    }
}

/// The image of the face at `key`, in the colour of `signal`.
pub(crate) fn drawn(
    layout: &FaceLayout,
    key: (u32, usize),
    image: &Arc<FaceImage>,
    signal: SignalRole,
    style: &Style,
) -> DrawnImage {
    let (place, state) = (layout.image_place(), &style.faces.state);
    DrawnImage {
        key,
        instance: ImageInstance {
            place: [place.x, place.y, place.width, place.height],
            inside: packed(state.inside),
            far: packed(style.face_fade(signal, state.image_far)),
            near: packed(style.face_fade(signal, state.image_near)),
            params: [style.faces.well.radius, 0.0, 0.0, 0.0],
        },
        image: image.clone(),
    }
}

#[cfg(test)]
mod tests;
