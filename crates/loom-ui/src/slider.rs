//! The runtime's slider (ui-layer.md, section 5, rule 16; section 6,
//! rule 10; section 7, rule 30).
//!
//! A slider shows a position from 0 to 1 along its travel. The position is
//! the control's travel, not the value it sets: the app maps one to the
//! other, and keeps the position, as it keeps a field's text. The slider
//! keeps no value of its own; the app's wins at the next layout.
//!
//! What moves it reaches the app as [`App::slid`](crate::App::slid), with
//! a [`SlidePhase`], on the next turn:
//!
//! - **A drag** is one Start, its Moves, and one End at the release. A
//!   press on the track jumps there, then drags. Shift while dragging is
//!   ten times finer, from where Shift went down.
//! - **A double-click** resets it to its default, as one Start, Move, and
//!   End.
//! - **Keys** follow the WAI-ARIA slider pattern. A key and a repeat within
//!   [`KEY_GROUP`] of the last join one group: Start and Move on its first
//!   key, Move on each after, and End when the group closes, 500 ms after
//!   its last key, when focus leaves, or on a pointer press.
//! - **A screen reader's Increment and Decrement** move it by its key step,
//!   each as one Start, Move, and End.
//!
//! The wheel never moves it (rule 16): scrolling over a control never
//! changes its value.

use crate::paint::{PanelStyle, Quad, TextPainter};
use crate::widget::Cx;
use loom_ui_core::{Color, Key, Modifiers, Point, Rect, Size, UiId};
use std::time::{Duration, Instant};

/// A slider's sizes, in logical pixels, which the host gives from its
/// style tokens, since the runtime holds no size of its own (rule 16).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderLook {
    /// The round thumb's size.
    pub thumb: f32,
    /// The element's height: what a pointer hits and the focus ring goes
    /// around. 24 px or more meets WCAG 2.2, SC 2.5.8 (target size,
    /// minimum) directly; the track and the thumb are drawn centred in it
    /// (Brylie's decision, 2026-11-27).
    pub target: f32,
    /// The track's thickness.
    pub track: f32,
    /// The ghost mark's size: a hollow ring where the value is heading.
    pub ghost: f32,
    /// The ghost mark's ring width.
    pub ghost_border: f32,
}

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

/// How a drag moves a slider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag {
    /// To any position.
    Continuous,
    /// To the nearest whole number of this step, from 0, as for a
    /// whole-number parameter.
    Step(f32),
}

/// Which part of a slider's track is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// From the minimum to the thumb.
    FromMin,
    /// From the middle to the thumb, for a range centred on 0, such as a
    /// modulation's depth.
    FromMiddle,
}

/// What a slider shows and how keys and a drag move it, for
/// [`Element::slider`](crate::Element::slider).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slider {
    position: f32,
    key_step: f32,
    fine_key_step: f32,
    page_step: f32,
    drag: Drag,
    default: Option<f32>,
    fill: Fill,
    ghost: Option<f32>,
    look: SliderLook,
}

impl Slider {
    /// A slider at `position`, from 0 to 1, clamped there. Its arrow keys
    /// move 1% of the travel, 0.1% with Shift, and Page Up and Page Down
    /// 10%, as on the tile knob for a continuous parameter (section 6,
    /// rule 10). A drag is continuous, and it has no default to reset to
    /// until [`Slider::default`] gives one. `look` gives its sizes.
    pub fn new(position: f32, look: SliderLook) -> Self {
        Self {
            position: unit(position),
            key_step: 0.01,
            fine_key_step: 0.001,
            page_step: 0.1,
            drag: Drag::Continuous,
            default: None,
            fill: Fill::FromMin,
            ghost: None,
            look,
        }
    }

    /// Its sizes.
    pub fn look(&self) -> SliderLook {
        self.look
    }

    /// How far an arrow key, and a screen reader's Increment and
    /// Decrement, move it, as a share of the travel: one value's share for
    /// a whole-number parameter.
    #[must_use]
    pub fn key_step(mut self, step: f32) -> Self {
        self.key_step = step.abs();
        self
    }

    /// How far an arrow key with Shift moves it, as a share of the travel.
    #[must_use]
    pub fn fine_key_step(mut self, step: f32) -> Self {
        self.fine_key_step = step.abs();
        self
    }

    /// How far Page Up and Page Down move it, as a share of the travel.
    #[must_use]
    pub fn page_step(mut self, step: f32) -> Self {
        self.page_step = step.abs();
        self
    }

    /// How a drag moves it.
    #[must_use]
    pub fn drag(mut self, drag: Drag) -> Self {
        self.drag = drag;
        self
    }

