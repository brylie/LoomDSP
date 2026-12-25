//! A curve's bend handle (panel-widgets.md, Curve, The bend handle): the
//! short bar on the middle of the section under the pointer says that the
//! line can be dragged up and down. The overlay draws it, so a moving
//! pointer builds no picture (rule 7).

use super::curve_input::CurveDrag;
use super::*;
use crate::curve_view::{BEND_REACH, CurveData, CurveLayout, CurveView};
use crate::face::handle::Outline;
use kudelma_ui::paint::Shape;

impl CanvasModel<'_> {
    /// The section of the curve `data` whose column holds `world`, if a
    /// bend changes it.
    pub(super) fn bend_section_at(layout: &CurveLayout, data: &CurveData, world: Point) -> Option<usize> {
        let x = layout.to_curve(world)[0];
        let after = data.points.partition_point(|p| p[0] <= x);
        let section = after.saturating_sub(1).min(data.points.len().checked_sub(2)?);
        data.bends_at(section).then_some(section)
    }

    /// Where `section`'s handle lies, in world units: on the line, half way
    /// across. `None` for a section that a bend does not change, and where
    /// a point's or a flag's target holds the place, so the handle would
    /// sit under a part that takes the press.
    pub(super) fn bend_handle_at(&self, layout: &CurveLayout, data: &CurveData, section: usize) -> Option<Point> {
        let centre = layout.to_world(data.bend_middle(section)?);
        self.point_or_flag_at(layout, data, centre).is_none().then_some(centre)
    }

    /// What the pointer at `world` finds on the curve at `widget`, now that
    /// `part` is under it: the part a press takes, and the section that
    /// shows its handle. A press within a handle's target takes its section. Over a
    /// point, a flag, or the expand mark no section does: a press there
    /// takes that part.
    pub(super) fn pointed_section(
        &self,
        module: u32,
        widget: usize,
        part: CurvePart,
        world: Point,
    ) -> (CurvePart, Option<usize>) {
        let Some((_, layout, data)) = self.curve_parts(module, widget) else {
            return (part, None);
        };
        match part {
            CurvePart::Segment(section) => (part, data.bends_at(section).then_some(section)),
            CurvePart::Space => {
                let section = Self::bend_section_at(&layout, data, world);
                let half = self.style.faces.handle.target * 0.5;
                let held = section.filter(|&section| {
                    self.bend_handle_at(&layout, data, section)
                        .is_some_and(|at| (at.x - world.x).abs() <= half && (at.y - world.y).abs() <= half)
                });
                (held.map_or(part, CurvePart::Segment), section)
            }
            CurvePart::Point(_) | CurvePart::Flag(_) | CurvePart::Expand => (part, None),
        }
    }

    /// How far a drag of one screen pixel up bends `section`: as far as
    /// keeps the line's middle under the pointer. The whole range takes at
    /// least a handle's target on screen, so on a low section, where a few
    /// pixels would run through all of it, the line moves less than the
    /// pointer. 0 for a section that a bend does not change.
    pub(super) fn bend_per_pixel(&self, layout: &CurveLayout, data: &CurveData, section: usize, zoom: f32) -> f32 {
        if !data.bends_at(section) {
            return 0.0;
        }
        let tall = (data.points[section + 1][1] - data.points[section][1]).abs() * layout.area().height;
        let whole = (2.0 * BEND_REACH * tall * zoom).max(self.style.faces.handle.target);
        2.0 / whole
    }

    /// The one bend handle, at the Full step: on the section being dragged
    /// or grabbed, or else the one under the pointer, or else the selected
    /// one. It glows, as every handle does, while a drag holds it and where
    /// a press would take it.
    pub(super) fn bend_marks(&self, state: &CanvasInput, overlay: &mut Overlay) {
        let selected = state
            .focus
            .control()
            .zip(state.focus.curve_part())
            .filter(|((module, _), _)| self.selection.contains(module))
            .and_then(|((module, widget), focus)| match focus.part {
                CurvePart::Segment(section) => Some(((module, widget, section), focus.grab)),
                _ => None,
            });
        let grabbed = selected.filter(|&(_, grab)| grab).map(|(at, _)| at);
        let selected = selected.map(|(at, _)| at);
        let live = match &state.interaction {
            Interaction::Idle => match state.hover {
                Some(Hit::Curve {
                    module,
                    widget,
                    section: Some(section),
                    ..
                }) => Some((module, widget, section)),
                _ => None,
            },
            Interaction::Curve {
                module,
                widget,
                drag: CurveDrag::Bend { segment, .. },
                ..
            } => Some((*module, *widget, *segment)),
            _ => None,
        };
        // One handle at a time keeps a curve calm.
        let Some((module, widget, section)) = grabbed.or(live).or(selected) else {
            return;
        };
        if self.steps(state).of(module) != Detail::Full {
            return;
        }
        let taken = live == Some((module, widget, section))
            && match (&state.interaction, state.hover) {
                (Interaction::Curve { .. }, _) => true,
                (_, Some(Hit::Curve { part, .. })) => matches!(part, CurvePart::Segment(_)),
                _ => false,
            };
        let Some((_, layout, data)) = self.curve_parts(module, widget) else {
            return;
        };
        if let Some(centre) = self.bend_handle_at(&layout, data, section) {
            let bar = self.bend_outline(centre);
            overlay.shapes.extend(bar.mark(self.style.surfaces.well, self.style));
            if taken {
                overlay.shapes.push(bar.glow(self.style));
            }
        }
    }

    /// The marks of the points at both ends of `section`, where the curve
    /// draws its points.
    pub(super) fn section_ends(
        &self,
        view: &CurveView,
        layout: &CurveLayout,
        data: &CurveData,
        section: usize,
    ) -> Vec<Shape> {
        if !layout.shows_points(data, self.style) {
            return Vec::new();
        }
        let ends = data.points.iter().enumerate().skip(section).take(2);
        ends.flat_map(|(point, &at)| view.point_mark(data, point, layout.to_world(at), self.style))
            .collect()
    }

    /// The handle at `centre`: a contour face's level bar, since it too
    /// moves only up and down.
    fn bend_outline(&self, centre: Point) -> Outline {
        let radius = self.style.canvas.controls.handle_radius;
        Outline::centred(centre, self.style.faces.handle.bar, radius)
    }

    /// The hover text's value line over an end that is pinned: "Pinned at 0.
    /// Unpin from the menu."
    pub(super) fn pinned_words(&self, state: &CanvasInput, module: u32, widget: usize) -> Option<String> {
        let Some(Hit::Curve {
            module: on,
            widget: at,
            part: CurvePart::Point(point),
            ..
        }) = state.hover
        else {
            return None;
        };
        let data = self
            .curve_parts(module, widget)
            .filter(|_| (on, at) == (module, widget))?
            .2;
        data.pinned_words(point)
    }

    /// The hover text's value line over a marker's flag: "Loop end marker.
    /// Drag sideways to another point."
    pub(super) fn marker_words(&self, state: &CanvasInput, module: u32, widget: usize) -> Option<String> {
        let Some(Hit::Curve {
            module: on,
            widget: at,
            part: CurvePart::Flag(flag),
            ..
        }) = state.hover
        else {
            return None;
        };
        let data = self
            .curve_parts(module, widget)
            .filter(|_| (on, at) == (module, widget))?
            .2;
        let label = &data.flags.get(flag)?.label;
        Some(format!("{label} marker. Drag sideways to another point."))
    }

    /// The hover text's value line over a section that a bend changes, on
    /// its line or its handle: "Bend 0.35. Drag up or down. Double-click
    /// for a straight line."
    pub(super) fn bend_words(&self, state: &CanvasInput, module: u32, widget: usize) -> Option<String> {
        let Some(Hit::Curve {
            module: on,
            widget: at,
            part: CurvePart::Segment(_),
            section: Some(section),
        }) = state.hover
        else {
            return None;
        };
        if (on, at) != (module, widget) {
            return None;
        }
        let bend = self.curve_parts(module, widget)?.2.bends.get(section)?;
        // No "-0.00" for a bend that rounds to straight.
        let bend = if bend.abs() < 0.005 { 0.0 } else { *bend };
        Some(format!(
            "Bend {bend:.2}. Drag up or down. Double-click for a straight line."
        ))
    }
}

#[cfg(test)]
mod tests;
