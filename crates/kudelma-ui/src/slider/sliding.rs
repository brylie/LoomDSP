//! A slider's lasting state, between events: the drag from its press to
//! its release, the last press for a double-click, and the open group of
//! keys or of a screen reader's steps. The runtime keeps one `Sliding`
//! for every slider (`Pointer::slide`), as only one is dragged or keyed
//! at a time.

use super::{Drag, Slider, position_at, thumb_centre, travel, unit};
use kudelma_ui_core::{Point, Rect, UiId};
use std::time::{Duration, Instant};

/// How long after its last key a group of keys on a slider closes, and how
/// close a key must come to the last to join it (panels.md, Keyboard
/// without a mouse).
pub(crate) const KEY_GROUP: Duration = Duration::from_millis(500);

/// How soon a second press must follow the first to be a double-click, as
/// on tiles (`kudelma-canvas`, `input.rs`).
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// How far a second press may land from the first and still be a
/// double-click, in logical pixels, as on tiles.
const DOUBLE_CLICK_SLOP: f32 = 4.0;

/// How much finer a drag with Shift held is (panels.md, Interaction).
const FINE_DRAG: f32 = 0.1;

/// How far the pointer must move from a press on a number box before the
/// press is a drag, in logical pixels: a press let go inside it is a still
/// click, which opens the box for typing (panel-widgets.md, Typing a value).
pub(crate) const STILL_SLOP: f32 = 4.0;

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

/// What a press takes hold of: everything a drag needs from the control
/// pressed, a slider's track or a number box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Grip {
    /// The position the control shows at the press.
    pub(crate) position: f32,
    /// The position a double-click resets it to, if it has a default.
    pub(crate) reset: Option<f32>,
    /// How a drag moves it.
    pub(crate) drag: Drag,
    /// How many logical pixels the pointer moves for the whole travel.
    pub(crate) length: f32,
    /// The drag runs up and down, up for more, as on a number box; a
    /// slider's runs left to right.
    pub(crate) vertical: bool,
    /// Where the press puts it before it drags, if it jumps there: a press
    /// on a slider's track off the thumb.
    pub(crate) jump: Option<f32>,
    /// The drag starts only once the pointer moves [`STILL_SLOP`] from the
    /// press; a press let go before that is a still click.
    pub(crate) waits: bool,
}

impl Grip {
    /// `position` as a drag leaves it: on its step, if it has one, and
    /// from 0 to 1.
    fn snapped(&self, position: f32) -> f32 {
        match self.drag {
            Drag::Step(step) if step > 0.0 => unit((position / step).round() * step),
            _ => unit(position),
        }
    }

    /// How far along its drag `point` is, in pixels: right on a slider, up
    /// on a number box.
    fn along(&self, point: Point) -> f32 {
        if self.vertical { -point.y } else { point.x }
    }
}

/// A drag on a slider or a number box, from its press to its release.
#[derive(Debug, Clone, PartialEq)]
struct Dragging {
    /// The control.
    id: UiId,
    /// What the press took hold of.
    grip: Grip,
    /// Where the press went down.
    origin: Point,
    /// The drag has started: at the press, or once the pointer moved
    /// [`STILL_SLOP`] when the grip waits.
    started: bool,
    /// Where the pointer was along the drag when it last changed speed: at
    /// the start, or at the last move before Shift went down or up.
    anchor_at: f32,
    /// The position then, before any snapping to a step.
    anchor: f32,
    /// Shift was held then, so the drag is ten times finer.
    fine: bool,
    /// Where the pointer was along the drag at the last move.
    last_at: f32,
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
    /// A number box clicked still, and when it opens for typing: at once,
    /// or once a double-click can no longer come, for a box that resets on
    /// one.
    still: Option<(UiId, Option<Instant>)>,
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
    /// `slider` in `bounds`, with `shift` held or not: a press on its
    /// track jumps there first unless it is on the thumb (see
    /// [`Sliding::grab`]).
    pub(crate) fn press(
        &mut self,
        id: &UiId,
        slider: Slider,
        bounds: Rect,
        point: Point,
        shift: bool,
        now: Option<Instant>,
    ) -> Vec<Slid> {
        let thumb = slider.look.thumb;
        let from = slider.position();
        let on_thumb = thumb_centre(bounds, thumb, from).distance(point) <= thumb / 2.0;
        let grip = Grip {
            position: from,
            reset: slider.reset_to(),
            drag: slider.drag,
            length: travel(bounds, thumb).1,
            vertical: false,
            jump: (!on_thumb).then(|| position_at(bounds, thumb, point.x)),
            waits: false,
        };
        self.grab(id, grip, point, shift, now)
    }

