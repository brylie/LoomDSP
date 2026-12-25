//! What a press on a curve does to its points (panel-widgets.md, Curve,
//! Pointer; undo.md, Gestures). The canvas reports the edit in the curve's
//! own places; this file keeps it inside the curve's limits, applies it to
//! the newest curve, and sends that through the same path a step grid's
//! pattern takes (`grid_edits.rs`), so a drag reaches the engine once a
//! frame, a busy engine holds the step open, and Escape puts the curve back.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel and data specs (ADR-0080)"
)]

use crate::App;
use crate::data_widgets::point_kind;
use crate::edits::GridCell;
use kudelma_canvas::CurveEdit;
use kudelma_core::{Curve, CurvePoint, CurveSpec, DataKind, ModuleId, SlotData};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// What the status line and a screen reader say of a smooth point.
pub(crate) const SMOOTH_SAID: &str = "Smooth point.";
/// What the status line says when a point turns into a corner.
const CORNER_SAID: &str = "Corner.";
/// What the status line says when both ends are pinned, and when they are not
/// any more.
const PINNED_SAID: &str = "Ends pinned.";
/// See [`PINNED_SAID`].
const UNPINNED_SAID: &str = "Ends unpinned.";

/// The curve `edit` makes of `curve` in a slot with `spec`, or `None` when
/// it changes nothing. A point stays between its neighbours, an end point
/// moves only up and down, values stay from 0 to 1, and a bend stays from
/// -1 to 1, and changes only where it shows. A new point is smooth when one
/// beside it is. With wrap, a move of either end's value moves both. With odd
/// symmetry, an edit on the left half acts on its twin on the right, the
/// half the player edits, and the left half follows; the centre point
/// stays. A point holding a marker, and an end point, are never removed,
/// and a curve never has more than [`Curve::MAX_POINTS`] points. A marker
/// moves to any point. A pinned end does not move, and a pin puts both ends
/// where the slot pins them.
pub(crate) fn edited(curve: &Curve, spec: &CurveSpec, edit: &CurveEdit) -> Option<Curve> {
    let mut points = curve.points().to_vec();
    let mut markers = curve.markers().to_vec();
    let last = points.len() - 1;
    let mut pinned = curve.is_pinned(spec);
    let edit = if spec.odd {
        on_right_half(&points, edit)?
    } else {
        edit.clone()
    };
    match edit {
        CurveEdit::Move { point, to } => {
            if point > last || !to[0].is_finite() || !to[1].is_finite() {
                return None;
            }
            if pinned && (point == 0 || point == last) {
                return None;
            }
            let (low, high) = match point {
                0 => (0.0, 0.0),
                _ if point == last => (1.0, 1.0),
                _ => (points[point - 1].x, points[point + 1].x),
            };
            // With odd symmetry the right half never reaches past the
            // centre, which its twin holds.
            let low = if spec.odd && point > 0 && point < last {
                low.max(0.5)
            } else {
                low
            };
            let y = to[1].clamp(0.0, 1.0);
            points[point].x = to[0].clamp(low, high.max(low));
            points[point].y = y;
            if spec.wrap && point == last {
                points[0].y = y;
            }
        }
        CurveEdit::Bend { segment, bend } => {
            if segment >= last || !bend.is_finite() {
                return None;
            }
            // A jump and a flat section show no bend, so none is set out of
            // sight; one from an older patch can still be cleared. A smooth
            // end hides a bend and keeps it.
            let shaped = curve.is_smooth(segment) || curve.is_smooth(segment + 1);
            if shaped || (bend != 0.0 && !curve.bends_at(segment)) {
                return None;
            }
            points[segment].bend = bend.clamp(-1.0, 1.0);
        }
        CurveEdit::Add { x } => {
            if points.len() >= Curve::MAX_POINTS || !x.is_finite() {
                return None;
            }
            let x = x.clamp(0.0, 1.0);
            // A point already there takes the press; a new one would make
            // a jump the player did not draw.
            if points.iter().any(|point| point.x == x) {
                return None;
            }
            let at = points.partition_point(|point| point.x < x);
            let bend = points[at - 1].bend;
            let smooth = curve.is_smooth(at - 1) || curve.is_smooth(at);
            points.insert(
                at,
                CurvePoint {
                    x,
                    y: curve.value_at(x),
                    bend,
                    smooth,
                },
            );
            for (_, index) in &mut markers {
                if *index >= at {
                    *index += 1;
                }
            }
        }
        CurveEdit::Remove { point } => {
            if point == 0 || point >= last || markers.iter().any(|&(_, index)| index == point) {
                return None;
            }
            points.remove(point);
            for (_, index) in &mut markers {
                if *index > point {
                    *index -= 1;
                }
            }
        }
        CurveEdit::Smooth { point, smooth } => {
            if !curve.can_be_smooth(point, spec) {
                return None;
            }
            points[point].smooth = smooth;
            // The two ends of a curve that repeats are one point.
            if point == 0 || point == last {
                points[0].smooth = smooth;
                points[last].smooth = smooth;
            }
        }
        CurveEdit::Pin { pinned: pin } => {
            let [first, end] = spec.pins?;
            pinned = pin;
            if pin {
                points[0].y = first;
                points[last].y = end;
            }
        }
        // A marker moves to any point, and two markers may share one.
        CurveEdit::Mark { marker, point } => {
            let id = spec.markers.get(marker)?.id;
            if point > last {
                return None;
            }
            match markers.iter_mut().find(|(name, _)| name == id) {
                Some((_, index)) => *index = point,
                None => markers.push((id.to_owned(), point)),
            }
        }
    }
    // Ends the player drags to where the slot pins them stay unpinned.
    let next = Curve::of_points(points, markers).unpinned(!pinned).fit(spec);
    (next != *curve).then_some(next)
}

