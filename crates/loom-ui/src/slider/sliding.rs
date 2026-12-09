//! A slider's lasting state, between events: the drag from its press to
//! its release, the last press for a double-click, and the open group of
//! keys or of a screen reader's steps. The runtime keeps one `Sliding`
//! for every slider (`Pointer::slide`), as only one is dragged or keyed
//! at a time.

use super::{Slider, position_at, thumb_centre, travel};
use loom_ui_core::{Point, Rect, UiId};
use std::time::{Duration, Instant};

/// How long after its last key a group of keys on a slider closes, and how
/// close a key must come to the last to join it (panels.md, Keyboard
/// without a mouse).
pub(crate) const KEY_GROUP: Duration = Duration::from_millis(500);

/// How soon a second press must follow the first to be a double-click, as
/// on tiles (`loom-canvas`, `input.rs`).
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// How far a second press may land from the first and still be a
/// double-click, in logical pixels, as on tiles.
const DOUBLE_CLICK_SLOP: f32 = 4.0;

/// How much finer a drag with Shift held is (panels.md, Interaction).
const FINE_DRAG: f32 = 0.1;

/// Where a drag, a reset, or a key is in its gesture, as
/// [`App::slid`](crate::App::slid) reports it. Each report carries the
/// position the slider should show now: Start the one the gesture starts
/// from, Move each new one, End the last. The app opens one undo step at
/// Start and closes it at End.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlidePhase {
    /// A drag, a reset, or a group of keys began.
    Start,
    /// It moved.
    Move,
    /// It ended: the release, the end of a reset, or a group of keys
    /// closing.
    End,
}

/// One report for the app: the slider, its position, and the phase.
pub(crate) type Slid = (UiId, f32, SlidePhase);

/// A drag on a slider, from its press to its release.
#[derive(Debug, Clone, PartialEq)]
struct Dragging {
    /// The slider.
    id: UiId,
    /// The slider's bounds in the window when the press went down.
    bounds: Rect,
    /// The slider's settings when the press went down.
    slider: Slider,
    /// Where the pointer was, left to right, when the drag last changed
    /// speed: at the press, or at the last move before Shift went down or
    /// up.
    anchor_x: f32,
    /// The position then, before any snapping to a step.
    anchor: f32,
    /// Shift was held then, so the drag is ten times finer.
    fine: bool,
    /// Where the pointer was at the last move, left to right.
    last_x: f32,
    /// The position at the last move, before any snapping to a step.
    raw: f32,
    /// The position the drag last reported, snapped.
    position: f32,
}

/// How close a shown position must be to one the open group knows to be
/// that one: an app stores a report in its own units and shows it back,
/// which can change the last bits, far less than the finest key step.
const SAME_POSITION: f32 = 1e-5;

/// A group of keys on one slider, until it closes.
#[derive(Debug, Clone, PartialEq)]
struct KeyRun {
    /// The slider.
    id: UiId,
    /// When its last key came.
    last: Instant,
    /// The position its last key reported.
    position: f32,
    /// Every position the group can leave the slider showing while the app
    /// lays its reports out, one or more behind: where it showed at each
    /// key, and each position it reported.
    known: Vec<f32>,
    /// A screen reader's steps, not keys: the group stays open whatever
    /// has the focus, since a screen reader acts on a node without moving
    /// the focus there (section 7, rule 6).
    reader: bool,
}

/// The runtime's sliders' state: the drag held, the group of keys open,
/// and the last press, for a double-click.
#[derive(Debug, Default)]
pub(crate) struct Sliding {
    dragging: Option<Dragging>,
    keys: Option<KeyRun>,
    last_press: Option<(UiId, Instant, Point)>,
}

impl Sliding {
    /// True while a drag on a slider is held.
    pub(crate) fn drags(&self) -> bool {
        self.dragging.is_some()
    }

    /// The slider whose drag is held, if one is.
    pub(crate) fn dragged(&self) -> Option<&UiId> {
        self.dragging.as_ref().map(|drag| &drag.id)
    }

