//! A panel that is arranged (panels.md, Edit): the marks on its items, and
//! what the pointer does on them.
//!
//! The host gives a plain list of the items ([`PanelEdit`]), each with an ID
//! of the host's, and keeps the selection, the focus, and the panel itself.
//! While the panel is edited, no pointer or key event here reaches a
//! control, so none can change a value: the canvas says which item was
//! clicked, dragged, or drawn around, as an [`EditEvent`].
//!
//! A drag is reported in whole grid units from where it began. The host
//! works the panel out from its start, so the path of the pointer does not
//! matter.

use super::*;
use crate::scene::TARGET;
use kudelma_ui_core::UiId;

mod marks;

pub use marks::outline_dashes;

/// What kind of item it is: what is drawn on top, and how a click reaches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    /// A control or a display.
    Widget,
    /// Static text.
    Label,
    /// A group's border.
    Frame,
}

/// One item of a panel that is arranged.
#[derive(Debug, Clone, PartialEq)]
pub struct EditItem {
    /// The host's name for it, which the events give back.
    pub id: UiId,
    /// What it is.
    pub kind: EditKind,
    /// Where it is, in world units.
    pub bounds: Rect,
    /// Its own text, in world units: a caption, options, a value. Its mark
    /// goes round them too.
    pub texts: Vec<Rect>,
    /// It is selected.
    pub selected: bool,
    /// Its menu is open, so it has the edge of a selected item, with no
    /// squares.
    pub menu: bool,
    /// It has the focus ring.
    pub focused: bool,
    /// It can be made larger, so it has a grip while it is selected alone.
    pub grows: bool,
}

impl EditItem {
    /// What its mark goes round, in world units: a widget and its text, a
    /// label with room on each side, or a frame. It is also its target.
    fn mark(&self, style: &Style, zoom: f32) -> Rect {
        let tokens = &style.canvas.panel_edit;
        let gap = tokens.text_gap / zoom;
        match self.kind {
            EditKind::Frame => self.bounds.expand(tokens.frame_gap / zoom),
            EditKind::Label => self.bounds.expand(gap),
            EditKind::Widget => {
                let texts = self.texts.iter().map(|text| text.expand(gap));
                texts.fold(self.bounds, Rect::union)
            }
        }
    }
}

/// What a panel shows of its items beyond its controls. The host keeps it
/// between frames.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelEdit {
    /// The panel is edited. Otherwise the items are only marked, as the
    /// meter that a menu's highlighted item names is.
    pub editing: bool,
    /// The items, in reading order.
    pub items: Vec<EditItem>,
    /// Every text on the panel, in world units, which no mark crosses.
    pub texts: Vec<Rect>,
    /// The panel's own grip has the focus ring.
    pub size_focused: bool,
    /// Scrolls the panel so that this shows, once for each new number.
    pub reveal: (u64, Option<Rect>),
}

/// What a drag on a panel holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditGrab {
    /// An item, which moves.
    Item(UiId),
    /// An item's grip, which resizes it.
    Grip(UiId),
    /// The panel's grip, which resizes the panel.
    Panel,
}

/// What the pointer did on a panel that is arranged.
#[derive(Debug, Clone, PartialEq)]
pub enum EditEvent {
    /// A click on an item, or on an empty place. `add` with Shift.
    Click {
        /// The item, or `None` for an empty place.
        item: Option<UiId>,
        /// Shift was held.
        add: bool,
    },
    /// A rectangle was drawn round these items, in reading order.
    Around(Vec<UiId>),
    /// A drag began.
    DragStart(EditGrab),
    /// The drag is this many grid units from its start, across and down.
    DragTo(i64, i64),
    /// The drag ended where it is.
    DragEnd,
    /// Escape took the drag back.
    DragCancel,
    /// A click on the panel's grip, in window logical pixels.
    PanelGrip(Point),
    /// A menu was asked for, in window logical pixels.
    Menu {
        /// The item, or `None` for an empty place.
        item: Option<UiId>,
        /// Where.
        at: Point,
    },
    /// What would change a value in Play: a double-click on a widget.
    WouldChange,
}

