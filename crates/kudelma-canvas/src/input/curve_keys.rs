//! A curve's keys (panel-widgets.md, Curve, Keyboard), as the WAI-ARIA
//! APG's composite widgets give them: Enter goes inside and selects the
//! first point, one point or segment is selected at a time, and Tab leaves.
//! Left and Right move along the curve, point then segment, and stop at its
//! ends. Space or Enter grabs the selected part; then the arrows move a
//! point, or Up and Down bend a segment, and Enter or Escape lets go. The
//! plus key adds a point in the middle of the selected segment, and Delete
//! removes the selected point. The canvas sends the same [`CurveEdit`] a
//! press sends; the app edits the curve and owns the undo step.

use super::focus::CurveFocus;
use super::panel_input::KeyPress;
use super::*;
use crate::curve_view::CurveData;
use event::CurveEdit;

/// What the status line says on a selected point (panel-widgets.md, Curve,
/// Keyboard).
pub const POINT_KEYS_HINT: &str =
    "Space or Enter grabs. Left and Right move along the curve. C turns it smooth or into a corner. Delete removes.";
/// What the status line says on a selected segment.
pub const SEGMENT_KEYS_HINT: &str = "Space or Enter grabs. Left and Right move along the curve. Plus adds a point.";
/// What the status line says while a point is grabbed.
pub const POINT_GRAB_HINT: &str = "The arrows move it. Page Up and Page Down by 10%. Enter or Escape lets go.";
/// What the status line says while a segment is grabbed.
pub const SEGMENT_GRAB_HINT: &str = "Up and Down bend it. Enter or Escape lets go.";

/// What the status line says while a jump or a flat segment is grabbed.
pub const SEGMENT_FLAT_HINT: &str = "Only a sloping line bends. Enter or Escape lets go.";

/// What the status line says while a segment with a smooth end is grabbed.
pub const SEGMENT_SMOOTH_HINT: &str = "A smooth point shapes this line. Enter or Escape lets go.";

/// What the status line says on a selected end that is pinned.
pub const POINT_PINNED_HINT: &str =
    "The end is pinned. Left and Right move along the curve. Alt+Enter opens the menu that unpins it.";

/// What an arrow moves a grabbed point: 1% of the curve.
pub const CURVE_POINT_STEP: f32 = 0.01;
/// What Page Up and Page Down move a grabbed point: 10%.
const POINT_PAGE: f32 = 0.1;
/// What an arrow bends a grabbed segment: 0.05 of the bend's range from -1
/// to 1.
pub const CURVE_BEND_STEP: f32 = 0.05;
/// How much finer an arrow is with Shift (ADR-0055: Shift is 10 times
/// finer on every control).
const FINE: f32 = 0.1;

/// The part after `part` along a curve of `points` points, going right or
/// left: a point, then the segment after it. `None` past either end.
pub(crate) fn next_part(part: CurvePart, points: usize, right: bool) -> Option<CurvePart> {
    // Point i is place 2i and segment i is place 2i + 1.
    let place = match part {
        CurvePart::Point(i) => 2 * i,
        CurvePart::Segment(i) => 2 * i + 1,
        CurvePart::Flag(_) | CurvePart::Space | CurvePart::Expand => return None,
    };
    let last = (2 * points).checked_sub(2)?;
    let next = if right {
        (place < last).then_some(place + 1)?
    } else {
        place.checked_sub(1)?
    };
    Some(if next % 2 == 0 {
        CurvePart::Point(next / 2)
    } else {
        CurvePart::Segment(next / 2)
    })
}

