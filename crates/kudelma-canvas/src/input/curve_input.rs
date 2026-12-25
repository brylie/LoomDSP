//! A curve takes the pointer (panel-widgets.md, Curve, Pointer): a drag on
//! a point moves it, a drag on a segment bends it (`curve_bend.rs`), Shift makes either ten
//! times finer, Ctrl (Cmd) snaps a point to the grid, a click on empty
//! space adds a point there, and a double-click removes a point or
//! straightens a segment. A drag on empty space moves the tile. The canvas
//! sends what the pointer did, in the curve's own places; the app keeps the
//! curve's limits and owns the undo step.

use super::*;
use crate::curve_view::{CurveData, CurveLayout};
use crate::scene::WidgetViewKind;
use event::CurveEdit;

/// The part of a curve under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CurvePart {
    /// A point, from the left, counted from 0.
    Point(usize),
    /// The segment from point `i` to point `i + 1`.
    Segment(usize),
    /// A marker's flag, counted in the curve's flags. A pointer moves it;
    /// the keys never select it.
    Flag(usize),
    /// The curve's box, off its points and its line.
    Space,
    /// The expand mark under the box, which opens the larger view.
    Expand,
}

/// What a drag on a curve does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum CurveDrag {
    /// Moves a point. `at` is where the drag has taken it, before its
    /// limits and the snap: a drag back past a limit comes back at once.
    Point {
        /// The point.
        point: usize,
        /// Where the drag has taken it, `[x, y]`.
        at: [f32; 2],
    },
    /// Bends a segment. `bend` is where the drag has taken it, unheld.
    Bend {
        /// The segment.
        segment: usize,
        /// Its bend.
        bend: f32,
    },
    /// Moves a marker's flag to the point nearest across. `x` is where
    /// the drag has taken it, and `point` where the marker is now.
    Flag {
        /// The flag, counted in the curve's flags.
        flag: usize,
        /// Where the drag has taken it across, from 0 to 1.
        x: f32,
        /// The point the marker is on.
        point: usize,
    },
    /// Does nothing more: a double-click's second press, or one on a pinned
    /// end.
    Done,
}

/// The last click on a curve, so a second press can be a double-click.
#[derive(Debug, Clone, Copy)]
pub(super) struct CurveClick {
    /// When the press was.
    pub at: Instant,
    /// The tile the curve is on.
    pub module: u32,
    /// The curve's widget index.
    pub widget: usize,
    /// What the press was on.
    pub part: CurvePart,
    /// Where the press was, on screen.
    pub screen: Point,
}