/// The edit `edit` on an odd curve of `points`, moved to the right half,
/// which the player edits: a point or segment on the left half becomes its
/// twin turned around the centre. `None` for an edit of the centre point,
/// or a new point at the centre, which the symmetry fixes.
fn on_right_half(points: &[CurvePoint], edit: &CurveEdit) -> Option<CurveEdit> {
    let last = points.len() - 1;
    Some(match *edit {
        CurveEdit::Move { point, to } => {
            let x = points.get(point)?.x;
            if x == 0.5 {
                return None;
            }
            if x < 0.5 {
                CurveEdit::Move {
                    point: last - point,
                    to: [1.0 - to[0], 1.0 - to[1]],
                }
            } else {
                edit.clone()
            }
        }
        CurveEdit::Bend { segment, bend } => {
            let end = points.get(segment + 1)?.x;
            if end <= 0.5 && segment < last {
                CurveEdit::Bend {
                    segment: last - 1 - segment,
                    bend: -bend,
                }
            } else {
                edit.clone()
            }
        }
        CurveEdit::Smooth { point, smooth } if points.get(point)?.x < 0.5 => CurveEdit::Smooth {
            point: last - point,
            smooth,
        },
        CurveEdit::Add { x: 0.5 } => return None,
        CurveEdit::Add { x } if x < 0.5 => CurveEdit::Add { x: 1.0 - x },
        CurveEdit::Remove { point } => {
            let x = points.get(point)?.x;
            if x == 0.5 {
                return None;
            }
            if x < 0.5 {
                CurveEdit::Remove { point: last - point }
            } else {
                edit.clone()
            }
        }
        // A marker names its point: the symmetry keeps the curve, not
        // where a marker sits.
        CurveEdit::Add { .. } | CurveEdit::Smooth { .. } | CurveEdit::Pin { .. } | CurveEdit::Mark { .. } => {
            edit.clone()
        }
    })
}

/// The words that say why a move of `point` did nothing, when it is an end of
/// `curve` that a slot with `spec` pins: "Pinned at 0. Unpin from the menu."
/// `None` for any other point (panel-widgets.md, Curve, Pinned ends).
fn pinned_said(curve: &Curve, spec: &CurveSpec, point: usize) -> Option<String> {
    let points = curve.points();
    let end = point == 0 || point + 1 == points.len();
    let at = points.get(point).filter(|_| end && curve.is_pinned(spec))?;
    Some(format!("Pinned at {}. Unpin from the menu.", at.y + 0.0))
}

