//! What an expose drag shows (panels.md, Expose by drag; visual-system.md,
//! Selection and focus): a ghost of the dragged control at the pointer,
//! and a solid outline round the place a drop would take in the pane.
//!
//! The place is worked out with the same code the drop uses, so the outline
//! is always where the drop lands. It is worked out again only when the
//! pointer asks for another corner, so two moves inside one cell give the
//! same outline. Both marks are drawn by the window's frame, above every
//! panel, the outline after the ghost so the ghost never hides it. Nothing
//! in them animates: the ghost is at the pointer, and the outline moves in
//! whole units.

use super::{ExposeDrag, Wanted, asked};
use crate::App;
use kudelma_canvas::GRID;
use kudelma_patch::arrange::PanelPart;
use kudelma_patch::panel::Area;
use kudelma_ui::paint::{Align, IconRun, Painter, Quad, TextRun, VectorIcon, Vertical};
use kudelma_ui_core::{Color, Cursor, Point, Rect, Size, TextStyle, Weight};

/// What an expose drag shows, in panel units, worked out as the pointer
/// moves.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shown {
    /// The ghost's size.
    size: (i64, i64),
    /// What the ghost says: the names of what is dragged.
    label: String,
    /// The corner the pointer asks for, before it is moved inside the
    /// panel, or `None` off the pane. A move that asks for the same corner
    /// keeps `place`.
    asked: Option<(i64, i64)>,
    /// The place a drop takes, or `None` where nothing fits or the pointer
    /// is off the pane.
    place: Option<Area>,
    /// True when the place is that of an item exposed already, whose
    /// outline sits outside it.
    already: bool,
}

/// The marks of an expose drag, in the window's logical pixels, as the
/// frame draws them. Empty while no drag that can land goes on.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct DropMarks {
    /// The ghost at the pointer.
    pub(crate) ghost: Option<Ghost>,
    /// The outline of the place a drop takes.
    pub(crate) place: Option<Place>,
}

/// The ghost of a dragged control: its box at its size at the pane's zoom,
/// with its centre at the pointer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ghost {
    /// Its box.
    pub(crate) rect: Rect,
    /// Its label.
    pub(crate) label: String,
    /// The label's size: a control's label at the pane's zoom.
    pub(crate) text: f32,
}

/// The outline of the place a drop takes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Place {
    /// The place's box.
    pub(crate) rect: Rect,
    /// The pane's bounds, which nothing of the outline crosses.
    pub(crate) clip: Rect,
}

impl App {
    /// Works out again what the drag shows, after it began or moved.
    pub(crate) fn show_drop(&mut self) {
        let Some(drag) = self.session.pane.expose.as_ref() else {
            return;
        };
        let shown = if self.lands(drag) { self.shown(drag) } else { None };
        if let Some(drag) = self.session.pane.expose.as_mut() {
            drag.shown = shown;
        }
    }

    /// What `drag` shows now. A control that cannot be exposed shows
    /// nothing: the drag said why as it began.
    fn shown(&self, drag: &ExposeDrag) -> Option<Shown> {
        let cell = drag.at.and_then(|at| self.pane_cell(at));
        match self.wanted_from(drag.module, &drag.source) {
            Wanted::Cannot(_) => None,
            Wanted::Already(names) => self.shown_exposed(&names, cell.is_some()),
            Wanted::Expose { level, member, items } => {
                let same = |old: &&Shown| old.asked == cell.map(|cell| asked(cell, old.size));
                if let Some(old) = drag.shown.as_ref().filter(same) {
                    return Some(old.clone());
                }
                let label = (items.iter().map(|(_, label)| label.as_str()))
                    .collect::<Vec<_>>()
                    .join(" and ");
                let exposed = self.exposed(level, member, items).ok()?;
                let size = (exposed.block.w, exposed.block.h);
                let place = cell.and_then(|cell| self.landing(exposed, cell).ok());
                Some(Shown {
                    size,
                    label,
                    asked: cell.map(|cell| asked(cell, size)),
                    place: place.map(|landing| landing.place),
                    already: false,
                })
            }
        }
    }

    /// What a drag of items exposed already shows: a ghost of the first
    /// one's widget, and, while the pointer is `over` the pane, the outline
    /// round that widget, where a drop puts the focus.
    fn shown_exposed(&self, names: &[String], over: bool) -> Option<Shown> {
        let name = names.first()?;
        let graph = self.session.controller.graph();
        let arranging = self.session.hierarchy.arranging(graph, &self.session.level)?;
        let part = PanelPart::Widget(name.clone());
        let area = arranging.panel().area_of(&part, arranging.items())?;
        Some(Shown {
            size: (area.w, area.h),
            label: name.clone(),
            asked: None,
            place: over.then_some(area),
            already: true,
        })
    }

