//! A canvas frame as plain data, for the gallery (visual-system.md, How CI
//! compares the gallery): what the GPU pipelines would be given, as lists
//! of numbers, with no GPU. Most of what the canvas draws is instances, not
//! a paint list (ADR-0010), so the gallery compares these lists beside the
//! panels' paint list.
//!
//! Every instance type is a `#[repr(C)]` run of `f32` quads, so each item
//! is read as its numbers, and each list says which quads are colours, so
//! the gallery compares a colour by its 8-bit steps and a place within
//! 1/64 of a logical pixel.

use crate::CanvasFrame;
use bytemuck::Pod;

/// One list of instances: its name, which of each item's quads of four are
/// colours, and every item's numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordList {
    /// What the list is, such as `scene.shapes`.
    pub name: &'static str,
    /// The indices of the quads of four numbers that are colours.
    pub colours: &'static [usize],
    /// Each item's numbers, in order.
    pub items: Vec<Vec<f32>>,
}

/// A frame's instance data, list by list, in the order the renderer draws
/// them.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameRecord {
    /// The camera: x, y, and zoom.
    pub camera: [f32; 3],
    /// The background colour.
    pub background: [f32; 4],
    /// The lists.
    pub lists: Vec<RecordList>,
}

/// The numbers of each instance in `items`.
fn numbers<T: Pod>(items: &[T]) -> Vec<Vec<f32>> {
    items
        .iter()
        .map(|item| bytemuck::cast_slice::<T, f32>(std::slice::from_ref(item)).to_vec())
        .collect()
}

/// A rounded box (`kudelma_ui::paint::Shape`): its rect, then its fill and
/// border colours, then its radius and border width, then its soft edge.
const SHAPE: &[usize] = &[1, 2];
/// A cable: its ends, then its colour, then its width and dash.
const CABLE: &[usize] = &[1];
/// A knob's arc: its circle, its angles, then its colour.
const ARC: &[usize] = &[2];
/// A trace's piece: its ends, then its colour, its clip, and its width.
const SEGMENT: &[usize] = &[1];

impl CanvasFrame {
    /// The frame as plain data: the scene's shapes and cables, the bar
    /// ranges it draws, the controls' arcs, shapes, lines, and the
    /// shapes over them, the step grids' cells, the traces'
    /// segments and fills, the overlay's shapes and cables, and the dot
    /// grid. Nothing is uploaded.
    pub fn record(&self) -> FrameRecord {
        let geometry = &self.geometry;
        let mut lists = vec![
            RecordList {
                name: "scene.cables",
                colours: CABLE,
                items: numbers(&geometry.cables),
            },
            RecordList {
                name: "scene.shapes",
                colours: SHAPE,
                items: numbers(&geometry.shapes),
            },
            RecordList {
                name: "scene.bars",
                colours: &[],
                items: self
                    .bars
                    .iter()
                    .map(|range| vec![range.start as f32, range.end as f32])
                    .collect(),
            },
        ];
        if let Some(controls) = &self.controls {
            lists.push(RecordList {
                name: "controls.arcs",
                colours: ARC,
                items: numbers(&controls.arcs),
            });
            lists.push(RecordList {
                name: "controls.shapes",
                colours: SHAPE,
                items: numbers(&controls.shapes),
            });
            lists.push(RecordList {
                name: "controls.lines",
                colours: SEGMENT,
                items: numbers(&controls.lines),
            });
            lists.push(RecordList {
                name: "controls.over",
                colours: SHAPE,
                items: numbers(&controls.over),
            });
        }
        if let Some(data) = &self.data {
            lists.push(RecordList {
                name: "data.shapes",
                colours: SHAPE,
                items: numbers(&data.shapes),
            });
            // Listed only with a ring grid in view.
            if !data.arcs.is_empty() {
                lists.push(RecordList {
                    name: "data.arcs",
                    colours: ARC,
                    items: numbers(&data.arcs),
                });
            }
            lists.push(RecordList {
                name: "data.lines",
                colours: SEGMENT,
                items: numbers(&data.lines),
            });
            lists.push(RecordList {
                name: "data.over",
                colours: SHAPE,
                items: numbers(&data.over),
            });
        }
        if let Some(traces) = &self.traces {
            lists.push(RecordList {
                name: "traces.segments",
                colours: SEGMENT,
                items: numbers(&traces.segments),
            });
            lists.push(RecordList {
                name: "traces.fills",
                colours: SHAPE,
                items: numbers(&traces.fills),
            });
        }
        lists.push(RecordList {
            name: "overlay.cables",
            colours: CABLE,
            items: numbers(&self.overlay.cables),
        });
        if !self.overlay.arcs.is_empty() {
            lists.push(RecordList {
                name: "overlay.arcs",
                colours: ARC,
                items: numbers(&self.overlay.arcs),
            });
        }
        lists.push(RecordList {
            name: "overlay.shapes",
            colours: SHAPE,
            items: numbers(&self.overlay.shapes),
        });
        lists.push(RecordList {
            name: "grid",
            colours: &[0],
            items: numbers(std::slice::from_ref(&self.grid)),
        });
        let background = self.background;
        FrameRecord {
            camera: [self.camera.origin.x, self.camera.origin.y, self.camera.zoom],
            background: [background.r, background.g, background.b, background.a],
            lists,
        }
    }
}

#[cfg(test)]
mod tests;