/// What a press took.
#[derive(Debug, Clone, PartialEq)]
enum Held {
    /// Something that is dragged.
    Grab(EditGrab),
    /// An empty place, from which a rectangle is drawn.
    Empty,
}

/// A press of the left button that is still down.
#[derive(Debug, Clone, PartialEq)]
struct Press {
    /// What it took.
    held: Held,
    /// Where it began, in world units.
    start: Point,
    /// Where it began on screen.
    screen: Point,
    /// Where the pointer is, in world units.
    at: Point,
    /// Shift was held.
    add: bool,
    /// The pointer moved far enough to be a drag.
    dragging: bool,
    /// The last whole units reported.
    told: (i64, i64),
}

/// What the canvas keeps of a panel that is arranged.
#[derive(Debug, Clone, Default)]
pub(super) struct EditState {
    /// The panel was edited at the last event.
    on: bool,
    /// The press that is down.
    press: Option<Press>,
    /// The last click on a widget, for a double-click.
    last_click: Option<(Instant, Point)>,
    /// The last number of a place to show.
    revealed: u64,
}

/// What is under the pointer.
#[derive(Debug, Clone, PartialEq)]
enum Under {
    /// The panel's grip.
    Panel,
    /// An item's grip.
    Grip(UiId),
    /// An item.
    Item(UiId, EditKind),
}

impl<'a> CanvasModel<'a> {
    /// What the panel shows of its items, and whether it is edited.
    #[must_use]
    pub fn panel_edit(mut self, edit: Option<&'a PanelEdit>) -> Self {
        self.panel_edit = edit;
        self
    }
}