/// The words that say why a remove of `point` did nothing, when the point
/// holds a marker of `curve` in a slot with `spec`, odd symmetry's twin
/// counted: "This point holds the Hold marker." `None` for any other
/// point (panel-widgets.md, Curve, Pointer).
pub(crate) fn kept_for_marker(curve: &Curve, spec: &CurveSpec, point: usize) -> Option<String> {
    let point = if spec.odd {
        match on_right_half(curve.points(), &CurveEdit::Remove { point })? {
            CurveEdit::Remove { point } => point,
            _ => return None,
        }
    } else {
        point
    };
    let (id, _) = curve.markers().iter().find(|&&(_, index)| index == point)?;
    let label = spec.marker(id).map_or(id.as_str(), |marker| marker.label);
    Some(format!("This point holds the {} marker.", label))
}

impl App {
    /// The module and curve slot the curve `widget` drawn on `tile` edits,
    /// with the slot's options: a slot's part, for a curve on a slot's
    /// tile.
    fn curve_slot(&self, tile: u32, widget: usize) -> Option<(ModuleId, usize, &'static CurveSpec)> {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let node = self.session.controller.graph().node(module)?;
        let d = node.descriptor;
        let slot = d
            .panel
            .widgets
            .get(widget)?
            .data_slot()
            .and_then(|name| d.data_index(name))?;
        match &d.data[slot].kind {
            DataKind::Curve(spec) => Some((module, slot, spec)),
            _ => None,
        }
    }

    /// The curve of `module`'s slot `slot` as its widget shows it: the
    /// newest one, or the slot's own, or the default it plays when it
    /// holds none.
    fn shown_curve(&self, module: ModuleId, slot: usize) -> Option<Arc<Curve>> {
        if let Some(newest) = self.session.grid.newest_curve(module, slot) {
            return Some(newest.clone());
        }
        let node = self.session.controller.graph().node(module)?;
        match node.data(slot) {
            Some(SlotData::Curve(curve)) => Some(curve.clone()),
            _ => match SlotData::played_default(&node.descriptor.data[slot]) {
                SlotData::Curve(curve) => Some(curve),
                _ => Some(Arc::new(Curve::straight())),
            },
        }
    }

    /// A press on the curve `widget` drawn on `tile`: its step starts.
    pub(crate) fn curve_press(&mut self, tile: u32, widget: usize) {
        let found = self.curve_slot(tile, widget).map(|(module, slot, _)| (module, slot));
        // A curve's press never joins the click before it: a double-click
        // makes one edit of its own (panel-widgets.md, Curve, Pointer).
        let cell = GridCell {
            tile,
            widget,
            lane: 0,
            step: 0,
        };
        self.press_slot(cell, false, found);
    }

    /// The context menu's items for point `point` of the curve at `widget`
    /// on `tile`: "Move Hold marker here" for each marker the slot declares
    /// that is not on the point already, in the order the slot declares
    /// them, each with its marker's index and the edit it sends
    /// (panel-widgets.md, Curve, Context menu).
    pub(crate) fn marker_items(&self, tile: u32, widget: usize, point: usize) -> Vec<(usize, String, crate::Message)> {
        let Some((module, slot, spec)) = self.curve_slot(tile, widget) else {
            return Vec::new();
        };
        let Some(curve) = self.shown_curve(module, slot) else {
            return Vec::new();
        };
        if point >= curve.points().len() {
            return Vec::new();
        }
        (spec.markers.iter().enumerate())
            .filter(|(_, marker)| curve.marker(marker.id) != Some(point))
            .map(|(index, marker)| {
                let message = crate::Message::Canvas(kudelma_canvas::CanvasEvent::CurveEdit {
                    module: tile,
                    widget,
                    edit: CurveEdit::Mark { marker: index, point },
                    moving: false,
                });
                (index, format!("Move {} marker here", marker.label), message)
            })
            .collect()
    }