    /// The position a double-click resets it to, the default's place on
    /// the travel.
    #[must_use]
    pub fn default(mut self, position: f32) -> Self {
        self.default = Some(unit(position));
        self
    }

    /// Fills its track from the middle, for a range centred on 0.
    #[must_use]
    pub fn centred(mut self) -> Self {
        self.fill = Fill::FromMiddle;
        self
    }

    /// A ghost mark at `position`, from 0 to 1: a hollow ring where the
    /// thumb would be at that position, over the track (section 5, rule
    /// 16). It shows a waiting MIDI pickup's hardware (midi-learn.md,
    /// Seeing a waiting pickup). It takes no press, moves nothing, and
    /// adds nothing to the slider's node. `None` shows none.
    #[must_use]
    pub fn ghost(mut self, position: Option<f32>) -> Self {
        self.ghost = position.map(unit);
        self
    }

    /// Where its ghost mark is, if it has one.
    pub(crate) fn ghost_position(&self) -> Option<f32> {
        self.ghost
    }

    /// The position it shows, from 0 to 1.
    pub fn position(&self) -> f32 {
        self.position
    }

    /// Which part of its track is filled.
    pub(crate) fn fill(&self) -> Fill {
        self.fill
    }

    /// The position a double-click resets it to, if it has a default.
    pub(crate) fn reset_to(&self) -> Option<f32> {
        self.default
    }

    /// Where `key` with `modifiers` moves it from `from`, by the WAI-ARIA
    /// slider pattern (section 6, rule 10): Right and Up up by its key
    /// step, Left and Down down, both by the fine step with Shift; Home and
    /// End to the ends, Page Up and Page Down by the page step. `None` for
    /// a key it does not take, or with another modifier.
    pub(crate) fn after_key(&self, from: f32, key: Key, modifiers: Modifiers) -> Option<f32> {
        let shift_only = modifiers.shift && !(modifiers.control || modifiers.alt || modifiers.meta);
        let arrow = if modifiers.none() {
            self.key_step
        } else if shift_only {
            self.fine_key_step
        } else {
            return None;
        };
        let to = match key {
            Key::Right | Key::Up => from + arrow,
            Key::Left | Key::Down => from - arrow,
            Key::Home if modifiers.none() => 0.0,
            Key::End if modifiers.none() => 1.0,
            Key::PageUp if modifiers.none() => from + self.page_step,
            Key::PageDown if modifiers.none() => from - self.page_step,
            _ => return None,
        };
        Some(unit(to))
    }

    /// Where a screen reader's Increment (`up`) or Decrement moves it from
    /// `from`: one key step, as an arrow key does (section 7, rule 5).
    pub(crate) fn after_step(&self, from: f32, up: bool) -> f32 {
        unit(if up { from + self.key_step } else { from - self.key_step })
    }

    /// `position` as a drag leaves it: on its step, if it has one, and
    /// from 0 to 1.
    fn snapped(&self, position: f32) -> f32 {
        match self.drag {
            Drag::Step(step) if step > 0.0 => unit((position / step).round() * step),
            _ => unit(position),
        }
    }
}

/// `position` clamped from 0 to 1, with NaN as 0.
fn unit(position: f32) -> f32 {
    if position.is_nan() {
        0.0
    } else {
        position.clamp(0.0, 1.0)
    }
}

/// Where a thumb `thumb` across can go in `bounds`: the left end of its
/// centre's path, and the path's length. The thumb stays inside the bounds
/// at both ends.
pub(crate) fn travel(bounds: Rect, thumb: f32) -> (f32, f32) {
    let left = bounds.x + thumb / 2.0;
    (left, (bounds.width - thumb).max(0.0))
}

/// The centre of a thumb `thumb` across of a slider at `position` in
/// `bounds`.
pub(crate) fn thumb_centre(bounds: Rect, thumb: f32, position: f32) -> Point {
    let (left, length) = travel(bounds, thumb);
    Point::new(left + position * length, bounds.y + bounds.height / 2.0)
}

/// The position under `x` on a slider in `bounds` with a thumb `thumb`
/// across.
fn position_at(bounds: Rect, thumb: f32, x: f32) -> f32 {
    let (left, length) = travel(bounds, thumb);
    if length <= 0.0 {
        return 0.0;
    }
    unit((x - left) / length)
}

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

// The slider's parts in the runtime's widget list (`crate::widget`).

