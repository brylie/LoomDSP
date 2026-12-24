//! The scrollbars of a canvas that shows one panel, and the arrow keys that
//! scroll it (panels.md, The Panel pane, Scrolling; ui-layer.md, section 5,
//! rule 12).
//!
//! They look and move as a scroll container's do, from the same tokens, with
//! one at the right and one at the bottom. The panel is shown beside their
//! gutters, never under them, and both gutters stay when nothing scrolls, so
//! nothing moves when the panel grows. A thumb shows in each direction the
//! panel is larger in.

use super::*;
use kudelma_ui::paint::{Quad, TextPainter};

/// How far one press of an arrow key scrolls a panel, in logical pixels.
const ARROW_STEP: f32 = 16.0;

/// How many times farther an arrow key scrolls with Shift held.
const ARROW_LEAP: f32 = 10.0;

/// One of the two directions a panel scrolls in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Axis {
    /// Sideways: the bar at the bottom.
    Across,
    /// Up and down: the bar at the right.
    Down,
}

impl Axis {
    /// Both, in the order they are asked.
    const BOTH: [Self; 2] = [Self::Across, Self::Down];

    /// How far `at` is along it.
    fn along(self, at: Point) -> f32 {
        match self {
            Self::Across => at.x,
            Self::Down => at.y,
        }
    }

    /// Where `rect` starts along it, and how long it is.
    fn span(self, rect: Rect) -> (f32, f32) {
        match self {
            Self::Across => (rect.x, rect.width),
            Self::Down => (rect.y, rect.height),
        }
    }
}

/// One scrollbar, in the host's logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bar {
    /// The strip it runs in.
    gutter: Rect,
    /// Its thumb.
    thumb: Rect,
    /// How far the panel is scrolled, and the most it can be.
    offset: f32,
    most: f32,
    /// How much of the panel shows: one page.
    page: f32,
    /// Where the thumb starts with nothing scrolled, and how far it goes.
    start: f32,
    travel: f32,
}