impl CanvasModel<'_> {
    /// True while the panel is edited, so no input changes a value.
    pub(super) fn edits_panel(&self) -> bool {
        self.panel_edit.as_ref().is_some_and(|edit| edit.editing)
    }

    /// The part of the world a panel scene scrolls over ([`panel_room`]).
    pub(super) fn panel_room(&self, zoom: f32) -> Option<Rect> {
        if let Some(grid) = self.larger_grid() {
            return Some(grid.expand(self.style.canvas.panel_edit.larger_margin / zoom));
        }
        panel_room(self.scene, self.style, self.edits_panel(), zoom)
    }

    /// Where the grid of a larger view is, in world units: it sets the
    /// view's own size. `None` for a curve, which fills the view, and
    /// outside the larger view.
    pub(super) fn larger_grid(&self) -> Option<Rect> {
        let tile = self.scene.modules().first().filter(|_| self.larger)?;
        let shown = tile.panel.widgets.iter().position(|widget| !widget.hidden)?;
        match &tile.panel.widgets[shown].kind {
            WidgetViewKind::Grid(view) if view.larger => tile.widget_bounds(shown),
            _ => None,
        }
    }

    /// Where the panel's grip is, while it is edited ([`panel_grip`]).
    fn panel_grip(&self, zoom: f32) -> Option<Rect> {
        panel_grip(self.scene, zoom).filter(|_| self.edits_panel())
    }

    /// The grip of the one selected item, when it can grow: inside its
    /// corner where a part 24 pixels wide or high stays clear and the strokes
    /// cross none of its texts, else outside its mark.
    fn item_grip(&self, zoom: f32) -> Option<(&EditItem, Rect)> {
        let edit = self.panel_edit.as_ref().filter(|edit| edit.editing)?;
        let mut selected = edit.items.iter().filter(|item| item.selected);
        let (Some(item), None) = (selected.next(), selected.next()) else {
            return None;
        };
        if !item.grows {
            return None;
        }
        let side = TARGET / zoom;
        let b = item.bounds;
        let y = b.y + b.height - side.min(b.height.max(side));
        let at = |x: f32| Rect::new(Point::new(x, y), Size::new(side, side));
        let inside = at(b.x + b.width - side.min(b.width));
        let clear = self.style.canvas.panel_edit.clear / zoom;
        let strokes = grip_strokes(inside).expand(clear);
        let room = b.width >= 2.0 * side || b.height >= 2.0 * side;
        if room && !item.texts.iter().any(|text| text.intersects(strokes)) {
            return Some((item, inside));
        }
        let mark = item.mark(self.style, zoom);
        Some((item, at(mark.x + mark.width)))
    }

    /// What is under `world`: a grip, then a label, then a widget, then a
    /// widget's text. After those, what has its mark or its target of 24
    /// pixels there, and a frame by its border and its title. So where two
    /// marks overlap, what is drawn there wins. A label does not hide a
    /// widget that is no larger: the middle 24 pixels of the widget's cell
    /// are the widget's.
    fn under(&self, world: Point, zoom: f32) -> Option<Under> {
        let edit = self.panel_edit.as_ref().filter(|edit| edit.editing)?;
        if let Some((item, _)) = self.item_grip(zoom).filter(|(_, grip)| grip.contains(world)) {
            return Some(Under::Grip(item.id.clone()));
        }
        if self.panel_grip(zoom).is_some_and(|grip| grip.contains(world)) {
            return Some(Under::Panel);
        }
        let least = TARGET / zoom;
        let target = |rect: Rect| {
            let grow = |size: f32| (least - size).max(0.0) * 0.5;
            let (dx, dy) = (grow(rect.width), grow(rect.height));
            Rect::new(
                Point::new(rect.x - dx, rect.y - dy),
                Size::new(rect.width + 2.0 * dx, rect.height + 2.0 * dy),
            )
        };
        let of = |kind: EditKind| edit.items.iter().filter(move |item| item.kind == kind);
        let own = |kind: EditKind| of(kind).find(|item| item.bounds.contains(world));
        let near = |kind: EditKind| of(kind).find(|item| target(item.mark(self.style, zoom)).contains(world));
        let covered = |label: &EditItem| {
            let area = |item: &EditItem| item.bounds.width * item.bounds.height;
            of(EditKind::Widget).find(|widget| {
                let cell = widget.bounds;
                let size = Size::new(cell.width.min(least), cell.height.min(least));
                let middle = cell.center();
                let corner = Point::new(middle.x - size.width * 0.5, middle.y - size.height * 0.5);
                area(widget) <= area(label) && Rect::new(corner, size).contains(world)
            })
        };
        let label = own(EditKind::Label);
        let hit = label
            .and_then(covered)
            .or(label)
            .or_else(|| own(EditKind::Widget))
            .or_else(|| of(EditKind::Widget).find(|item| item.texts.iter().any(|text| text.contains(world))))
            .or_else(|| near(EditKind::Label))
            .or_else(|| near(EditKind::Widget))
            .or_else(|| self.frame_under(edit, world, zoom))?;
        Some(Under::Item(hit.id.clone(), hit.kind))
    }

    /// The frame whose border or title is at `world`: the nearer border,
    /// and of equals the first in reading order.
    fn frame_under<'e>(&self, edit: &'e PanelEdit, world: Point, zoom: f32) -> Option<&'e EditItem> {
        let reach = TARGET * 0.5 / zoom;
        let mut best: Option<(f32, &EditItem)> = None;
        for item in edit.items.iter().filter(|item| item.kind == EditKind::Frame) {
            let b = item.bounds;
            if !b.expand(reach).contains(world) {
                continue;
            }
            let title = Rect::new(b.position(), Size::new(b.width, GRID)).contains(world);
            let away = |v: f32, from: f32, to: f32| (v - from).abs().min((v - to).abs());
            let border = if b.contains(world) {
                away(world.x, b.x, b.x + b.width).min(away(world.y, b.y, b.y + b.height))
            } else {
                let out = |v: f32, from: f32, to: f32| (from - v).max(v - to).max(0.0);
                out(world.x, b.x, b.x + b.width).hypot(out(world.y, b.y, b.y + b.height))
            };
            if (border <= reach || title) && best.is_none_or(|(least, _)| border < least) {
                best = Some((border, item));
            }
        }
        best.map(|(_, item)| item)
    }

    /// What a panel that is edited does with an event. Returns true for one
    /// that nothing else may hear: every pointer event and every key, so
    /// none reaches a control.
    pub(super) fn edit_event(
        &self,
        state: &mut CanvasInput,
        event: Option<&Event>,
        moment: Moment,
        out: &mut Reaction,
    ) -> bool {
        let on = self.edits_panel();
        if state.panel_edit.on != on {
            self.edit_switched(state, on, out);
        }
        self.reveal_item(state, moment.bounds, out);
        if !on {
            return false;
        }
        self.follow_view(state, moment.bounds.size(), out);
        if !self.focus_policy.interactive || matches!(event, Some(Event::WindowUnfocused)) {
            self.let_go(state, out);
            return false;
        }
        match event {
            Some(Event::Pointer(event)) => {
                self.edit_pointer(state, event, moment, out);
                true
            }
            Some(Event::Key(KeyEvent::ModifiersChanged(_))) => false,
            Some(Event::Key(event)) => {
                self.edit_key(state, event, out);
                true
            }
            _ => false,
        }
    }

    /// The panel starts to be edited, or stops: what is held in it ends.
    fn edit_switched(&self, state: &mut CanvasInput, on: bool, out: &mut Reaction) {
        state.panel_edit.on = on;
        state.panel_edit.last_click = None;
        self.let_go(state, out);
        self.leave_panel(state, false, out);
        state.focus.clear();
        state.cursor = None;
        state.last_click = None;
        out.redraw();
    }

    /// Ends the press that is down, and its drag where it is.
    fn let_go(&self, state: &mut CanvasInput, out: &mut Reaction) {
        if let Some(press) = state.panel_edit.press.take() {
            if press.dragging && press.held != Held::Empty {
                self.emit(out, CanvasEvent::Edit(EditEvent::DragEnd));
            }
            out.redraw();
        }
    }

    /// Scrolls the panel to the place the host asks to show.
    fn reveal_item(&self, state: &mut CanvasInput, bounds: Rect, out: &mut Reaction) {
        let Some((number, place)) = self.panel_edit.as_ref().map(|edit| edit.reveal) else {
            return;
        };
        if state.panel_edit.revealed == number || bounds.width <= 0.0 {
            return;
        }
        state.panel_edit.revealed = number;
        let Some(place) = place else { return };
        // The marks round the item show too.
        let margin = self.style.canvas.panel_edit.margin / state.camera.zoom;
        let place = place.expand(margin);
        let view = Rect::new(Point::ORIGIN, bounds.size());
        if let Some(camera) = reveal_clear_of(state.camera, place, place, view, None) {
            state.camera = camera;
            state.animation = None;
            self.hold_panel(state, bounds.size());
            self.emit(out, CanvasEvent::Camera(state.camera));
            out.redraw();
        }
    }

    /// What the pointer does on a panel that is edited.
    fn edit_pointer(&self, state: &mut CanvasInput, event: &PointerEvent, moment: Moment, out: &mut Reaction) {
        let bounds = moment.bounds;
        let over = moment.pointer.is_some_and(|at| bounds.contains(at));
        let screen = relative(moment.pointer, bounds);
        let zoom = state.camera.zoom;
        match event {
            PointerEvent::Moved => {
                let world = screen.map(|screen| state.camera.to_world(screen));
                if let (Some(world), Some(screen)) = (world, screen)
                    && state.panel_edit.press.is_some()
                {
                    self.edit_drag(state, world, screen, out);
                    out.take();
                }
                state.cursor = world.filter(|_| over || state.panel_edit.press.is_some());
                out.redraw();
            }
            PointerEvent::Pressed(button) if over => {
                let Some(screen) = screen else { return };
                let world = state.camera.to_world(screen);
                self.emit(out, CanvasEvent::PointerDown);
                out.take();
                let under = self.under(world, zoom);
                match button {
                    PointerButton::Left => self.edit_press(state, under, world, screen, moment.now, out),
                    PointerButton::Right => {
                        self.let_go(state, out);
                        let at = Point::new(bounds.x + screen.x, bounds.y + screen.y);
                        let event = match under {
                            Some(Under::Panel) => EditEvent::PanelGrip(at),
                            Some(Under::Grip(id) | Under::Item(id, _)) => EditEvent::Menu { item: Some(id), at },
                            None => EditEvent::Menu { item: None, at },
                        };
                        self.emit(out, CanvasEvent::Edit(event));
                    }
                    _ => {}
                }
            }
            PointerEvent::Released(PointerButton::Left) => self.edit_release(state, screen, bounds, out),
            PointerEvent::Lost => self.let_go(state, out),
            PointerEvent::Scrolled(delta) if over => {
                if let Some(screen) = screen {
                    self.scroll_panel(state, *delta, screen, bounds.size(), moment.now, out);
                    state.hover = None;
                }
            }
            _ => {}
        }
    }

    /// A press of the left button on `under`.
    fn edit_press(
        &self,
        state: &mut CanvasInput,
        under: Option<Under>,
        world: Point,
        screen: Point,
        now: Instant,
        out: &mut Reaction,
    ) {
        let widget = matches!(under, Some(Under::Item(_, EditKind::Widget)));
        if double_click(state.panel_edit.last_click.filter(|_| widget), screen, now) {
            self.emit(out, CanvasEvent::Edit(EditEvent::WouldChange));
        }
        state.panel_edit.last_click = widget.then_some((now, screen));
        let held = match under {
            Some(Under::Panel) => Held::Grab(EditGrab::Panel),
            Some(Under::Grip(id)) => Held::Grab(EditGrab::Grip(id)),
            Some(Under::Item(id, _)) => Held::Grab(EditGrab::Item(id)),
            None => Held::Empty,
        };
        state.panel_edit.press = Some(Press {
            held,
            start: world,
            screen,
            at: world,
            add: state.modifiers.shift,
            dragging: false,
            told: (0, 0),
        });
        out.redraw();
    }

    /// The pointer moved with the button down.
    fn edit_drag(&self, state: &mut CanvasInput, world: Point, screen: Point, out: &mut Reaction) {
        let Some(press) = &mut state.panel_edit.press else {
            return;
        };
        press.at = world;
        if !press.dragging {
            if press.screen.distance(screen) < CLICK_SLOP {
                return;
            }
            press.dragging = true;
            if let Held::Grab(grab) = &press.held {
                out.emit(CanvasEvent::Edit(EditEvent::DragStart(grab.clone())));
            }
        }
        if let Held::Grab(_) = press.held {
            // A grid unit is a whole number of world units, and a panel has
            // 64 of them, so the cast keeps the value.
            let unit = |from: f32, to: f32| ((to - from) / GRID).round() as i64;
            let to = (unit(press.start.x, world.x), unit(press.start.y, world.y));
            if to != press.told {
                press.told = to;
                out.emit(CanvasEvent::Edit(EditEvent::DragTo(to.0, to.1)));
            }
        }
    }

    /// The left button came up.
    fn edit_release(&self, state: &mut CanvasInput, screen: Option<Point>, bounds: Rect, out: &mut Reaction) {
        let Some(press) = state.panel_edit.press.take() else {
            return;
        };
        out.take();
        out.redraw();
        let event = match (press.held, press.dragging) {
            (Held::Grab(_), true) => EditEvent::DragEnd,
            (Held::Grab(EditGrab::Panel), false) => {
                let at = screen.unwrap_or(press.screen);
                EditEvent::PanelGrip(Point::new(bounds.x + at.x, bounds.y + at.y))
            }
            (Held::Grab(EditGrab::Item(id) | EditGrab::Grip(id)), false) => EditEvent::Click {
                item: Some(id),
                add: press.add,
            },
            (Held::Empty, false) => EditEvent::Click {
                item: None,
                add: press.add,
            },
            (Held::Empty, true) => {
                let drawn = between(press.start, press.at);
                let items = self.panel_edit.iter().flat_map(|edit| &edit.items);
                let inside = items.filter(|item| {
                    let b = item.bounds;
                    b.x >= drawn.x
                        && b.y >= drawn.y
                        && b.x + b.width <= drawn.x + drawn.width
                        && b.y + b.height <= drawn.y + drawn.height
                });
                EditEvent::Around(inside.map(|item| item.id.clone()).collect())
            }
        };
        self.emit(out, CanvasEvent::Edit(event));
    }

    /// A key on a panel that is edited. Escape takes a drag back, and an
    /// arrow scrolls; the host takes the rest before they come here, and
    /// what does is left for the window.
    fn edit_key(&self, state: &mut CanvasInput, event: &KeyEvent, out: &mut Reaction) {
        let KeyEvent::Pressed { key, modifiers, .. } = event else {
            return;
        };
        if *key == Key::Escape
            && let Some(press) = state.panel_edit.press.take()
        {
            if press.dragging && press.held != Held::Empty {
                self.emit(out, CanvasEvent::Edit(EditEvent::DragCancel));
            }
            out.take();
            out.redraw();
            return;
        }
        if !modifiers.shortcut()
            && !modifiers.alt
            && !modifiers.control
            && self.arrow_scrolls_panel(state, *key, *modifiers, out)
        {
            out.take();
        }
    }

    /// The cursor over a panel that is edited.
    pub(super) fn edit_cursor(&self, state: &CanvasInput) -> Cursor {
        if let Some(press) = &state.panel_edit.press {
            return match (&press.held, press.dragging) {
                (Held::Grab(EditGrab::Item(_)), true) => Cursor::Grabbing,
                (Held::Grab(EditGrab::Item(_)), false) => Cursor::Grab,
                (Held::Grab(_), _) => Cursor::ResizeDiagonal,
                (Held::Empty, true) => Cursor::Crosshair,
                (Held::Empty, false) => Cursor::default(),
            };
        }
        let under = state.cursor.and_then(|world| self.under(world, state.camera.zoom));
        match under {
            Some(Under::Item(..)) => Cursor::Grab,
            Some(Under::Panel | Under::Grip(_)) => Cursor::ResizeDiagonal,
            None => Cursor::default(),
        }
    }
}