    /// A left press at `point`, at `now`, on the slider `id` with
    /// `slider` in `bounds`, with `shift` held or not. A second press soon
    /// after the first, close to it, resets the slider to its default; any
    /// other press starts a drag, jumping to the press first unless it is
    /// on the thumb. With no moment known (`now` is `None`), a press is
    /// never half of a double-click. Closes any open group of keys first.
    /// Returns what to report.
    pub(crate) fn press(
        &mut self,
        id: &UiId,
        slider: Slider,
        bounds: Rect,
        point: Point,
        shift: bool,
        now: Option<Instant>,
    ) -> Vec<Slid> {
        let mut out = self.close_keys();
        let double = now.is_some_and(|now| {
            self.last_press.as_ref().is_some_and(|(last, at, from)| {
                last == id
                    && now.saturating_duration_since(*at) < DOUBLE_CLICK
                    && from.distance(point) < DOUBLE_CLICK_SLOP
            })
        });
        if double && let Some(reset) = slider.reset_to() {
            self.last_press = None;
            self.dragging = None;
            out.push((id.clone(), slider.position(), SlidePhase::Start));
            out.push((id.clone(), reset, SlidePhase::Move));
            out.push((id.clone(), reset, SlidePhase::End));
            return out;
        }
        self.last_press = now.map(|now| (id.clone(), now, point));
        let from = slider.position();
        out.push((id.clone(), from, SlidePhase::Start));
        let thumb = slider.look.thumb;
        let on_thumb = thumb_centre(bounds, thumb, from).distance(point) <= thumb / 2.0;
        let raw = if on_thumb {
            from
        } else {
            position_at(bounds, thumb, point.x)
        };
        let at = slider.snapped(raw);
        if at != from {
            out.push((id.clone(), at, SlidePhase::Move));
        }
        self.dragging = Some(Dragging {
            id: id.clone(),
            bounds,
            slider,
            anchor_x: point.x,
            anchor: raw,
            fine: shift,
            last_x: point.x,
            raw,
            position: at,
        });
        out
    }

    /// The pointer moved to `point` with `shift` held or not, during a
    /// drag: the position moves with it, ten times finer with Shift, from
    /// where Shift last went down or up, which was after the last move.
    /// Returns what to report: nothing with no drag, or when the position
    /// did not change.
    pub(crate) fn moved(&mut self, point: Point, shift: bool) -> Option<Slid> {
        let drag = self.dragging.as_mut()?;
        if shift != drag.fine {
            drag.anchor_x = drag.last_x;
            drag.anchor = drag.raw;
            drag.fine = shift;
        }
        let (_, length) = travel(drag.bounds, drag.slider.look.thumb);
        if length <= 0.0 {
            return None;
        }
        let speed = if drag.fine { FINE_DRAG } else { 1.0 };
        drag.last_x = point.x;
        // Unclamped, so a drag past an end and back comes back with the
        // pointer, not before it.
        drag.raw = drag.anchor + (point.x - drag.anchor_x) / length * speed;
        let to = drag.slider.snapped(drag.raw);
        if to == drag.position {
            return None;
        }
        drag.position = to;
        Some((drag.id.clone(), to, SlidePhase::Move))
    }

    /// The left button came up: the drag ends where it is. Returns its End,
    /// or nothing with no drag.
    pub(crate) fn released(&mut self) -> Option<Slid> {
        let drag = self.dragging.take()?;
        Some((drag.id, drag.position, SlidePhase::End))
    }