/// The edit `key`, an arrow or a Page key, makes to the grabbed `part` of
/// the curve `data`, in steps times `fine`. A point moves every way. A
/// segment bends with Up and Down; Left, Right, and the Page keys do nothing
/// to it, nor does any to a segment whose bend would not show or to a pinned
/// end.
fn grabbed_edit(data: &CurveData, part: CurvePart, key: &Key, fine: f32) -> Option<CurveEdit> {
    let sign = if matches!(key, Key::Up | Key::Right | Key::PageUp) {
        1.0
    } else {
        -1.0
    };
    let page = matches!(key, Key::PageUp | Key::PageDown);
    let across = matches!(key, Key::Left | Key::Right);
    match part {
        CurvePart::Point(point) if !data.is_pinned(point) => data.points.get(point).map(|&[x, y]| {
            let by = sign * if page { POINT_PAGE } else { CURVE_POINT_STEP * fine };
            let to = if across {
                [x + by, y]
            } else {
                [x, (y + by).clamp(0.0, 1.0)]
            };
            CurveEdit::Move { point, to }
        }),
        CurvePart::Segment(segment) if !across && !page && data.bends_at(segment) => {
            data.bends.get(segment).map(|&bend| CurveEdit::Bend {
                segment,
                bend: (bend + sign * CURVE_BEND_STEP * fine).clamp(-1.0, 1.0),
            })
        }
        _ => None,
    }
}