impl CanvasInput {
    /// True while a press on a panel that is edited is down, so Escape is
    /// the canvas's to take.
    pub fn holds_edit(&self) -> bool {
        self.panel_edit.press.is_some()
    }
}

/// The part of the world a panel scene scrolls over: its panel with the room
/// for the marks round it, and while it is edited its grip. *Why also when
/// it is not:* a frame on the first column keeps off the view's edge, the
/// mark of a meter that a menu names is whole, and nothing jumps as Edit is
/// turned on.
pub fn panel_room(scene: &Scene, style: &Style, editing: bool, zoom: f32) -> Option<Rect> {
    let area = scene.panel_area()?;
    let margin = style.canvas.panel_edit.margin / zoom;
    let Some(grip) = panel_grip(scene, zoom).filter(|_| editing) else {
        return Some(area.expand(margin));
    };
    let right = (area.x + area.width).max(grip.x + grip.width);
    let bottom = (area.y + area.height).max(grip.y + grip.height);
    let room = Rect::new(area.position(), Size::new(right - area.x, bottom - area.y));
    Some(room.expand(margin))
}

/// Where the grip of a panel scene's panel is, in world units: outside its
/// bottom-right corner, 24 pixels at every zoom.
pub fn panel_grip(scene: &Scene, zoom: f32) -> Option<Rect> {
    let grid = scene.panel_grid()?;
    let side = TARGET / zoom;
    Some(Rect::new(
        Point::new(grid.x + grid.width, grid.y + grid.height),
        Size::new(side, side),
    ))
}

/// Where the strokes of a grip are.
fn grip_strokes(grip: Rect) -> Rect {
    grip.expand(-grip.width * 0.25)
}

/// The rectangle with `a` and `b` at two corners.
fn between(a: Point, b: Point) -> Rect {
    Rect::new(
        Point::new(a.x.min(b.x), a.y.min(b.y)),
        Size::new((a.x - b.x).abs(), (a.y - b.y).abs()),
    )
}

#[cfg(test)]
mod tests;