impl CanvasModel<'_> {
    /// The part of `bounds` a panel shows in: beside the gutters of its
    /// scrollbars. All of it on a patch's canvas, and in a larger view that
    /// fits. A larger view's grid with more blocks than fit has the gutter
    /// at the right alone, as it scrolls down only (panel-widgets.md, Step
    /// grid, In the larger view).
    pub(super) fn panel_view(&self, bounds: Rect) -> Rect {
        let gutter = self.style.scroll_gutter();
        if self.larger {
            let right = if self.larger_scrolls(bounds) { gutter } else { 0.0 };
            return Rect::new(
                bounds.position(),
                Size::new((bounds.width - right).max(0.0), bounds.height),
            );
        }
        if !self.is_panel() {
            return bounds;
        }
        Rect::new(
            bounds.position(),
            Size::new((bounds.width - gutter).max(0.0), (bounds.height - gutter).max(0.0)),
        )
    }

    /// Whether the larger view at `bounds` holds a grid taller than itself.
    fn larger_scrolls(&self, bounds: Rect) -> bool {
        self.larger_grid().is_some()
            && self
                .panel_room(self.panel_zoom)
                .is_some_and(|room| room.height * self.panel_zoom > bounds.height + 0.5)
    }

    /// The bars the panel at `bounds` has: both on a panel alone, and the
    /// one at the right in a larger view that scrolls.
    fn axes(&self, bounds: Rect) -> &'static [Axis] {
        match (self.larger, self.larger_scrolls(bounds)) {
            (false, _) => &Axis::BOTH,
            (true, true) => &[Axis::Down],
            (true, false) => &[],
        }
    }

    /// The gutter of `axis` on a panel at `bounds`. The corner the two meet
    /// in is in neither.
    fn gutter(&self, bounds: Rect, axis: Axis) -> Rect {
        let view = self.panel_view(bounds);
        match axis {
            Axis::Across => Rect::new(
                Point::new(view.x, view.y + view.height),
                Size::new(view.width, bounds.height - view.height),
            ),
            Axis::Down => Rect::new(
                Point::new(view.x + view.width, view.y),
                Size::new(bounds.width - view.width, view.height),
            ),
        }
    }

    /// The scrollbar of `axis` on a panel at `bounds`, while the panel is
    /// larger than its view that way.
    fn bar(&self, camera: Camera, bounds: Rect, axis: Axis) -> Option<Bar> {
        let area = self.panel_room(camera.zoom)?;
        let (start, length) = axis.span(area);
        let (_, page) = axis.span(self.panel_view(bounds));
        let length = length * camera.zoom;
        let most = length - page;
        // A rounding error is no panel too large.
        if most <= f32::EPSILON * length {
            return None;
        }
        let offset = ((axis.along(camera.origin) - start) * camera.zoom).clamp(0.0, most);
        let style = &self.style.chrome.scroll;
        let gutter = self.gutter(bounds, axis);
        let (from, room) = axis.span(gutter);
        let (from, room) = (from + style.inset, (room - 2.0 * style.inset).max(0.0));
        let long = (room * page / length).max(style.min_thumb.min(room));
        let travel = room - long;
        let at = from + travel * offset / most;
        let thumb = match axis {
            Axis::Across => Rect::new(Point::new(at, gutter.y + style.inset), Size::new(long, style.width)),
            Axis::Down => Rect::new(Point::new(gutter.x + style.inset, at), Size::new(style.width, long)),
        };
        Some(Bar {
            gutter,
            thumb,
            offset,
            most,
            page,
            start: from,
            travel,
        })
    }

    /// Scrolls a panel by `delta`, in logical pixels: to the right and down.
    /// Returns true when it moved.
    pub(super) fn scroll_panel_by(
        &self,
        state: &mut CanvasInput,
        delta: Vector,
        size: Size,
        out: &mut Reaction,
    ) -> bool {
        let before = state.camera;
        state.camera.pan(Vector::new(-delta.x, -delta.y));
        self.hold_panel(state, size);
        let moved = state.camera != before;
        if moved {
            self.emit(out, CanvasEvent::Camera(state.camera));
            out.redraw();
        }
        moved
    }

    /// What a panel's scrollbars do with an event: a drag of a thumb scrolls
    /// in proportion, a press in the gutter beside it moves one page toward
    /// the press, and the wheel scrolls there as on the panel. Returns true
    /// when the event was theirs, so nothing else hears it.
    pub(super) fn bar_event(
        &self,
        state: &mut CanvasInput,
        event: Option<&Event>,
        moment: Moment,
        out: &mut Reaction,
    ) -> bool {
        let (Some(Event::Pointer(event)), true) = (event, self.is_panel() && self.focus_policy.interactive) else {
            return false;
        };
        let bounds = moment.bounds;
        let view = self.panel_view(bounds);
        if let Interaction::Scrolling { axis, grab } = state.interaction {
            match event {
                PointerEvent::Moved => {
                    let bar = self.bar(state.camera, bounds, axis);
                    if let (Some(at), Some(bar)) = (moment.pointer, bar.filter(|bar| bar.travel > 0.0)) {
                        let share = ((axis.along(at) - grab - bar.start) / bar.travel).clamp(0.0, 1.0);
                        self.scroll_axis(state, axis, share * bar.most - bar.offset, view.size(), out);
                    }
                }
                PointerEvent::Released(PointerButton::Left) | PointerEvent::Lost => {
                    state.interaction = Interaction::Idle;
                }
                _ => {}
            }
            out.take();
            return true;
        }
        let Some(at) = moment.pointer.filter(|at| bounds.contains(*at) && !view.contains(*at)) else {
            return false;
        };
        // A press or a wheel step here is outside an open field or list, so
        // it closes it with no change, as one on the panel does
        // (panel-widgets.md, Typing a value and Select list).
        if matches!(event, PointerEvent::Scrolled(_) | PointerEvent::Pressed(_)) {
            self.close_floating(state, out);
        }
        match event {
            PointerEvent::Scrolled(delta) => {
                let screen = Point::new(at.x - bounds.x, at.y - bounds.y);
                self.scroll_panel(state, *delta, screen, view.size(), moment.now, out);
                true
            }
            PointerEvent::Pressed(button) => {
                if *button == PointerButton::Left {
                    self.press_bar(state, at, bounds, out);
                }
                out.take();
                true
            }
            _ => false,
        }
    }

    /// Closes the open typed field or choice list, if there is one.
    fn close_floating(&self, state: &mut CanvasInput, out: &mut Reaction) {
        if state.focus.popup().is_some() {
            state.focus.close_popup();
            state.last_click = None;
            out.redraw();
        }
        if state.focus.typed().is_some() {
            state.focus.close_typing();
            if self.report_typed {
                self.emit(out, CanvasEvent::TypedFieldChanged);
            }
            out.redraw();
        }
    }

    /// A press at `at`, in a panel's gutters.
    fn press_bar(&self, state: &mut CanvasInput, at: Point, bounds: Rect, out: &mut Reaction) {
        let camera = state.camera;
        for &axis in self.axes(bounds) {
            let bar = self.bar(camera, bounds, axis);
            let Some(bar) = bar.filter(|bar| bar.gutter.contains(at)) else {
                continue;
            };
            let (start, length) = axis.span(bar.thumb);
            let press = axis.along(at);
            if press < start {
                self.scroll_axis(state, axis, -bar.page, self.panel_view(bounds).size(), out);
            } else if press >= start + length {
                self.scroll_axis(state, axis, bar.page, self.panel_view(bounds).size(), out);
            } else {
                state.interaction = Interaction::Scrolling {
                    axis,
                    grab: press - start,
                };
            }
        }
    }

    /// Scrolls a panel `by` logical pixels along `axis`.
    fn scroll_axis(&self, state: &mut CanvasInput, axis: Axis, by: f32, size: Size, out: &mut Reaction) {
        let delta = match axis {
            Axis::Across => Vector::new(by, 0.0),
            Axis::Down => Vector::new(0.0, by),
        };
        self.scroll_panel_by(state, delta, size, out);
    }

    /// An arrow key on a panel with no control focused scrolls it, farther
    /// with Shift. A keyboard then reaches a meter or a label past the edge,
    /// which is no focus stop (WCAG 2.2, SC 2.1.1). The key is left for the
    /// window when the panel is no larger than its view that way.
    pub(super) fn arrow_scrolls_panel(
        &self,
        state: &mut CanvasInput,
        key: Key,
        modifiers: Modifiers,
        out: &mut Reaction,
    ) -> bool {
        if self.larger {
            return false;
        }
        let step = ARROW_STEP * if modifiers.shift { ARROW_LEAP } else { 1.0 };
        let (axis, by) = match key {
            Key::Left => (Axis::Across, -step),
            Key::Right => (Axis::Across, step),
            Key::Up => (Axis::Down, -step),
            Key::Down => (Axis::Down, step),
            _ => return false,
        };
        let Some(area) = self.panel_room(state.camera.zoom) else {
            return false;
        };
        let (_, length) = axis.span(area);
        let (_, page) = axis.span(Rect::new(Point::ORIGIN, state.size));
        if length * state.camera.zoom <= page {
            return false;
        }
        self.scroll_axis(state, axis, by, state.size, out);
        true
    }

    /// Paints a panel's gutters over what the panel drew under them, and the
    /// thumbs.
    pub(super) fn paint_bars(&self, state: &CanvasInput, bounds: Rect, painter: &mut dyn TextPainter) {
        if !self.is_panel() || self.axes(bounds).is_empty() {
            return;
        }
        let view = self.panel_view(bounds);
        let strip = |x: f32, y: f32, width: f32, height: f32| Quad {
            relief: Default::default(),
            angle: 0.0,
            rect: Rect::new(Point::new(x, y), Size::new(width, height)),
            fill: self.style.surfaces.tile,
            border: self.style.surfaces.tile,
            border_width: 0.0,
            radius: 0.0,
        };
        let (right, bottom) = (view.x + view.width, view.y + view.height);
        painter.begin_layer(bounds);
        painter.quad(strip(right, bounds.y, bounds.x + bounds.width - right, bounds.height));
        painter.quad(strip(bounds.x, bottom, view.width, bounds.y + bounds.height - bottom));
        for bar in (self.axes(bounds).iter()).filter_map(|&axis| self.bar(state.camera, bounds, axis)) {
            painter.quad(Quad {
                relief: Default::default(),
                fill: self.style.chrome.quiet,
                border: self.style.chrome.quiet,
                radius: self.style.chrome.scroll.radius,
                ..strip(bar.thumb.x, bar.thumb.y, bar.thumb.width, bar.thumb.height)
            });
        }
        painter.end_layer();
    }
}

#[cfg(test)]
mod tests;