impl CanvasModel<'_> {
    /// The curve at widget `widget` of tile `module`: its layout and what
    /// it shows. `None` before the app has given its data.
    pub(super) fn curve_parts(
        &self,
        module: u32,
        widget: usize,
    ) -> Option<(&crate::CurveView, CurveLayout, &CurveData)> {
        let tile = self.scene.module(module)?;
        let WidgetViewKind::Curve(view) = &tile.panel.widgets.get(widget)?.kind else {
            return None;
        };
        let rect = tile.widget_bounds(widget)?;
        let data = self.data?.curve(module, widget)?;
        Some((view, CurveLayout::new(rect, self.style), data))
    }

    /// What the pointer at `world` finds on a curve of tile `module`, where
    /// the tile draws its controls: its points and line are edited, and a
    /// press on its empty space adds a point or moves the tile. The bend
    /// handles show at the Full step only, so only there do they take a
    /// press.
    pub(super) fn curve_hit(&self, state: &CanvasInput, module: u32, world: Point) -> Option<Hit> {
        let step = self.steps(state).of(module);
        if step == Detail::HeaderAndJacks {
            return None;
        }
        let (widget, part) = self.curve_at(module, world)?;
        let (part, section) = if step == Detail::Full {
            self.pointed_section(module, widget, part, world)
        } else {
            (part, None)
        };
        Some(Hit::Curve {
            module,
            widget,
            part,
            section,
        })
    }

    /// The curve at `world` on tile `module`, and the part of it there: the
    /// nearest point whose target holds `world`, else the segment whose
    /// line passes within its target, else the box's empty space.
    pub(super) fn curve_at(&self, module: u32, world: Point) -> Option<(usize, CurvePart)> {
        let tile = self.scene.module(module)?;
        tile.panel.widgets.iter().enumerate().find_map(|(index, widget)| {
            if widget.hidden || !matches!(widget.kind, WidgetViewKind::Curve(_)) {
                return None;
            }
            let (view, layout, data) = self.curve_parts(module, index)?;
            let target = self.style.canvas.controls.curve_expand_target;
            if view.expands && !self.larger && layout.expand_target(target).is_some_and(|rect| rect.contains(world)) {
                return Some((index, CurvePart::Expand));
            }
            if !layout.plot().contains(world) {
                return None;
            }
            Some((index, self.curve_part(&layout, data, world)))
        })
    }

    /// The point or the marker's flag of the curve `data`, laid out at
    /// `layout`, that takes a press at `world`: each takes one within a
    /// target square round its centre, and where two targets meet the
    /// nearer centre wins.
    pub(super) fn point_or_flag_at(&self, layout: &CurveLayout, data: &CurveData, world: Point) -> Option<CurvePart> {
        let half = self.style.canvas.controls.curve_point_target * 0.5;
        let mut best: Option<(CurvePart, f32)> = None;
        let points = data
            .points
            .iter()
            .enumerate()
            .map(|(index, &at)| (CurvePart::Point(index), layout.to_world(at)));
        let flags = crate::curve_view::flag_places(data, layout, self.style)
            .into_iter()
            .map(|place| (CurvePart::Flag(place.index), place.flag.center()));
        for (part, centre) in points.chain(flags) {
            if (centre.x - world.x).abs() <= half && (centre.y - world.y).abs() <= half {
                let distance = centre.distance(world);
                if best.is_none_or(|(_, nearest)| distance < nearest) {
                    best = Some((part, distance));
                }
            }
        }
        best.map(|(part, _)| part)
    }

    /// The part of the curve `data`, laid out at `layout`, at `world`: a
    /// point or a flag, else a segment by its line, else empty space.
    fn curve_part(&self, layout: &CurveLayout, data: &CurveData, world: Point) -> CurvePart {
        let controls = &self.style.canvas.controls;
        if let Some(part) = self.point_or_flag_at(layout, data, world) {
            return part;
        }
        let near = data.line.windows(2).find_map(|pair| {
            let (from, to) = (layout.to_world(pair[0]), layout.to_world(pair[1]));
            (distance_to_piece(world, from, to) <= controls.curve_line_target)
                .then_some((pair[0][0] + pair[1][0]) * 0.5)
        });
        match near {
            // The segment is the one whose points hold the piece's middle.
            Some(x) => {
                let after = data.points.partition_point(|p| p[0] <= x);
                CurvePart::Segment(after.saturating_sub(1).min(data.points.len().saturating_sub(2)))
            }
            None => CurvePart::Space,
        }
    }

    /// How many points the curve at `widget` has: 0 before the app has
    /// given its data.
    pub(super) fn curve_points(&self, module: u32, widget: usize) -> usize {
        self.curve_parts(module, widget)
            .map_or(0, |(_, _, data)| data.points.len())
    }

    /// A press on a curve. It selects the tile. On a point or a segment the
    /// curve's drag starts, and a second press of a double-click removes
    /// the point or straightens the segment. On empty space the tile's
    /// move starts, and a click there adds a point at its release: the
    /// second press of that double-click adds nothing more.
    pub(super) fn press_curve(
        &self,
        state: &mut CanvasInput,
        (module, widget, part): (u32, usize, CurvePart),
        screen: Point,
        now: Instant,
        out: &mut Reaction,
    ) {
        self.select_for_edit(module, out);
        // The curve takes the keyboard focus, so the keys act on what the
        // press selects next.
        state.focus.set(module, widget, false);
        let click = state.last_curve_click.take().filter(|click| {
            (click.module, click.widget) == (module, widget)
                && now.saturating_duration_since(click.at) < DOUBLE_CLICK
                && click.screen.distance(screen) <= DOUBLE_CLICK_SLOP
        });
        let world = state.camera.to_world(screen);
        // The second press of a double-click on empty space finds the
        // point its first click added: it adds one point, as a click does.
        if part == CurvePart::Expand {
            // The mark opens the larger view on release, as a button does;
            // a drag from it moves the tile.
            self.begin(
                state,
                Interaction::Moving {
                    ids: vec![module],
                    start: world,
                    applied: Vector::ZERO,
                    click: Some(ChoiceClick::OpenLarger(module, widget)),
                },
                out,
            );
            return;
        }
        let added_first = click.is_some_and(|click| click.part == CurvePart::Space);
        if part == CurvePart::Space || added_first {
            let add = (part == CurvePart::Space && !added_first)
                .then(|| self.curve_parts(module, widget))
                .flatten()
                .map(|(_, layout, _)| ChoiceClick::CurveAdd(module, widget, layout.to_curve(world)[0]));
            self.begin(
                state,
                Interaction::Moving {
                    ids: vec![module],
                    start: world,
                    applied: Vector::ZERO,
                    click: add,
                },
                out,
            );
            if added_first {
                // A third press starts afresh.
                state.last_curve_click = None;
            }
            return;
        }
        let Some((_, _, data)) = self.curve_parts(module, widget) else {
            return;
        };
        // A flag is the pointer's alone: the keys stay where they were.
        if !matches!(part, CurvePart::Flag(_)) {
            state
                .focus
                .set_curve_part(Some(focus::CurveFocus { part, grab: false }));
        }
        let again = click.is_some_and(|click| click.part == part);
        let mut pressed = false;
        let drag = match part {
            CurvePart::Point(point) if again => {
                self.emit(out, CanvasEvent::CurvePress { module, widget });
                self.emit(
                    out,
                    CanvasEvent::CurveEdit {
                        module,
                        widget,
                        edit: CurveEdit::Remove { point },
                        moving: false,
                    },
                );
                pressed = true;
                CurveDrag::Done
            }
            CurvePart::Segment(segment) if again => {
                self.emit(out, CanvasEvent::CurvePress { module, widget });
                self.emit(
                    out,
                    CanvasEvent::CurveEdit {
                        module,
                        widget,
                        edit: CurveEdit::Bend { segment, bend: 0.0 },
                        moving: false,
                    },
                );
                pressed = true;
                CurveDrag::Done
            }
            // A pinned end is selected and does not move.
            CurvePart::Point(point) if data.is_pinned(point) => CurveDrag::Done,
            CurvePart::Point(point) => match data.points.get(point) {
                Some(&at) => CurveDrag::Point { point, at },
                None => return,
            },
            CurvePart::Segment(segment) => CurveDrag::Bend {
                segment,
                bend: data.bends.get(segment).copied().unwrap_or(0.0),
            },
            CurvePart::Flag(flag) => {
                let Some(point) = data.flags.get(flag).map(|flag| flag.point) else {
                    return;
                };
                CurveDrag::Flag {
                    flag,
                    x: data.points.get(point).map_or(0.0, |at| at[0]),
                    point,
                }
            }
            CurvePart::Space | CurvePart::Expand => return,
        };
        state.interaction = Interaction::Curve {
            module,
            widget,
            part,
            start: screen,
            last: screen,
            moved: false,
            pressed,
            drag,
        };
    }

    /// The pointer moved to `screen` while a curve's press is held. Past
    /// the click slop, the drag moves its point or bends its segment by the
    /// pointer's movement, ten times finer with Shift; Ctrl (Cmd) snaps a
    /// point to the curve's grid. The first move that edits starts the
    /// curve's gesture, so a click alone makes no undo step.
    pub(super) fn drag_curve(&self, state: &mut CanvasInput, screen: Point, out: &mut Reaction) {
        let fine = if state.modifiers.shift { 0.1 } else { 1.0 };
        let snap = state.modifiers.shortcut();
        let zoom = state.camera.zoom;
        let Interaction::Curve {
            module,
            widget,
            start,
            last,
            moved,
            pressed,
            drag,
            ..
        } = &mut state.interaction
        else {
            return;
        };
        let (module, widget) = (*module, *widget);
        if !*moved && start.distance(screen) <= CLICK_SLOP {
            return;
        }
        *moved = true;
        let delta = Vector::new(screen.x - last.x, screen.y - last.y);
        *last = screen;
        let Some((view, layout, data)) = self.curve_parts(module, widget) else {
            return;
        };
        let area = layout.area();
        let edit = match drag {
            CurveDrag::Point { point, at } => {
                // A screen pixel is 1 / zoom world units, and the area is
                // the curve's unit square.
                let across = if area.width > 0.0 {
                    delta.x / zoom / area.width
                } else {
                    0.0
                };
                let up = if area.height > 0.0 {
                    -delta.y / zoom / area.height
                } else {
                    0.0
                };
                at[0] += across * fine;
                at[1] += up * fine;
                // Held where the point can go, between its neighbours and
                // inside the curve, so a drag back moves it at once.
                let (low, high) = neighbours(&data.points, *point);
                at[0] = at[0].clamp(low, high);
                at[1] = at[1].clamp(0.0, 1.0);
                let to = if snap { snapped(*at, view.snap) } else { *at };
                CurveEdit::Move { point: *point, to }
            }
            CurveDrag::Bend { segment, bend } => {
                // The line's middle stays under the pointer. A jump and a
                // flat section have no bend to show, so none is changed.
                let gain = self.bend_per_pixel(&layout, data, *segment, zoom);
                if gain == 0.0 {
                    return;
                }
                *bend += -delta.y * gain * fine;
                CurveEdit::Bend {
                    segment: *segment,
                    bend: bend.clamp(-1.0, 1.0),
                }
            }
            CurveDrag::Flag { flag, x, point } => {
                if area.width > 0.0 {
                    *x = (*x + delta.x / zoom / area.width * fine).clamp(0.0, 1.0);
                }
                // The point nearest across; at two points at one x, the first.
                let nearest = data
                    .points
                    .iter()
                    .enumerate()
                    .min_by(|a, b| (a.1[0] - *x).abs().total_cmp(&(b.1[0] - *x).abs()))
                    .map(|(index, _)| index);
                let (Some(nearest), Some(marker)) = (nearest, data.flags.get(*flag).map(|flag| flag.marker)) else {
                    return;
                };
                if nearest == *point {
                    return;
                }
                *point = nearest;
                CurveEdit::Mark { marker, point: nearest }
            }
            CurveDrag::Done => return,
        };
        // Held where the bend's limits are, so a drag back starts at once.
        if let CurveDrag::Bend { bend, .. } = drag {
            *bend = bend.clamp(-1.0, 1.0);
        }
        if !*pressed {
            *pressed = true;
            out.emit(CanvasEvent::CurvePress { module, widget });
        }
        out.emit(CanvasEvent::CurveEdit {
            module,
            widget,
            edit,
            moving: true,
        });
        out.redraw();
    }

    /// The press on a curve let go. A click is kept, so a second press on
    /// the same part is a double-click, and a gesture that edited ends.
    pub(super) fn release_curve(&self, state: &mut CanvasInput, curve: Interaction, now: Instant, out: &mut Reaction) {
        let Interaction::Curve {
            module,
            widget,
            part,
            start,
            moved,
            pressed,
            drag,
            ..
        } = curve
        else {
            return;
        };
        if !moved && drag != CurveDrag::Done {
            state.last_curve_click = Some(CurveClick {
                at: now,
                module,
                widget,
                part,
                screen: start,
            });
        }
        if pressed {
            self.emit(out, CanvasEvent::CurveRelease { module, widget });
        }
    }

    /// A click on a curve's empty space at `x` let go: a point is added
    /// there, as one undo step, and the click is kept, so the second press
    /// of a double-click adds nothing more.
    pub(super) fn click_curve_space(
        &self,
        state: &mut CanvasInput,
        (module, widget, x): (u32, usize, f32),
        screen: Option<Point>,
        now: Instant,
        out: &mut Reaction,
    ) {
        self.emit(out, CanvasEvent::CurvePress { module, widget });
        self.emit(
            out,
            CanvasEvent::CurveEdit {
                module,
                widget,
                edit: CurveEdit::Add { x },
                moving: false,
            },
        );
        self.emit(out, CanvasEvent::CurveRelease { module, widget });
        state.last_curve_click = screen.map(|screen| CurveClick {
            at: now,
            module,
            widget,
            part: CurvePart::Space,
            screen,
        });
    }
}

/// `at` moved to the nearest place on a grid of `divisions` across and up.
fn snapped(at: [f32; 2], divisions: [u16; 2]) -> [f32; 2] {
    let [across, up] = divisions.map(|n| f32::from(n.max(1)));
    [(at[0] * across).round() / across, (at[1] * up).round() / up]
}

/// How far `point` is from the piece from `from` to `to`.
fn distance_to_piece(point: Point, from: Point, to: Point) -> f32 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((point.x - from.x) * dx + (point.y - from.y) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance(Point::new(from.x + dx * t, from.y + dy * t))
}

#[cfg(test)]
pub(super) mod tests;

/// How far across point `point` of `points` may go: from its left
/// neighbour to its right one. An end point stays where it is across.
fn neighbours(points: &[[f32; 2]], point: usize) -> (f32, f32) {
    let own = points.get(point).map_or(0.0, |p| p[0]);
    if point == 0 || point + 1 >= points.len() {
        return (own, own);
    }
    (points[point - 1][0], points[point + 1][0])
}
