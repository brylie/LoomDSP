//! Works out the images behind faces (ADR-0107): on the telemetry thread, a
//! few rows at a time, so no meter waits for one, a coarse image first and
//! then the sharp one. It is worked out again only when what it shows
//! changes.

use crate::{App, surface};
use kudelma_canvas::{FaceImage, FaceLayout, WidgetViewKind};
use kudelma_core::{ImageView, ModuleId};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

/// A face, by module and widget.
type Face = (u32, usize);

/// The points on each side of an image, first the coarse one and then the
/// sharp one: two for each unit of a face 12 grid units wide, so it is sharp
/// on a screen of double density.
const SIDES: [u32; 2] = [120, 480];

/// How long the telemetry thread works on images at a time, of the 16 ms
/// between two reads.
pub(crate) const TURN: Duration = Duration::from_millis(4);

/// What one face's image shows.
#[derive(Debug, Clone, Copy)]
pub struct ImageWant {
    /// The numbers it is worked out from.
    pub view: ImageView,
    /// The brightness of a place, by those numbers.
    pub at: fn(&ImageView, [f32; 2]) -> u8,
    /// The view's coordinates at the image's left, bottom, right, and top.
    pub edges: [f32; 4],
    /// The tile it is drawn on. The UI keeps an image by its tile, so one
    /// that moves to another tile is sent again.
    pub tile: u32,
}

impl PartialEq for ImageWant {
    /// Compares what it shows. A face has one way to work it out, and
    /// function addresses are not stable identities across codegen units.
    fn eq(&self, other: &Self) -> bool {
        self.view == other.view && self.edges == other.edges && self.tile == other.tile
    }
}

/// An image being worked out.
#[derive(Debug)]
struct Job {
    want: ImageWant,
    /// Which of [`SIDES`] it is at; past them when it is done.
    stage: usize,
    /// The rows worked out so far, from the top.
    values: Vec<u8>,
}

impl Job {
    /// A job not yet begun.
    fn new(want: ImageWant) -> Self {
        Self {
            want,
            stage: 0,
            values: Vec::new(),
        }
    }

    /// Works out one more row. The image, when that was its last.
    fn row(&mut self) -> Option<FaceImage> {
        let side = *SIDES.get(self.stage)?;
        let row = self.values.len() as u32 / side;
        let [left, bottom, right, top] = self.want.edges;
        // Each point stands for the middle of its square.
        let share = |i: u32| (i as f32 + 0.5) / side as f32;
        let y = top + (bottom - top) * share(row);
        let across = (0..side).map(|i| left + (right - left) * share(i));
        self.values
            .extend(across.map(|x| (self.want.at)(&self.want.view, [x, y])));
        if row + 1 < side {
            return None;
        }
        self.stage += 1;
        FaceImage::new(side, std::mem::take(&mut self.values))
    }
}

/// Every image on screen, and those the UI does not have yet.
#[derive(Debug, Default)]
pub(crate) struct Painter {
    jobs: HashMap<Face, Job>,
    ready: HashMap<Face, Arc<FaceImage>>,
}

impl Painter {
    /// Works on what `wants` lacks until `late` says so, a row at a time,
    /// every coarse image before any sharp one.
    pub(crate) fn work(&mut self, wants: &HashMap<Face, ImageWant>, mut late: impl FnMut() -> bool) {
        self.jobs.retain(|face, job| wants.get(face) == Some(&job.want));
        self.ready.retain(|face, _| wants.contains_key(face));
        for (&face, &want) in wants {
            self.jobs.entry(face).or_insert_with(|| Job::new(want));
        }
        for stage in 0..SIDES.len() {
            for (&face, job) in &mut self.jobs {
                while job.stage == stage {
                    if late() {
                        return;
                    }
                    if let Some(image) = job.row() {
                        self.ready.insert(face, Arc::new(image));
                    }
                }
            }
        }
    }

    /// True while an image is not done.
    pub(crate) fn is_busy(&self) -> bool {
        self.jobs.values().any(|job| job.stage < SIDES.len())
    }

    /// The images the UI does not have, the newest of each face.
    pub(crate) fn ready(&self) -> Vec<(Face, Arc<FaceImage>)> {
        self.ready.iter().map(|(&face, image)| (face, image.clone())).collect()
    }

    /// Notes that the UI has these.
    pub(crate) fn sent(&mut self, images: &[(Face, Arc<FaceImage>)]) {
        for (face, image) in images {
            if self.ready.get(face).is_some_and(|ready| Arc::ptr_eq(ready, image)) {
                self.ready.remove(face);
            }
        }
    }
}

impl App {
    /// The images the faces on screen need. A face's image is at its
    /// settings, not at what modulation makes of them, as every still shape
    /// is (module-faces.md, The shape form).
    pub(crate) fn image_wants(&self) -> HashMap<Face, ImageWant> {
        let graph = self.session.controller.graph();
        let mut wants = HashMap::new();
        for id in self.visible_owners() {
            let Some(node) = graph.node(ModuleId(id)) else {
                continue;
            };
            for index in 0..node.descriptor.panel.widgets.len() {
                let draw = crate::faces::state_space_at(node.descriptor, index);
                let Some((draw, image)) = draw.and_then(|draw| Some((draw, draw.image?))) else {
                    continue;
                };
                let Some(plot_edges) = self.image_edges((id, index)) else {
                    continue;
                };
                let [low, high] = draw.view_at(&node.params).frame;
                let want = ImageWant {
                    view: (image.view)(&node.params),
                    at: image.at,
                    edges: plot_edges.map(|edge| low + edge * (high - low)),
                    tile: surface::drawn_tile(&self.session.hierarchy, id),
                };
                wants.insert((id, index), want);
            }
        }
        wants
    }

    /// Where the edges of a face's image are on its plot's axes, as it is
    /// laid out on its tile.
    fn image_edges(&self, (module, widget): Face) -> Option<[f32; 4]> {
        let tile = self.shown_tile(surface::drawn_tile(&self.session.hierarchy, module))?;
        let WidgetViewKind::Face(face) = &tile.panel.widgets.get(widget)?.kind else {
            return None;
        };
        Some(FaceLayout::new(tile.widget_bounds(widget)?, face).image_edges())
    }

    /// Takes new images from the telemetry thread, for the module and the
    /// tile it is drawn on.
    pub(crate) fn take_images(&mut self, images: Vec<(Face, Arc<FaceImage>)>) {
        for ((module, widget), image) in images {
            let drawn = surface::drawn_tile(&self.session.hierarchy, module);
            for tile in BTreeSet::from([module, drawn]) {
                self.session.values.set_face_image(tile, widget, image.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests;