    /// The marks of the expose drag in the window, as the frame draws them:
    /// none unless a drop of it can land.
    pub(crate) fn drop_marks(&self) -> DropMarks {
        let drag = self.session.pane.expose.as_ref().filter(|drag| self.lands(drag));
        let (Some(drag), Some(view), Some(tile)) = (drag, self.window_now.pane.as_ref(), self.session.pane.tile())
        else {
            return DropMarks::default();
        };
        let Some(shown) = &drag.shown else {
            return DropMarks::default();
        };
        let zoom = view.camera.zoom;
        let size = |w: i64, h: i64| Size::new(w as f32 * GRID * zoom, h as f32 * GRID * zoom);
        let ghost = drag.at.map(|at| {
            let size = size(shown.size.0, shown.size.1);
            Ghost {
                rect: Rect::new(Point::new(at.x - size.width / 2.0, at.y - size.height / 2.0), size),
                label: shown.label.clone(),
                text: crate::canvas::canvas_style().canvas.text.label * zoom,
            }
        });
        let place = shown.place.map(|area| {
            let origin = tile.panel_origin();
            let world = Point::new(origin.x + area.x as f32 * GRID, origin.y + area.y as f32 * GRID);
            let screen = view.camera.to_screen(world);
            let rect = Rect::new(
                Point::new(view.bounds.x + screen.x, view.bounds.y + screen.y),
                size(area.w, area.h),
            );
            // Round an item exposed already, the outline keeps off its
            // selected edge, whether it is selected or not.
            let edit = &crate::canvas::canvas_style().canvas.panel_edit;
            Place {
                rect: if shown.already {
                    rect.expand(edit.drop_clear)
                } else {
                    rect
                },
                clip: view.bounds,
            }
        });
        DropMarks { ghost, place }
    }

    /// The pointer over the pane while a drop there would place nothing:
    /// the not-allowed one. `None` elsewhere, where the canvas decides.
    pub(crate) fn expose_cursor(&self) -> Option<Cursor> {
        let drag = self.session.pane.expose.as_ref()?;
        let over = drag
            .at
            .zip(self.window_now.pane.as_ref())
            .is_some_and(|(at, view)| view.bounds.contains(at));
        let places = self.lands(drag) && drag.shown.as_ref().is_some_and(|shown| shown.place.is_some());
        (over && !places).then_some(Cursor::NotAllowed)
    }

    /// Runs `change`, an expose event, and asks for a frame when what the
    /// drag shows changed with it.
    pub(crate) fn drop_change(&mut self, change: impl FnOnce(&mut Self)) {
        let before = (self.drop_marks(), self.expose_cursor());
        change(self);
        if (self.drop_marks(), self.expose_cursor()) != before {
            self.effect(kudelma_ui::Effects::redraw());
        }
    }
}

/// Paints `marks` with `painter`: the ghost, then the outline over it, so
/// the ghost never hides the outline.
pub(crate) fn paint_drop(marks: &DropMarks, painter: &mut dyn Painter) {
    let style = crate::canvas::canvas_style();
    let edit = &style.canvas.panel_edit;
    let edge = style.surfaces.control_edge;
    if let Some(ghost) = &marks.ghost {
        let rect = ghost.rect;
        painter.quad(Quad::filled(rect, style.ghost_fill(), 0.0));
        let width = edit.outline;
        let bottom = rect.y + rect.height - width;
        let right = rect.x + rect.width - width;
        for (at, piece) in kudelma_canvas::outline_dashes(rect.width, edit.dash) {
            for y in [rect.y, bottom] {
                let dash = Rect::new(Point::new(rect.x + at, y), Size::new(piece, width));
                painter.quad(Quad::filled(dash, edge, 0.0));
            }
        }
        for (at, piece) in kudelma_canvas::outline_dashes(rect.height, edit.dash) {
            for x in [rect.x, right] {
                let dash = Rect::new(Point::new(x, rect.y + at), Size::new(width, piece));
                painter.quad(Quad::filled(dash, edge, 0.0));
            }
        }
        painter.text(&TextRun {
            text: &ghost.label,
            anchor: Point::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0),
            bounds: rect.size(),
            align: Align::Center,
            vertical: Vertical::Center,
            style: TextStyle {
                size: ghost.text,
                line_height: style.type_scale.line_height,
                weight: Weight::Regular,
            },
            wrap: false,
            colour: style.surfaces.text,
            clip: rect,
        });
    }
    if let Some(place) = &marks.place {
        painter.begin_layer(place.clip);
        let outline = Quad {
            relief: Default::default(),
            rect: place.rect,
            fill: Color::TRANSPARENT,
            border: edge,
            border_width: edit.drop,
            radius: 0.0,
            angle: 0.0,
        };
        // Its ring first: a line in the panel's fill under the outline,
        // half of it showing on each side, so whatever is under the
        // outline never touches it.
        let half = edit.drop_ring / 2.0;
        painter.quad(Quad {
            relief: Default::default(),
            rect: place.rect.expand(half),
            border: style.surfaces.tile,
            border_width: edit.drop + edit.drop_ring,
            ..outline
        });
        painter.quad(outline);
        let (stroke, fill) = style.icons.drop_arrow;
        let side = edit.drop_arrow;
        let arrow = IconRun {
            icon: VectorIcon { stroke, fill },
            grid: kudelma_style::Icons::GRID,
            rect: Rect::new(
                Point::new(place.rect.x - side, place.rect.y - side),
                Size::new(side, side),
            ),
            stroke: style.icons.stroke,
            colour: edge,
            clip: place.clip,
        };
        // Its ring first: the arrow's shape in the panel's fill with a line
        // on its edge, so the ghost's dashes never touch the arrow.
        painter.icon(&IconRun {
            icon: VectorIcon { stroke: fill, fill },
            stroke: edit.drop_ring,
            colour: style.surfaces.tile,
            ..arrow
        });
        painter.icon(&arrow);
        painter.end_layer();
    }
}