    /// A left press at `point`, at `now`, on the control `id`, taking hold
    /// of `grip`, with `shift` held or not. A second press soon after the
    /// first, close to it, resets the control to its default; any other
    /// press starts a drag, at once or, when the grip waits, once the
    /// pointer moves. With no moment known (`now` is `None`), a press is
    /// never half of a double-click. Closes any open group of keys first.
    /// Returns what to report.
    pub(crate) fn grab(&mut self, id: &UiId, grip: Grip, point: Point, shift: bool, now: Option<Instant>) -> Vec<Slid> {
        let mut out = self.close_keys();
        let double = now.is_some_and(|now| {
            self.last_press.as_ref().is_some_and(|(last, at, from)| {
                last == id
                    && now.saturating_duration_since(*at) < DOUBLE_CLICK
                    && from.distance(point) < DOUBLE_CLICK_SLOP
            })
        });
        if double && let Some(reset) = grip.reset {
            self.last_press = None;
            self.dragging = None;
            // The first press's still click opens nothing: the double-click
            // resets and leaves no field open.
            self.still = None;
            out.push((id.clone(), grip.position, SlidePhase::Start));
            out.push((id.clone(), reset, SlidePhase::Move));
            out.push((id.clone(), reset, SlidePhase::End));
            return out;
        }
        self.last_press = now.map(|now| (id.clone(), now, point));
        let from = grip.position;
        let raw = grip.jump.unwrap_or(from);
        let at = grip.snapped(raw);
        let started = !grip.waits;
        if started {
            out.push((id.clone(), from, SlidePhase::Start));
            if at != from {
                out.push((id.clone(), at, SlidePhase::Move));
            }
        }
        let along = grip.along(point);
        self.dragging = Some(Dragging {
            id: id.clone(),
            grip,
            origin: point,
            started,
            anchor_at: along,
            anchor: raw,
            fine: shift,
            last_at: along,
            raw,
            position: at,
        });
        out
    }

    /// The pointer moved to `point` with `shift` held or not, during a
    /// drag: the position moves with it, ten times finer with Shift, from
    /// where Shift last went down or up, which was after the last move. A
    /// drag that waits starts here, once the pointer is [`STILL_SLOP`] from
    /// the press, from where the pointer is then. Returns what to report:
    /// nothing with no drag, or when the position did not change.
    pub(crate) fn moved(&mut self, point: Point, shift: bool) -> Vec<Slid> {
        let Some(drag) = self.dragging.as_mut() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let along = drag.grip.along(point);
        if !drag.started {
            if drag.origin.distance(point) < STILL_SLOP {
                return out;
            }
            drag.started = true;
            drag.anchor_at = along;
            drag.last_at = along;
            drag.fine = shift;
            out.push((drag.id.clone(), drag.position, SlidePhase::Start));
        }
        if shift != drag.fine {
            drag.anchor_at = drag.last_at;
            drag.anchor = drag.raw;
            drag.fine = shift;
        }
        let length = drag.grip.length;
        if length <= 0.0 {
            return out;
        }
        let speed = if drag.fine { FINE_DRAG } else { 1.0 };
        drag.last_at = along;
        // Unclamped, so a drag past an end and back comes back with the
        // pointer, not before it.
        drag.raw = drag.anchor + (along - drag.anchor_at) / length * speed;
        let to = drag.grip.snapped(drag.raw);
        if to != drag.position {
            drag.position = to;
            out.push((drag.id.clone(), to, SlidePhase::Move));
        }
        out
    }

    /// The left button came up: the drag ends where it is. Returns its End,
    /// or nothing with no drag.
    pub(crate) fn released(&mut self) -> Option<Slid> {
        let drag = self.dragging.take()?;
        if !drag.started {
            // A still click on a number box: it opens for typing, at once,
            // or once a second press can no longer make it a double-click.
            let due = match (drag.grip.reset, &self.last_press) {
                (Some(_), Some((_, at, _))) => Some(*at + DOUBLE_CLICK),
                _ => None,
            };
            self.still = Some((drag.id, due));
            return None;
        }
        Some((drag.id, drag.position, SlidePhase::End))
    }

    /// The number box clicked still whose time to open for typing has come
    /// at `now`, if one has: its click is no longer half of a double-click.
    /// With no moment known, it opens at once.
    pub(crate) fn take_still(&mut self, now: Option<Instant>) -> Option<UiId> {
        let due = match (&self.still, now) {
            (Some((_, None)), _) | (Some(_), None) => true,
            (Some((_, Some(at))), Some(now)) => now >= *at,
            (None, _) => false,
        };
        if due { self.still.take().map(|(id, _)| id) } else { None }
    }

    /// Forgets a still click whose box no longer has the focus `focus`:
    /// Escape, Tab, or a press elsewhere moved it, and a field opening
    /// later would take the focus back.
    pub(crate) fn forget_still_unless(&mut self, focus: Option<&UiId>) {
        if self.still.as_ref().is_some_and(|(still, _)| Some(still) != focus) {
            self.still = None;
        }
    }

    /// Forgets a still click on `id` that has not opened yet: a key on the
    /// box acts instead.
    pub(crate) fn forget_still(&mut self, id: &UiId) {
        if self.still.as_ref().is_some_and(|(still, _)| still == id) {
            self.still = None;
        }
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
        let keys = self.keys.as_ref().map(|run| run.last + KEY_GROUP);
        let still = self.still.as_ref().and_then(|(_, due)| *due);
        keys.into_iter().chain(still).min()
    }
}