    /// A key moved the focused slider `id` from `from` to `to` at `now`.
    /// It joins the open group when that is this slider's group of keys and
    /// its last key came less than [`KEY_GROUP`] ago; otherwise the open
    /// group closes, a screen reader's steps on this slider too, and a new
    /// one starts, so a key and a screen reader's step are never one undo
    /// step. `shown` is the position the slider shows now. Returns what to
    /// report: nothing when the key moved nothing and no group is open for
    /// it.
    pub(crate) fn key(&mut self, id: &UiId, from: f32, to: f32, shown: f32, now: Instant) -> Vec<Slid> {
        let joins = self
            .keys
            .as_ref()
            .is_some_and(|run| !run.reader && &run.id == id && now.saturating_duration_since(run.last) < KEY_GROUP);
        let mut out = Vec::new();
        if joins {
            let run = self.keys.as_mut().expect("the group it joins");
            run.last = now;
            run.known.extend([shown, to]);
            run.position = to;
            // Whether this key moved the slider is from where it stepped,
            // which is the value the app set when it moved it meanwhile,
            // not the group's last report.
            if to != from {
                out.push((id.clone(), to, SlidePhase::Move));
            }
            return out;
        }
        out.extend(self.close_keys());
        if to == from {
            return out;
        }
        out.push((id.clone(), from, SlidePhase::Start));
        out.push((id.clone(), to, SlidePhase::Move));
        self.keys = Some(KeyRun {
            id: id.clone(),
            last: now,
            position: to,
            known: vec![shown, from, to],
            reader: false,
        });
        out
    }

    /// Where keys on the slider `id` step from: the position its open
    /// group last reported, which the app may not have laid out yet, or
    /// `shown`, the one it shows, with no group open for it. When the
    /// slider shows a position the group neither started from, showed, nor
    /// reported, the app moved it since, as a MIDI control does, and the
    /// next step goes on from there.
    pub(crate) fn key_base(&self, id: &UiId, shown: f32) -> f32 {
        self.keys.as_ref().filter(|run| &run.id == id).map_or(shown, |run| {
            let moved_by_app = !run.known.iter().any(|known| (known - shown).abs() <= SAME_POSITION);
            if moved_by_app { shown } else { run.position }
        })
    }

    /// One step of the slider `id` from `from` to `to`, as a screen
    /// reader's Increment or Decrement, at `now`. Steps on one slider each
    /// within 500 ms of the last join one group, as keys do; a group of keys,
    /// or a screen reader's steps on another slider, close first, so they are
    /// one undo step (section 7, rule 6): Start and Move for the first,
    /// Move for each after, and End when the group closes. Nothing when it
    /// did not move. `shown` is the position the slider shows now.
    pub(crate) fn step(&mut self, id: &UiId, from: f32, to: f32, shown: f32, now: Instant) -> Vec<Slid> {
        let joins = self
            .keys
            .as_ref()
            .is_some_and(|run| run.reader && &run.id == id && now.saturating_duration_since(run.last) < KEY_GROUP);
        if joins {
            let run = self.keys.as_mut().expect("the group it joins");
            run.last = now;
            run.known.extend([shown, to]);
            run.position = to;
            // As for a key: whether it moved is from where it stepped.
            if to == from {
                return Vec::new();
            }
            return vec![(id.clone(), to, SlidePhase::Move)];
        }
        let mut out = self.close_keys();
        if to == from {
            return out;
        }
        out.push((id.clone(), from, SlidePhase::Start));
        out.push((id.clone(), to, SlidePhase::Move));
        self.keys = Some(KeyRun {
            id: id.clone(),
            last: now,
            position: to,
            known: vec![shown, from, to],
            reader: true,
        });
        out
    }

    /// Closes the open group of keys: its End, or nothing.
    pub(crate) fn close_keys(&mut self) -> Vec<Slid> {
        self.keys
            .take()
            .map(|run| (run.id, run.position, SlidePhase::End))
            .into_iter()
            .collect()
    }

    /// Closes the open group of keys when its time is up at `now`, or, for
    /// keys, when `focus` is not its slider any more. A screen reader's
    /// group stays open whatever has the focus, since a screen reader acts
    /// on a node without moving the focus there (section 7, rule 30).
    pub(crate) fn close_keys_if(&mut self, now: Instant, focus: Option<&UiId>) -> Vec<Slid> {
        let over = self.keys.as_ref().is_some_and(|run| {
            now.saturating_duration_since(run.last) >= KEY_GROUP || (!run.reader && focus != Some(&run.id))
        });
        if over { self.close_keys() } else { Vec::new() }
    }

    /// When the open group of keys closes by itself, if one is open.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.keys.as_ref().map(|run| run.last + KEY_GROUP)
    }
}