/// Paints a slider in `bounds`: its track across the middle, the part of
/// it filled from the minimum or the middle to the thumb, and the round
/// thumb at its position.
pub(crate) fn paint(slider: &Slider, bounds: Rect, painter: &mut dyn TextPainter, style: &PanelStyle) {
    let look = slider.look();
    let (thumb_size, track_size) = (look.thumb, look.track);
    let middle = bounds.y + bounds.height / 2.0;
    let (left, length) = travel(bounds, thumb_size);
    let track = |from: f32, to: f32| {
        Rect::new(
            Point::new(from.min(to), middle - track_size / 2.0),
            Size::new((to - from).abs(), track_size),
        )
    };
    // The track runs across the whole element, so it starts at the left
    // edge the rows around it share; only the thumb's travel is inset, so
    // the thumb stays inside at either end.
    painter.quad(Quad::filled(
        track(bounds.x, bounds.x + bounds.width),
        style.track,
        track_size / 2.0,
    ));
    let thumb = thumb_centre(bounds, thumb_size, slider.position());
    let start = match slider.fill() {
        Fill::FromMin => bounds.x,
        Fill::FromMiddle => left + length / 2.0,
    };
    painter.quad(Quad::filled(track(start, thumb.x), style.primary, track_size / 2.0));
    painter.quad(Quad::filled(
        Rect::new(
            Point::new(thumb.x - thumb_size / 2.0, thumb.y - thumb_size / 2.0),
            Size::new(thumb_size, thumb_size),
        ),
        style.primary,
        thumb_size / 2.0,
    ));
    // The ghost mark, over the thumb: a hollow ring in the text colour.
    if let Some(ghost) = slider.ghost_position() {
        let at = thumb_centre(bounds, thumb_size, ghost);
        let size = look.ghost;
        painter.quad(Quad {
            angle: 0.0,
            rect: Rect::new(Point::new(at.x - size / 2.0, at.y - size / 2.0), Size::new(size, size)),
            fill: Color::TRANSPARENT,
            border: style.text,
            border_width: look.ghost_border,
            radius: size / 2.0,
        });
    }
}

/// The WAI-ARIA slider pattern's keys on a focused slider (section 6, rule
/// 10): the arrows by its key step, or its fine step with Shift, Home and
/// End to the ends, and Page Up and Page Down by its page step. Each joins
/// a group of keys that closes 500 ms after its last. A key it takes at an
/// end moves nothing and is still taken. A key it does not take, such as
/// Space, goes on to the container around it. With no moment known it takes
/// nothing.
pub(crate) fn key(slider: &Slider, cx: &mut Cx<'_>, key: Key, modifiers: Modifiers) -> bool {
    let (true, Some(now)) = (cx.live, cx.now) else {
        return false;
    };
    let from = cx.slide.key_base(cx.id, slider.position());
    let Some(to) = slider.after_key(from, key, modifiers) else {
        return false;
    };
    let reports = cx.slide.key(cx.id, from, to, slider.position(), now);
    cx.slid.extend(reports);
    true
}

/// A screen reader's Increment or Decrement (section 7, rules 5 and 30):
/// one key step, joining the group of its steps in quick turn, so a run of
/// them is one Start, its Moves, and one End. From where an open group of
/// its steps last left it, which the app may not have laid out yet. Taken
/// even when not live, where it does nothing.
pub(crate) fn step(slider: &Slider, cx: &mut Cx<'_>, up: bool) -> bool {
    if let (true, Some(now)) = (cx.live, cx.now) {
        let from = cx.slide.key_base(cx.id, slider.position());
        let reports = cx
            .slide
            .step(cx.id, from, slider.after_step(from, up), slider.position(), now);
        cx.slid.extend(reports);
    }
    true
}

/// A left press at `point` on a slider in `bounds`: a drag, or a reset on
/// a double-click (section 5, rule 16). Taken unless turned off.
pub(crate) fn press(slider: &Slider, cx: &mut Cx<'_>, bounds: Rect, point: Point) -> bool {
    if !cx.live {
        return false;
    }
    let reports = cx.slide.press(cx.id, *slider, bounds, point, cx.shift, cx.now);
    cx.slid.extend(reports);
    true
}

/// True: a press on a slider is its drag, never a drag source's.
pub(crate) fn grabs(_slider: &Slider) -> bool {
    true
}

/// A slider for the tests that check every widget kind.
#[cfg(test)]
pub(crate) fn sample() -> Slider {
    Slider::new(
        0.25,
        SliderLook {
            thumb: 14.0,
            target: 24.0,
            track: 4.0,
            ghost: 18.0,
            ghost_border: 2.0,
        },
    )
}

#[cfg(test)]
mod tests;