    /// The context menu's Smooth item for point `point` of the curve at
    /// `widget` on `tile`: whether it is smooth now, and the edit that turns
    /// it, or why it is always a corner (panel-widgets.md, Curve, Smooth
    /// points).
    pub(crate) fn smooth_item(
        &self,
        tile: u32,
        widget: usize,
        point: usize,
    ) -> Option<(bool, Result<crate::Message, &'static str>)> {
        let (module, slot, spec) = self.curve_slot(tile, widget)?;
        let curve = self.shown_curve(module, slot)?;
        if point >= curve.points().len() {
            return None;
        }
        let smooth = curve.is_smooth(point);
        let turn = match point_kind(&curve, spec, point).always_corner() {
            Some(why) => Err(why),
            None => Ok(crate::Message::Canvas(kudelma_canvas::CanvasEvent::CurveEdit {
                module: tile,
                widget,
                edit: CurveEdit::Smooth { point, smooth: !smooth },
                moving: false,
            })),
        };
        Some((smooth, turn))
    }

    /// The context menu's item for the ends of the curve at `widget` on
    /// `tile`, when `point` is one of them and the slot pins them: "Unpin
    /// ends", or "Pin ends at 0", and the edit it sends (panel-widgets.md,
    /// Curve, Pinned ends).
    pub(crate) fn pin_item(&self, tile: u32, widget: usize, point: usize) -> Option<(String, crate::Message)> {
        let (module, slot, spec) = self.curve_slot(tile, widget)?;
        let curve = self.shown_curve(module, slot)?;
        let [first, end] = spec.pins?;
        if point != 0 && point + 1 != curve.points().len() {
            return None;
        }
        let pinned = curve.is_pinned(spec);
        let label = if pinned {
            "Unpin ends".to_owned()
        } else if first == end {
            format!("Pin ends at {first}")
        } else {
            format!("Pin ends at {first} and {end}")
        };
        let message = crate::Message::Canvas(kudelma_canvas::CanvasEvent::CurveEdit {
            module: tile,
            widget,
            edit: CurveEdit::Pin { pinned: !pinned },
            moving: false,
        });
        Some((label, message))
    }

    /// An edit of the curve `widget` drawn on `tile`. One made while the
    /// pointer moves is sent after the next frame; any other at once. An
    /// edit outside a press, as a menu item or a screen reader makes, is a
    /// step of its own.
    pub(crate) fn curve_edit(&mut self, tile: u32, widget: usize, edit: &CurveEdit, moving: bool) {
        let Some((module, slot, spec)) = self.curve_slot(tile, widget) else {
            return;
        };
        let bare = !self.session.edits.gesture_open();
        if bare {
            self.curve_press(tile, widget);
        }
        if let Some(curve) = self.shown_curve(module, slot) {
            match edited(&curve, spec, edit) {
                Some(next) => {
                    self.put_unsent(module, slot, SlotData::Curve(Arc::new(next)), moving);
                    // A marker moved by the menu or a screen reader says
                    // where it went; a flag's drag shows it.
                    if let CurveEdit::Mark { marker, .. } = *edit
                        && !moving
                        && let Some(marker) = spec.markers.get(marker)
                    {
                        self.alerts.announce(crate::canvas::access::marker_here(marker.label));
                    }
                    // The result stays on the line until the selection moves.
                    let hold = matches!(
                        edit,
                        CurveEdit::Mark { .. } | CurveEdit::Pin { .. } | CurveEdit::Smooth { .. }
                    );
                    if let CurveEdit::Pin { pinned } = *edit {
                        self.alerts.announce(if pinned { PINNED_SAID } else { UNPINNED_SAID });
                    }
                    if let CurveEdit::Smooth { smooth, .. } = *edit {
                        self.alerts.announce(if smooth { SMOOTH_SAID } else { CORNER_SAID });
                    }
                    if hold && !moving && self.a11y.curve.is_some() {
                        self.alerts.hold_result();
                    }
                }
                // A point the module reads is kept, and the status line says
                // why, so a press that does nothing is never silent.
                None => {
                    if let CurveEdit::Remove { point } = *edit
                        && let Some(why) = kept_for_marker(&curve, spec, point)
                    {
                        self.alerts.announce(why);
                    }
                    if let CurveEdit::Move { point, .. } = *edit
                        && !moving
                        && let Some(why) = pinned_said(&curve, spec, point)
                    {
                        self.alerts.announce(why);
                    }
                    if let CurveEdit::Smooth { point, .. } = *edit
                        && let Some(why) = point_kind(&curve, spec, point).always_corner()
                    {
                        self.alerts.announce(why);
                    }
                }
            }
        }
        if bare {
            self.grid_release(true, std::time::Duration::ZERO);
        }
    }
}