impl CanvasModel<'_> {
    /// Ctrl+Enter (Cmd+Return on a Mac) on a focused curve or step grid:
    /// asks the app to open its larger view (panel-widgets.md, Larger
    /// view). True if it was that key. The focused widget wins over the
    /// tile's own Ctrl+Enter, which opens a sub-patch. A larger view opens
    /// nothing, and a repeat sends nothing again.
    pub(super) fn open_larger_key(&self, state: &CanvasInput, press: KeyPress<'_>, out: &mut Reaction) -> bool {
        let KeyPress {
            key, modifiers, repeat, ..
        } = press;
        if *key != Key::Enter || !modifiers.shortcut() || modifiers.alt || modifiers.shift || self.larger {
            return false;
        }
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        let opens = self
            .scene
            .module(module)
            .and_then(|tile| tile.panel.widgets.get(widget))
            .is_some_and(|view| {
                !view.hidden && matches!(view.kind, WidgetViewKind::Curve(_) | WidgetViewKind::Grid(_))
            });
        if opens && !repeat {
            self.emit(out, CanvasEvent::OpenLarger { module, widget });
        }
        opens
    }

    /// A key on a focused curve. True if the curve used it.
    ///
    /// Outside, Enter goes inside, and the arrows are taken and do
    /// nothing, so they never move the tile. Inside, the curve takes the
    /// keys it acts on, and Tab leaves and goes on to the panel's Tab.
    /// Escape lets go of a grab, then leaves. Alt and the command keys go
    /// on, except Ctrl+Left and Ctrl+Right (Cmd on a Mac), which do what
    /// Home and End do, and Ctrl+Up and Ctrl+Down, which do what Page Up
    /// and Page Down do, for a keyboard with none of those keys.
    pub(super) fn curve_keys(
        &self,
        state: &mut CanvasInput,
        press: KeyPress<'_>,
        now: Instant,
        out: &mut Reaction,
    ) -> bool {
        let KeyPress {
            key, modifiers, repeat, ..
        } = press;
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        let Some((_, _, data)) = self.curve_parts(module, widget) else {
            return false;
        };
        let points = data.points.len();
        let command = modifiers.shortcut();
        if modifiers.alt || points < 2 {
            return false;
        }
        let Some(focus) = state.focus.curve_part() else {
            return match *key {
                Key::Enter if !command => {
                    if !repeat {
                        state.focus.set(module, widget, true);
                        state.focus.set_curve_part(Some(CurveFocus {
                            part: CurvePart::Point(0),
                            grab: false,
                        }));
                    }
                    true
                }
                // An arrow on the curve never moves the tile.
                Key::Up | Key::Down | Key::Left | Key::Right if !command => true,
                _ => false,
            };
        };
        let edit = |out: &mut Reaction, edit: CurveEdit| {
            self.emit(
                out,
                CanvasEvent::CurveEdit {
                    module,
                    widget,
                    edit,
                    moving: false,
                },
            );
        };
        let select = |state: &mut CanvasInput, out: &mut Reaction, part: Option<CurvePart>| {
            if let Some(part) = part.filter(|&part| part != focus.part) {
                // Edits on two parts are two undo steps.
                self.end_edit_group(out, true);
                state.focus.set_curve_part(Some(CurveFocus { part, grab: false }));
            }
        };
        // The compact keyboard's Home, End, and Page keys (Cmd on a Mac).
        let key = match *key {
            Key::Left if command => &Key::Home,
            Key::Right if command => &Key::End,
            Key::Up if command => &Key::PageUp,
            Key::Down if command => &Key::PageDown,
            _ if command => return false,
            _ => key,
        };
        let fine = if modifiers.shift { FINE } else { 1.0 };
        match *key {
            Key::Tab => {
                // A grab's arrow steps end as the keys leave.
                self.end_edit_group(out, true);
                state.focus.set_curve_part(None);
                false
            }
            Key::Escape => {
                self.end_edit_group(out, true);
                state
                    .focus
                    .set_curve_part(focus.grab.then_some(CurveFocus { grab: false, ..focus }));
                true
            }
            named @ (Key::Up | Key::Down | Key::Left | Key::Right | Key::PageUp | Key::PageDown) if focus.grab => {
                if let Some(next) = grabbed_edit(data, focus.part, &named, fine) {
                    self.arrow_step(now, out);
                    edit(out, next);
                }
                true
            }
            named @ (Key::Left | Key::Right) => {
                select(state, out, next_part(focus.part, points, named == Key::Right));
                true
            }
            // Up and Down outside a grab are taken, so they never move the
            // tile.
            Key::Up | Key::Down | Key::PageUp | Key::PageDown => true,
            named @ (Key::Home | Key::End) => {
                if !focus.grab {
                    let part = if named == Key::Home { 0 } else { points - 1 };
                    select(state, out, Some(CurvePart::Point(part)));
                }
                true
            }
            // A pinned end has nothing to grab. The move it would start is
            // sent, and the app says why nothing changes.
            Key::Space | Key::Enter if matches!(focus.part, CurvePart::Point(point) if data.is_pinned(point)) => {
                if let (false, CurvePart::Point(point)) = (repeat, focus.part)
                    && let Some(&to) = data.points.get(point)
                {
                    self.end_edit_group(out, true);
                    edit(out, CurveEdit::Move { point, to });
                }
                true
            }
            Key::Space | Key::Enter => {
                // Once per press: the repeats are taken and do nothing.
                if !repeat {
                    self.end_edit_group(out, true);
                    let grab = !focus.grab || *key == Key::Space;
                    state.focus.set_curve_part(Some(CurveFocus { grab, ..focus }));
                }
                true
            }
            Key::Delete | Key::Backspace => {
                if let (false, CurvePart::Point(point)) = (repeat, focus.part) {
                    self.end_edit_group(out, true);
                    edit(out, CurveEdit::Remove { point });
                }
                true
            }
            Key::Character('c' | 'C') => {
                // A point that is always a corner sends it too: the app then
                // says why nothing changes.
                if let (false, CurvePart::Point(point)) = (repeat, focus.part) {
                    self.end_edit_group(out, true);
                    let smooth = !data.is_smooth(point);
                    edit(out, CurveEdit::Smooth { point, smooth });
                }
                true
            }
            Key::Character('+' | '=') => {
                if let (false, CurvePart::Segment(segment)) = (repeat, focus.part)
                    && let (Some(from), Some(to)) = (data.points.get(segment), data.points.get(segment + 1))
                {
                    self.end_edit_group(out, true);
                    edit(
                        out,
                        CurveEdit::Add {
                            x: (from[0] + to[0]) * 0.5,
                        },
                    );
                }
                true
            }
            _ => false,
        }
    }

    /// The mark on the selected part of a curve, in `part_focus_ring`: a
    /// ring round a point's dot, or the segment's line drawn over, wider
    /// than the curve's. Twice as wide during a grab, so a grab shows by
    /// width, not colour, as a step grid's cell does. `px` is one screen
    /// pixel in world units. Empty before the curve has data.
    pub(super) fn curve_part_mark(&self, module: u32, widget: usize, focus: CurveFocus, px: f32) -> Vec<Shape> {
        let Some((view, layout, data)) = self.curve_parts(module, widget) else {
            return Vec::new();
        };
        let p = self.style;
        let controls = &p.canvas.controls;
        let width = p.canvas.part_focus_ring_width * px * if focus.grab { 2.0 } else { 1.0 };
        let colour = p.canvas.part_focus_ring;
        match focus.part {
            CurvePart::Point(point) => {
                let Some(&at) = data.points.get(point) else {
                    return Vec::new();
                };
                let centre = layout.to_world(at);
                // The outline stands half a dot outside the dot, so the
                // dot still shows whole inside it: an edge round it, never
                // a recolour.
                let half = controls.curve_point + width;
                let rect = Rect::new(
                    Point::new(centre.x - half, centre.y - half),
                    Size::new(half * 2.0, half * 2.0),
                );
                // Square or round, as the point's own mark is.
                let radius = if data.is_smooth(point) { half } else { 0.0 };
                vec![super::overlay::marks::ring(rect, radius, width, colour)]
            }
            CurvePart::Segment(segment) => {
                let across = controls.curve_line + width * 2.0;
                // A band behind the segment, then the segment drawn again
                // over it in its own colour, so selection is an edge round
                // the line and never makes it read as the live position.
                let pieces = || data.section_line(segment).windows(2);
                let stroke = |piece: &[[f32; 2]], width, colour| {
                    super::overlay::marks::stroke(layout.to_world(piece[0]), layout.to_world(piece[1]), width, colour)
                };
                let band = pieces().map(|piece| stroke(piece, across, colour));
                let line = pieces().map(|piece| stroke(piece, controls.curve_line, view.line_colour(p)));
                // Its points stay whole over it, as the picture has them.
                band.chain(line)
                    .chain(self.section_ends(view, &layout, data, segment))
                    .collect()
            }
            CurvePart::Flag(_) | CurvePart::Space | CurvePart::Expand => Vec::new(),
        }
    }

    /// What the status line says for the selected part, inside a curve:
    /// what its keys do, or how a grab changes it. `None` outside a curve.
    pub(super) fn focused_curve_hint(&self, state: &CanvasInput) -> Option<&'static str> {
        let focus = state.focus.curve_part()?;
        let (module, widget) = state.focus.control()?;
        let data = self.curve_parts(module, widget).map(|(_, _, data)| data);
        Some(match (focus.part, focus.grab) {
            (CurvePart::Segment(segment), true) if data.is_some_and(|data| data.is_shaped(segment)) => {
                SEGMENT_SMOOTH_HINT
            }
            (CurvePart::Segment(segment), true) if data.is_some_and(|data| !data.bends_at(segment)) => {
                SEGMENT_FLAT_HINT
            }
            (CurvePart::Point(point), _) if data.is_some_and(|data| data.is_pinned(point)) => POINT_PINNED_HINT,
            (CurvePart::Point(_), false) => POINT_KEYS_HINT,
            (CurvePart::Point(_), true) => POINT_GRAB_HINT,
            (CurvePart::Segment(_), false) => SEGMENT_KEYS_HINT,
            (CurvePart::Segment(_), true) => SEGMENT_GRAB_HINT,
            (CurvePart::Flag(_) | CurvePart::Space | CurvePart::Expand, _) => return None,
        })
    }
}

#[cfg(test)]
mod tests;
