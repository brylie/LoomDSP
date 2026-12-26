//! Icons view (zoom-to-icons.md): zoomed out past the Reduced step, each
//! module is its icon in the player's own layout, tightened.
//!
//! The app works out the map, the places and the lines, and hands it in as
//! plain data ([`IconMap`]), so this crate needs no patch. The map has a
//! world of its own, in the picture's pixels, and icons view a camera of its
//! own over it, whose zoom is the icon scale. The tiles' camera stays the
//! canvas's: its zoom follows the icon scale, so the app and the tiles see
//! one zoom, and its place is set again when the view goes back to tiles.

use super::*;
use crate::camera::MIN_ZOOM;
use crate::gpu::{CanvasFrame, Geometry};
use kudelma_ui::paint::PaintList;
use kudelma_ui::paint::{Align, IconRun, Quad, TextPainter, TextRun, TextStyle, VectorIcon, Vertical};
use std::sync::Arc;

/// How much farther in than the edge on the way out the view goes back to
/// tiles (zoom-to-icons.md, rule 14).
pub const BACK_IN: f32 = 1.1;
/// How long the change takes (rule 13).
pub const ICONS_MOVE: Duration = Duration::from_millis(280);
/// How long the icons, names, and lines take to fade in at the end of the
/// move into icons view, so the lines do not jump in at once (rule 13).
pub const ICONS_FADE: Duration = Duration::from_millis(80);
/// How often a frame is asked for while the change moves.
const MOVE_FRAME: Duration = Duration::from_millis(16);
/// Pieces each curve of a line is drawn in.
const PIECES: usize = 24;

/// The zoom of the tiles' camera at which the view goes to icons: the edge
/// of the Reduced step (visual-system.md, Level of detail).
pub fn icons_edge() -> f32 {
    DARK.detail_zooms().reduced
}

/// The zoom of the tiles' camera at which icons view goes back to tiles.
pub fn tiles_edge() -> f32 {
    icons_edge() * BACK_IN
}

/// One step of a line, from where the step before it ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IconStep {
    /// Straight to a point.
    Line(Point),
    /// A curve with two control points, to the third.
    Curve([Point; 3]),
}

/// A line from one icon to another, in the map's pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct IconLine {
    /// Where it starts.
    pub start: Point,
    /// Its way from there.
    pub steps: Vec<IconStep>,
    /// Its colour.
    pub colour: Color,
    /// Its thickness.
    pub width: f32,
    /// The length of its marks and gaps, or `None` for a solid line.
    pub dash: Option<f32>,
}

/// One module's icon, in the map's pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct IconTile {
    /// The module's ID, as the scene has it.
    pub module: u32,
    /// Its square.
    pub square: Rect,
    /// Its name with no number, in lines, each with the middle of its
    /// baseline (zoom-to-icons.md, rule 10).
    pub name: Vec<(Point, String)>,
    /// Its whole name with no number, unwrapped: what the hover text
    /// shows (rule 20). A screen reader hears the tile's own name, with
    /// the number where the level has another module of its type.
    pub title: String,
    /// The choice that picks its icon, such as "Saw", or `None` for a module
    /// with one icon (ADR-0110).
    pub choice: Option<&'static str>,
    /// The choice in force now, while modulation moves it. The icon stays
    /// at the one that is set, and the words say both.
    pub live: Option<&'static str>,
    /// Its icon and the place it fills, `None` for an empty slot.
    pub icon: Option<(Rect, kudelma_style::Icon)>,
}

impl IconTile {
    /// `name` with the choice its icon shows: "Oscillator 18 (Saw)", as the
    /// description of a library picture writes it. While modulation holds
    /// another choice, both: "Oscillator 18 (Saw, now Sine)".
    pub fn with_choice(&self, name: &str) -> String {
        match (self.choice, self.live) {
            (Some(set), Some(now)) if now != set => format!("{name} ({set}, now {now})"),
            (Some(set), _) => format!("{name} ({set})"),
            (None, _) => name.to_string(),
        }
    }
}

/// The whole of icons view for one level, as plain data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IconMap {
    /// Changes whenever the map does, so what is built from it is built
    /// again.
    pub key: u64,
    /// How many times an icon was swapped in this map. What draws or reads
    /// the icons follows it, and the squares and lines, which stay, do not.
    pub swaps: u64,
    /// How many times the live choices in the icons' words changed. Only the
    /// words follow it.
    pub said: u64,
    /// Its size.
    pub size: Size,
    /// The size of its names at 100%.
    pub text_size: f32,
    /// The squares, in the order of the modules' IDs.
    pub icons: Vec<IconTile>,
    /// The lines, drawn under the squares.
    pub lines: Vec<IconLine>,
}

/// A way the arrow keys walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// To the left.
    Left,
    /// To the right.
    Right,
    /// Up.
    Up,
    /// Down.
    Down,
}

impl IconMap {
    /// The icon of `module`.
    pub fn icon(&self, module: u32) -> Option<&IconTile> {
        self.icons.iter().find(|icon| icon.module == module)
    }

    /// The module whose square is at `at`, among those `keep` holds.
    pub fn hit(&self, at: Point, keep: impl Fn(u32) -> bool) -> Option<u32> {
        self.icons
            .iter()
            .filter(|icon| keep(icon.module))
            .find(|icon| icon.square.contains(at))
            .map(|icon| icon.module)
    }

    /// The module whose square's middle is nearest `at`, among those
    /// `keep` holds.
    pub fn nearest_to(&self, at: Point, keep: impl Fn(u32) -> bool) -> Option<u32> {
        self.icons
            .iter()
            .filter(|icon| keep(icon.module))
            .min_by(|a, b| {
                a.square
                    .center()
                    .distance(at)
                    .total_cmp(&b.square.center().distance(at))
            })
            .map(|icon| icon.module)
    }

    /// The nearest module on `side` of `from` (zoom-to-icons.md, In icons
    /// view): its middle is farther that way than it is across, and nearest
    /// of those, among those `keep` holds. `None` at the edge.
    pub fn next(&self, from: u32, side: Side, keep: impl Fn(u32) -> bool) -> Option<u32> {
        let at = self.icon(from)?.square.center();
        self.icons
            .iter()
            .filter(|icon| icon.module != from && keep(icon.module))
            .filter_map(|icon| {
                let c = icon.square.center();
                let (dx, dy) = (c.x - at.x, c.y - at.y);
                let (along, across) = match side {
                    Side::Left => (-dx, dy),
                    Side::Right => (dx, dy),
                    Side::Up => (-dy, dx),
                    Side::Down => (dy, dx),
                };
                (along > across.abs()).then_some((c.distance(at), icon.module))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, module)| module)
    }

    /// The map's own rectangle.
    pub fn bounds(&self) -> Rect {
        Rect::new(Point::ORIGIN, self.size)
    }

    /// The shapes the GPU draws for the map in `style`: every line as short
    /// round-ended pieces, then the squares over them. Built once for each
    /// map and style, never each frame.
    pub fn geometry(&self, style: &Style, key: crate::gpu::BuildKey) -> Geometry {
        let mut shapes = Vec::new();
        for line in &self.lines {
            line_pieces(line, &mut shapes);
        }
        let map = &style.canvas.map;
        for icon in &self.icons {
            let empty = icon.icon.is_none();
            shapes.push(Shape::new(
                icon.square,
                style.picture.radius,
                if empty { Color::TRANSPARENT } else { style.surfaces.tile },
                style.surfaces.tile_edge,
                map.tile_edge,
            ));
        }
        let tiles = u32::try_from(shapes.len()).unwrap_or(u32::MAX);
        Geometry {
            key,
            cables: Vec::new(),
            shapes,
            tiles,
            clock_marks: Vec::new(),
            title_bars: Vec::new(),
        }
    }
}

/// The points of a line, close enough together to draw it as straight
/// pieces.
pub fn line_points(line: &IconLine) -> Vec<Point> {
    let mut points = vec![line.start];
    let mut from = line.start;
    for step in &line.steps {
        match *step {
            IconStep::Line(to) => {
                points.push(to);
                from = to;
            }
            IconStep::Curve([a, b, to]) => {
                for piece in 1..=PIECES {
                    let t = piece as f32 / PIECES as f32;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    points.push(Point::new(
                        w[0] * from.x + w[1] * a.x + w[2] * b.x + w[3] * to.x,
                        w[0] * from.y + w[1] * a.y + w[2] * b.y + w[3] * to.y,
                    ));
                }
                from = to;
            }
        }
    }
    points
}

/// Adds a line to `shapes`, as pieces with round ends, leaving out every
/// other dash's length where it is dashed.
fn line_pieces(line: &IconLine, shapes: &mut Vec<Shape>) {
    let points = line_points(line);
    let width = line.width;
    let mut travelled = 0.0_f32;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = a.distance(b);
        if length <= f32::EPSILON {
            continue;
        }
        // A dashed line draws the pieces that start in a mark.
        let drawn = line
            .dash
            .is_none_or(|dash| ((travelled / dash) as u32).is_multiple_of(2));
        travelled += length;
        if !drawn {
            continue;
        }
        let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let rect = Rect::new(
            Point::new(middle.x - (length + width) / 2.0, middle.y - width / 2.0),
            Size::new(length + width, width),
        );
        let angle = (b.y - a.y).atan2(b.x - a.x);
        shapes.push(Shape::new(rect, width / 2.0, line.colour, Color::TRANSPARENT, 0.0).turned(angle));
    }
}

/// Where the move between the two views is: each module's rectangle on
/// screen in the view it leaves and the one it goes to.
#[derive(Debug, Clone)]
pub(crate) struct Move {
    start: Instant,
    rects: Vec<(Rect, Rect)>,
}

impl Move {
    /// The share of the move done at `now`, eased in and out. The squares
    /// land before the fade starts, so the icons fade in where they are.
    fn done(&self, now: Instant) -> f32 {
        let moves = ICONS_MOVE.saturating_sub(ICONS_FADE).as_secs_f32();
        let t = (now.saturating_duration_since(self.start).as_secs_f32() / moves).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// How far the icons have faded in at `now`, from 0 to 1, in the last
    /// [`ICONS_FADE`] of the move. `None` before that.
    fn fade(&self, now: Instant) -> Option<f32> {
        let left = ICONS_MOVE.saturating_sub(now.saturating_duration_since(self.start));
        (left < ICONS_FADE).then(|| 1.0 - left.as_secs_f32() / ICONS_FADE.as_secs_f32())
    }

    /// True once the move has ended at `now`.
    fn over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start) >= ICONS_MOVE
    }
}

/// A press on icons view: where, on which icon, and whether it became a
/// pan.
#[derive(Debug, Clone, Copy)]
struct Press {
    last: Point,
    start: Point,
    icon: Option<u32>,
    panned: bool,
}

/// Icons view's own state, while it is shown.
#[derive(Debug, Clone)]
pub(crate) struct IconsView {
    /// The camera over the map: its zoom is the icon scale.
    pub(crate) camera: Camera,
    /// The move to icons, while it runs.
    moving: Option<Move>,
    /// The control or port that had the keys on the way out, which has
    /// them again on the way in if the module still does (rule 18).
    returns: Option<(u32, usize)>,
    /// The press in progress.
    press: Option<Press>,
    /// The last click on an icon, for a double-click.
    last_click: Option<(Instant, u32, Point)>,
    /// The icon under the pointer.
    pub(crate) hover: Option<u32>,
}

/// The move back to tiles, while it runs: it draws the tiles' rectangles
/// growing from the squares, over a canvas with no tiles.
#[derive(Debug, Clone)]
pub(crate) struct Leaving {
    moving: Move,
}

impl CanvasInput {
    /// True while icons view is shown, its move to icons included.
    pub fn in_icons_view(&self) -> bool {
        self.icons.is_some()
    }

    /// The icon scale while icons view is shown.
    pub fn icon_scale(&self) -> Option<f32> {
        self.icons.as_ref().map(|icons| icons.camera.zoom)
    }

    /// True while the change between the two views moves.
    pub fn icons_moving(&self) -> bool {
        self.icons.as_ref().is_some_and(|icons| icons.moving.is_some()) || self.leaving.is_some()
    }

    /// When the move needs its next frame, if one runs. A map that came
    /// after the zoom passed the edge (the host builds it as the camera
    /// goes out) wakes the canvas at once, so icons view opens without
    /// waiting for the next event.
    pub(super) fn icons_due(&self, model: &CanvasModel<'_>) -> Option<Instant> {
        let late = self.icons.is_none() && self.camera.zoom < icons_edge() && model.icons_offered();
        if late {
            return self.last_now;
        }
        self.icons_moving()
            .then(|| self.last_now.map(|now| now + MOVE_FRAME))
            .flatten()
    }
}

impl CanvasModel<'_> {
    /// True where icons view can be shown: a patch's canvas with an icon
    /// map, and not a panel (zoom-to-icons.md, rule 25).
    fn icons_offered(&self) -> bool {
        self.icons.is_some() && !self.is_panel() && !self.larger
    }

    /// Ends a move that has run its time, at `now`.
    fn settle_icons(&self, state: &mut CanvasInput, now: Instant, out: &mut Reaction) {
        if let Some(icons) = state.icons.as_mut()
            && icons.moving.as_ref().is_some_and(|m| m.over(now))
        {
            icons.moving = None;
            out.redraw();
        }
        if state.leaving.as_ref().is_some_and(|leaving| leaving.moving.over(now)) {
            state.leaving = None;
            out.redraw();
        }
    }

    /// Handles `event` while icons view is shown. Returns false for what
    /// goes on to the tiles' own handling: Tab, Escape, and what the canvas
    /// does with no pointer or key.
    pub(super) fn icons_event(
        &self,
        state: &mut CanvasInput,
        event: Option<&Event>,
        pointer: Option<Point>,
        bounds: Rect,
        now: Instant,
        out: &mut Reaction,
    ) -> bool {
        self.settle_icons(state, now, out);
        if state.icons.is_none() {
            return false;
        }
        let Some(map) = self.icons.filter(|_| self.icons_offered()) else {
            // The map went, or the canvas became a panel: back to tiles at
            // once.
            self.leave_icons(state, None, tiles_edge(), bounds, now, false, out);
            return false;
        };
        let over = pointer.is_some_and(|at| bounds.contains(at));
        let screen = relative(pointer, bounds);
        // Any input ends a move that runs, so nothing is half done.
        if let (Some(icons), Some(Event::Pointer(_) | Event::Key(_))) = (state.icons.as_mut(), event)
            && icons.moving.take().is_some()
        {
            out.redraw();
        }
        let Some(event) = event else { return false };
        match event {
            Event::Key(KeyEvent::ModifiersChanged(modifiers)) => {
                state.set_modifiers(*modifiers, now);
                false
            }
            Event::Key(KeyEvent::Pressed { key, modifiers, .. }) => {
                self.icons_key(state, map, key, *modifiers, screen.filter(|_| over), bounds, now, out)
            }
            Event::Pointer(PointerEvent::Scrolled(delta)) if over => {
                let Some(screen) = screen else { return true };
                let icons = state.icons.as_mut().expect("icons view is shown");
                match *delta {
                    ScrollDelta::Lines { y, .. } => icons.camera.zoom_at(screen, ZOOM_STEP.powf(y)),
                    ScrollDelta::Pixels { x, y } => {
                        if state.modifiers.shortcut() || state.modifiers.control {
                            icons.camera.zoom_at(screen, (y * 0.01).exp());
                        } else {
                            icons.camera.pan(Vector::new(x, y));
                        }
                    }
                }
                self.after_icon_zoom(state, map, Some(screen), bounds, now, out);
                out.redraw();
                out.take();
                true
            }
            Event::Pointer(PointerEvent::Pressed(PointerButton::Left)) if over => {
                let Some(screen) = screen else { return true };
                let icons = state.icons.as_mut().expect("icons view is shown");
                let icon = map.hit(icons.camera.to_world(screen), self.in_scene());
                icons.press = Some(Press {
                    last: screen,
                    start: screen,
                    icon,
                    panned: false,
                });
                state.keyed = false;
                out.take();
                true
            }
            Event::Pointer(PointerEvent::Pressed(_)) if over => {
                out.take();
                true
            }
            Event::Pointer(PointerEvent::Pressed(_)) => {
                state.focus.clear();
                false
            }
            Event::Pointer(PointerEvent::Moved) => {
                let icons = state.icons.as_mut().expect("icons view is shown");
                if let (Some(press), Some(screen)) = (icons.press.as_mut(), screen) {
                    if press.panned || press.start.distance(screen) > super::CLICK_SLOP {
                        press.panned = true;
                        icons
                            .camera
                            .pan(Vector::new(screen.x - press.last.x, screen.y - press.last.y));
                        out.redraw();
                    }
                    press.last = screen;
                    out.take();
                }
                let hover = screen
                    .filter(|_| over)
                    .and_then(|at| map.hit(icons.camera.to_world(at), self.in_scene()));
                if hover != icons.hover {
                    icons.hover = hover;
                    out.redraw();
                }
                true
            }
            Event::Pointer(PointerEvent::Released(PointerButton::Left)) => {
                let icons = state.icons.as_mut().expect("icons view is shown");
                let Some(press) = icons.press.take() else { return true };
                if press.panned {
                    // A drag pans icons view's own camera; the tiles'
                    // camera, the one the app keeps, has not moved, so
                    // nothing is sent.
                    out.take();
                    return true;
                }
                match press.icon {
                    Some(module) => {
                        let twice = icons.last_click.is_some_and(|(at, last, point)| {
                            last == module
                                && now.saturating_duration_since(at) < DOUBLE_CLICK
                                && point.distance(press.start) < DOUBLE_CLICK_SLOP
                        });
                        icons.last_click = Some((now, module, press.start));
                        if twice {
                            icons.last_click = None;
                            self.open_icon(state, module, bounds, now, out);
                        } else {
                            self.click_icon(state, module, out);
                        }
                    }
                    None => {
                        icons.last_click = None;
                        if !self.selection.is_empty() {
                            out.emit(CanvasEvent::Select(Vec::new()));
                        }
                    }
                }
                out.redraw();
                out.take();
                true
            }
            Event::Pointer(PointerEvent::LeftWindow | PointerEvent::Lost) => {
                let icons = state.icons.as_mut().expect("icons view is shown");
                icons.press = None;
                if icons.hover.take().is_some() {
                    out.redraw();
                }
                true
            }
            Event::Pointer(_) => true,
            _ => false,
        }
    }

    /// A click on an icon selects it, or with Shift or Cmd (Ctrl) adds it
    /// to the selection or takes it out, as on a tile.
    fn click_icon(&self, state: &CanvasInput, module: u32, out: &mut Reaction) {
        let adds = state.modifiers.shift || state.modifiers.shortcut();
        let selection: Vec<u32> = if adds {
            let mut chosen = self.selection.clone();
            if !chosen.remove(&module) {
                chosen.insert(module);
            }
            chosen.into_iter().collect()
        } else {
            vec![module]
        };
        out.emit(CanvasEvent::Select(selection));
    }

    /// Goes back to tiles at the Full step with `module` selected, in
    /// view, and its first control focused: Enter, or a double-click on
    /// its icon.
    fn open_icon(&self, state: &mut CanvasInput, module: u32, bounds: Rect, now: Instant, out: &mut Reaction) {
        out.emit(CanvasEvent::SelectByKey(module));
        // At the Full step at least, so the module's controls are drawn and
        // in the accessibility tree, and the keys go on to them.
        let zoom = self.style.detail_zooms().full.max(tiles_edge());
        self.leave_icons(state, Some(module), zoom, bounds, now, true, out);
        if let Some(tile) = self.scene.module(module) {
            let view = Rect::new(Point::ORIGIN, bounds.size());
            if let Some(camera) = reveal_clear_of(state.camera, tile.bounds(), tile.bounds(), view, None) {
                state.camera = camera;
                out.emit(CanvasEvent::Camera(state.camera));
            }
            // Its first control has the keys; a module with none keeps
            // them on its tile, which the selection gives it.
            if let Some(&first) = super::panel_input::focusable(&tile.panel).first() {
                state.focus.set(module, first, true);
            }
        }
    }

    /// A key while icons view is shown. Returns false for a key the tiles'
    /// own handling takes: Tab, Escape, and the rest.
    #[expect(
        clippy::too_many_arguments,
        reason = "a key handler reads the event, the view, and the time, and writes the reaction"
    )]
    fn icons_key(
        &self,
        state: &mut CanvasInput,
        map: &IconMap,
        key: &Key,
        modifiers: Modifiers,
        pointer: Option<Point>,
        bounds: Rect,
        now: Instant,
        out: &mut Reaction,
    ) -> bool {
        if let Some(zoom) = handle::zoom_key(key, modifiers) {
            let at = self.icons_anchor_screen(state, map, pointer, bounds);
            match zoom {
                handle::ZoomKey::Frame => self.frame_icons(state, map, bounds, now, out),
                handle::ZoomKey::Actual => {
                    let anchor = self.icons_anchor(state, map, pointer, bounds);
                    self.leave_icons(state, anchor, 1.0, bounds, now, true, out);
                }
                handle::ZoomKey::In | handle::ZoomKey::Out => {
                    let factor = if zoom == handle::ZoomKey::In {
                        ZOOM_STEP
                    } else {
                        1.0 / ZOOM_STEP
                    };
                    let icons = state.icons.as_mut().expect("icons view is shown");
                    icons.camera.zoom_at(at, factor);
                    self.after_icon_zoom(state, map, pointer, bounds, now, out);
                }
            }
            out.redraw();
            out.take();
            return true;
        }
        let plain = modifiers == Modifiers::NONE;
        let side = match key {
            Key::Left if plain => Some(Side::Left),
            Key::Right if plain => Some(Side::Right),
            Key::Up if plain => Some(Side::Up),
            Key::Down if plain => Some(Side::Down),
            _ => None,
        };
        if let Some(side) = side {
            let from = self.icons_focus(state, map, bounds);
            let next = match from {
                Some(from) if self.selection.contains(&from) => map.next(from, side, self.in_scene()),
                // Nothing has the keys yet: the first arrow takes the one
                // nearest the middle.
                _ => from,
            };
            if let Some(next) = next {
                out.emit(CanvasEvent::SelectByKey(next));
                self.reveal_icon(state, map, next, bounds, out);
            }
            out.redraw();
            out.take();
            return true;
        }
        match key {
            Key::Enter if plain => {
                if let Some(module) = self
                    .icons_focus(state, map, bounds)
                    .filter(|m| self.selection.contains(m))
                {
                    self.open_icon(state, module, bounds, now, out);
                    out.redraw();
                    out.take();
                }
                true
            }
            Key::Delete | Key::Backspace if plain && !self.selection.is_empty() => {
                self.emit(out, CanvasEvent::Delete(self.selection.iter().copied().collect()));
                out.take();
                true
            }
            Key::Character('a') if modifiers.shortcut() => {
                self.emit(
                    out,
                    CanvasEvent::Select(
                        map.icons
                            .iter()
                            .map(|icon| icon.module)
                            .filter(|&module| self.in_scene()(module))
                            .collect(),
                    ),
                );
                out.take();
                true
            }
            // Paste goes to tiles first, where the new tiles are placed.
            Key::Character('v') if modifiers.shortcut() => {
                let anchor = self.icons_anchor(state, map, pointer, bounds);
                self.leave_icons(state, anchor, tiles_edge(), bounds, now, false, out);
                false
            }
            // Tab, `[` and `]`, Escape, and the shortcuts go on as in tiles.
            _ => false,
        }
    }

    /// Which modules icons view acts on: those still in the scene. A map
    /// built before a delete still holds the deleted module until the new
    /// map comes, and a click or a key must not reach it.
    fn in_scene(&self) -> impl Fn(u32) -> bool + '_ {
        |module| self.scene.module(module).is_some()
    }

    /// The module the keys are on in icons view: the one selected tile,
    /// else the one nearest the middle of the view.
    fn icons_focus(&self, state: &CanvasInput, map: &IconMap, bounds: Rect) -> Option<u32> {
        let mut selected = self.selection.iter();
        if let (Some(&one), None) = (selected.next(), selected.next())
            && map.icon(one).is_some()
        {
            return Some(one);
        }
        let icons = state.icons.as_ref()?;
        let middle = icons
            .camera
            .to_world(Point::new(bounds.width / 2.0, bounds.height / 2.0));
        map.nearest_to(middle, self.in_scene())
    }

    /// Pans icons view the least that shows `module`'s icon and its name.
    fn reveal_icon(&self, state: &mut CanvasInput, map: &IconMap, module: u32, bounds: Rect, out: &mut Reaction) {
        let (Some(icon), Some(icons)) = (map.icon(module), state.icons.as_mut()) else {
            return;
        };
        let mut rect = icon.square;
        if let Some((top, _)) = icon.name.first() {
            let up = rect.y - (top.y - map.text_size);
            rect = Rect::new(Point::new(rect.x, rect.y - up), Size::new(rect.width, rect.height + up));
        }
        let view = Rect::new(Point::ORIGIN, bounds.size());
        if let Some(camera) = reveal_clear_of(icons.camera, rect, rect, view, None) {
            icons.camera = camera;
            out.redraw();
        }
    }

    /// The module that stays in place through a change (rule 15): under
    /// the pointer or the nearest to it; from the keyboard, the focused
    /// one, then the selected one, then the one nearest the middle.
    fn icons_anchor(&self, state: &CanvasInput, map: &IconMap, pointer: Option<Point>, bounds: Rect) -> Option<u32> {
        let icons = state.icons.as_ref()?;
        if let Some(at) = pointer {
            return map.nearest_to(icons.camera.to_world(at), self.in_scene());
        }
        self.icons_focus(state, map, bounds)
    }

    /// The point on screen a zoom key holds still in icons view: the
    /// pointer, else the anchor's middle, else the view's.
    fn icons_anchor_screen(&self, state: &CanvasInput, map: &IconMap, pointer: Option<Point>, bounds: Rect) -> Point {
        let middle = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        pointer.unwrap_or_else(|| {
            let icons = state.icons.as_ref().expect("icons view is shown");
            self.icons_anchor(state, map, None, bounds)
                .and_then(|module| map.icon(module))
                .map_or(middle, |icon| icons.camera.to_screen(icon.square.center()))
        })
    }

    /// After a zoom in icons view: the tiles' camera follows the icon
    /// scale, and past 110% the view goes back to tiles at the zoom the
    /// scale stands for (rule 14).
    fn after_icon_zoom(
        &self,
        state: &mut CanvasInput,
        map: &IconMap,
        pointer: Option<Point>,
        bounds: Rect,
        now: Instant,
        out: &mut Reaction,
    ) {
        let scale = state.icons.as_ref().map_or(1.0, |icons| icons.camera.zoom);
        state.camera.zoom = scale * icons_edge();
        if state.camera.zoom > tiles_edge() {
            // The tiles take the zoom asked for, so a wide pinch or a fast
            // wheel lands where it would have without icons view.
            let anchor = self.icons_anchor(state, map, pointer, bounds);
            let zoom = state.camera.zoom.min(crate::MAX_ZOOM);
            self.leave_icons(state, anchor, zoom, bounds, now, true, out);
        } else {
            out.emit(CanvasEvent::Camera(state.camera));
        }
    }

    /// F or Home in icons view: the patch's tiles framed when they fit at
    /// the edge on the way out, else the whole map, never over 100%.
    fn frame_icons(&self, state: &mut CanvasInput, map: &IconMap, bounds: Rect, now: Instant, out: &mut Reaction) {
        let mut tiles = state.camera;
        if let Some(world) = self.scene.bounds() {
            tiles.frame(world, bounds.size());
        }
        if tiles.zoom >= icons_edge() {
            self.leave_icons(state, None, tiles.zoom, bounds, now, true, out);
            state.camera = tiles;
            out.emit(CanvasEvent::Camera(state.camera));
            return;
        }
        if let Some(icons) = state.icons.as_mut() {
            icons.camera = fit_map(map, bounds.size());
            state.camera.zoom = icons.camera.zoom * icons_edge();
        }
        out.emit(CanvasEvent::Camera(state.camera));
    }

    /// Goes from tiles to icons when the tiles' zoom is past the edge on
    /// the way out and the app has given the map. `pointer` is the pointer
    /// on the canvas, for the anchor.
    pub(super) fn follow_icons(
        &self,
        state: &mut CanvasInput,
        pointer: Option<Point>,
        bounds: Rect,
        now: Instant,
        out: &mut Reaction,
    ) {
        if state.icons.is_some() || state.camera.zoom >= icons_edge() || !self.icons_offered() {
            return;
        }
        let Some(map) = self.icons else { return };
        self.enter_icons(state, map, pointer, bounds, now, out);
    }

    /// F or Home in tiles view: true when the patch does not fit at the
    /// edge on the way out, after going to icons view with the map fitted.
    pub(super) fn frame_into_icons(
        &self,
        state: &mut CanvasInput,
        bounds: Rect,
        now: Instant,
        out: &mut Reaction,
    ) -> bool {
        let Some(map) = self.icons.filter(|_| self.icons_offered()) else {
            return false;
        };
        let Some(world) = self.scene.bounds() else { return false };
        let mut tiles = state.camera;
        tiles.frame(world, bounds.size());
        if tiles.zoom >= icons_edge() {
            return false;
        }
        self.enter_icons(state, map, None, bounds, now, out);
        if let Some(icons) = state.icons.as_mut() {
            icons.camera = fit_map(map, bounds.size());
            state.camera.zoom = icons.camera.zoom * icons_edge();
            // The move ends where the fitted map is.
            if let Some(moving) = icons.moving.as_mut() {
                for (rect, icon) in moving.rects.iter_mut().zip(&map.icons) {
                    rect.1 = screen_rect(&icons.camera, icon.square);
                }
            }
        }
        true
    }

    /// Goes to icons view at an icon scale that matches the tiles' zoom,
    /// with the anchor in place (rules 13 to 16, 18 and 19).
    fn enter_icons(
        &self,
        state: &mut CanvasInput,
        map: &IconMap,
        pointer: Option<Point>,
        bounds: Rect,
        now: Instant,
        out: &mut Reaction,
    ) {
        let scale = (state.camera.zoom / icons_edge()).min(1.0);
        // The anchor: under the pointer, or the nearest; from the keyboard,
        // the focused module, the selected one, the one nearest the middle.
        let held = state.focus.control();
        let anchor = match pointer {
            Some(at) => self.nearest_tile(state.camera.to_world(at)),
            None => held
                .map(|(module, _)| module)
                .or(self.focused_tile)
                .or_else(|| {
                    let mut selected = self.selection.iter();
                    match (selected.next(), selected.next()) {
                        (Some(&one), None) => Some(one),
                        _ => None,
                    }
                })
                .or_else(|| {
                    let middle = state
                        .camera
                        .to_world(Point::new(bounds.width / 2.0, bounds.height / 2.0));
                    self.nearest_tile(middle)
                }),
        };
        let mut camera = Camera {
            origin: Point::ORIGIN,
            zoom: scale,
        };
        match anchor.and_then(|module| Some((self.scene.module(module)?, map.icon(module)?))) {
            Some((tile, icon)) => {
                let on_screen = state.camera.to_screen(tile.bounds().center());
                let c = icon.square.center();
                camera.origin = Point::new(c.x - on_screen.x / scale, c.y - on_screen.y / scale);
            }
            None => camera.centre(map.bounds().center(), bounds.size()),
        }
        slide_into_view(&mut camera, map, bounds.size());
        let rects = (!self.reduced_motion).then(|| {
            map.icons
                .iter()
                .filter_map(|icon| {
                    let tile = self.scene.module(icon.module)?;
                    let from = screen_rect(&state.camera, tile.bounds());
                    Some((from, screen_rect(&camera, icon.square)))
                })
                .collect()
        });
        // A tile's press ends first, through the release path a lost window
        // takes: a held button or a Keys key is let go, and a drag or an
        // edit group ends, since its control is no longer drawn.
        self.release_pointer_hold(state, out);
        self.release_every_key_hold(state, out);
        self.end_gestures(state, out);
        self.end_edit_group(out, false);
        state.interaction = Interaction::Idle;
        // The focus goes to the module's icon, and comes back to the part
        // on the way in (rule 18).
        if let Some((module, _)) = held {
            out.emit(CanvasEvent::SelectByKey(module));
        }
        state.focus.clear();
        state.leaving = None;
        state.icons = Some(IconsView {
            camera,
            moving: rects.map(|rects| Move { start: now, rects }),
            returns: held,
            press: None,
            last_click: None,
            hover: None,
        });
        state.camera.zoom = scale * icons_edge();
        out.emit(CanvasEvent::Camera(state.camera));
        out.emit(CanvasEvent::IconsView(true));
        out.redraw();
    }

    /// Goes back to tiles at `zoom`, with `anchor` in place (rules 13 to
    /// 18). With `moves` false, or with reduced motion, at once.
    #[expect(
        clippy::too_many_arguments,
        reason = "the camera move's target, timing, and reaction, each from the caller"
    )]
    pub(super) fn leave_icons(
        &self,
        state: &mut CanvasInput,
        anchor: Option<u32>,
        zoom: f32,
        bounds: Rect,
        now: Instant,
        moves: bool,
        out: &mut Reaction,
    ) {
        let Some(icons) = state.icons.take() else { return };
        let mut tiles = Camera {
            origin: state.camera.origin,
            zoom,
        };
        let anchor = anchor.or_else(|| {
            let map = self.icons?;
            let middle = icons
                .camera
                .to_world(Point::new(bounds.width / 2.0, bounds.height / 2.0));
            map.nearest_to(middle, self.in_scene())
        });
        let placed = anchor.and_then(|module| {
            let icon = self.icons?.icon(module)?;
            let tile = self.scene.module(module)?;
            Some((icon.square.center(), tile.bounds().center()))
        });
        match placed {
            Some((icon, tile)) => {
                let on_screen = icons.camera.to_screen(icon);
                tiles.origin = Point::new(tile.x - on_screen.x / zoom, tile.y - on_screen.y / zoom);
            }
            None => {
                if let Some(world) = self.scene.bounds() {
                    tiles.centre(world.center(), bounds.size());
                }
            }
        }
        if moves
            && !self.reduced_motion
            && let Some(map) = self.icons
        {
            let rects = map
                .icons
                .iter()
                .filter_map(|icon| {
                    let tile = self.scene.module(icon.module)?;
                    Some((
                        screen_rect(&icons.camera, icon.square),
                        screen_rect(&tiles, tile.bounds()),
                    ))
                })
                .collect();
            state.leaving = Some(Leaving {
                moving: Move { start: now, rects },
            });
        }
        state.camera = tiles;
        // The part that had the keys has them again, if its module still
        // does (rule 18).
        if let Some((module, widget)) = icons.returns
            && self.focused_tile.is_none_or(|tile| tile == module)
            && self.selection.len() <= 1
            && self.selection.iter().all(|&selected| selected == module)
        {
            state.focus.set(module, widget, true);
        }
        out.emit(CanvasEvent::Camera(state.camera));
        out.emit(CanvasEvent::IconsView(false));
        out.redraw();
    }

    /// The tile whose middle is nearest `world`.
    fn nearest_tile(&self, world: Point) -> Option<u32> {
        self.scene
            .modules()
            .iter()
            .min_by(|a, b| {
                a.bounds()
                    .center()
                    .distance(world)
                    .total_cmp(&b.bounds().center().distance(world))
            })
            .map(|module| module.id)
    }

    /// Pans the least that shows the icon the keys reached, for a focus
    /// that moved by a key or a focus request.
    pub(super) fn reveal_in_icons(&self, state: &mut CanvasInput, module: u32, bounds: Rect, out: &mut Reaction) {
        if let Some(map) = self.icons {
            self.reveal_icon(state, map, module, bounds, out);
        }
    }

    /// What the renderer draws in icons view, or during the move back to
    /// tiles: `None` in tiles view.
    pub(super) fn icons_frame(&self, state: &CanvasInput, size: Size, cache: &FrameCache) -> Option<CanvasFrame> {
        let now = state.last_now?;
        let empty = || Arc::new(Geometry::default());
        let screen = Camera::default();
        let style = self.style;
        // The squares of a move at `now`, placed by `place`, at `seen` of
        // their opacity.
        let squares = |moving: &Move, place: &dyn Fn(Rect) -> Rect, seen: f32| {
            let fill = |colour: kudelma_ui_core::Color| colour.faded(seen);
            let t = moving.done(now);
            let mut overlay = Overlay::default();
            for (from, to) in &moving.rects {
                let rect = Rect::new(
                    Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t),
                    Size::new(
                        from.width + (to.width - from.width) * t,
                        from.height + (to.height - from.height) * t,
                    ),
                );
                let radius = style.canvas.tile.radius + (style.picture.radius - style.canvas.tile.radius) * t;
                overlay.shapes.push(Shape::new(
                    place(rect),
                    radius,
                    fill(style.surfaces.tile),
                    fill(style.surfaces.tile_edge),
                    style.canvas.map.tile_edge,
                ));
            }
            overlay
        };
        let moving = |moving: &Move| squares(moving, &|rect| rect, 1.0);
        let frame = |geometry, overlay, camera| CanvasFrame {
            geometry,
            controls: None,
            traces: None,
            data: None,
            overlay,
            bars: Vec::new(),
            camera,
            paint: PaintList::default(),
            background: style.surfaces.canvas,
            grid: crate::gpu::GridDots::none(),
        };
        if let Some(leaving) = state.leaving.as_ref() {
            return Some(frame(empty(), moving(&leaving.moving), screen));
        }
        let icons = state.icons.as_ref()?;
        let fade = icons.moving.as_ref().map(|m| (m, m.fade(now)));
        if let Some((m, None)) = fade {
            return Some(frame(empty(), moving(m), screen));
        }
        let map = self.icons?;
        let key = crate::gpu::BuildKey::new(map.key, ICONS_GENERATION, Steps::default(), self.style_key);
        let geometry = {
            let mut kept = cache.icons.borrow_mut();
            match kept.as_ref() {
                Some(g) if g.key == key => g.clone(),
                _ => {
                    let geometry = Arc::new(map.geometry(self.style, key));
                    cache
                        .built
                        .set(u32::try_from(geometry.shapes.len()).unwrap_or(u32::MAX));
                    *kept = Some(geometry.clone());
                    geometry
                }
            }
        };
        let overlay = match fade {
            // The map under a cover in the canvas colour that clears, with
            // the moving squares over it, fading out as they land.
            Some((m, Some(faded))) => {
                let camera = icons.camera;
                let clear = 1.0 - faded;
                let place = |rect: Rect| Rect::new(camera.to_world(rect.position()), rect.size() * (1.0 / camera.zoom));
                let mut overlay = squares(m, &place, clear);
                let canvas = style.surfaces.canvas;
                let cover = Shape::new(
                    camera.visible(size).expand(1.0),
                    0.0,
                    canvas.faded(clear),
                    kudelma_ui_core::Color::TRANSPARENT,
                    0.0,
                );
                overlay.shapes.insert(0, cover);
                overlay
            }
            _ => self.icons_overlay(state, map, size),
        };
        Some(frame(geometry, overlay, icons.camera))
    }

    /// The marks over icons view: the selected icons' edges, the focus
    /// ring, and the hovered icon's edge, each its token's width on screen.
    fn icons_overlay(&self, state: &CanvasInput, map: &IconMap, _size: Size) -> Overlay {
        let mut overlay = Overlay::default();
        let Some(icons) = state.icons.as_ref() else {
            return overlay;
        };
        let p = self.style;
        let px = 1.0 / icons.camera.zoom;
        let radius = p.picture.radius;
        if let Some(hover) = icons.hover.and_then(|module| map.icon(module))
            && !self.selection.contains(&hover.module)
        {
            overlay.shapes.push(overlay::marks::ring(
                hover.square,
                radius,
                (p.canvas.selection.edge * px).max(p.canvas.map.tile_edge),
                p.surfaces.text_dim,
            ));
        }
        for icon in map.icons.iter().filter(|icon| self.selection.contains(&icon.module)) {
            overlay.shapes.push(overlay::marks::ring(
                icon.square,
                radius,
                (p.canvas.selection.edge * px).max(p.canvas.map.tile_edge),
                p.roles.selection,
            ));
        }
        if let Some(icon) = self.focused_tile.and_then(|module| map.icon(module)) {
            let reach = (p.chrome.focus.gap + p.chrome.focus.width) * px;
            overlay.shapes.push(overlay::marks::ring(
                icon.square.expand(reach),
                radius + reach,
                p.chrome.focus.width * px,
                p.roles.focus,
            ));
        }
        overlay
    }

    /// Paints icons view's icons and names, and the hovered or focused
    /// icon's whole name. True when icons view is shown, so the tiles'
    /// text is not painted.
    pub(super) fn paint_icons(&self, state: &CanvasInput, bounds: Rect, painter: &mut dyn TextPainter) -> bool {
        if state.leaving.is_some() {
            return true;
        }
        let Some(icons) = state.icons.as_ref() else {
            return false;
        };
        // Nothing is painted while the move runs, and what is painted
        // fades in over its end.
        let faded = match icons.moving.as_ref() {
            Some(m) => match state.last_now.and_then(|now| m.fade(now)) {
                Some(faded) => faded,
                None => return true,
            },
            None => 1.0,
        };
        let seen = |colour: kudelma_ui_core::Color| colour.faded(faded);
        let Some(map) = self.icons else { return true };
        let camera = icons.camera;
        let scale = camera.zoom;
        let p = self.style;
        let to = |at: Point| {
            let s = camera.to_screen(at);
            Point::new(bounds.x + s.x, bounds.y + s.y)
        };
        let visible = camera.visible(bounds.size());
        for icon in map.icons.iter().filter(|icon| icon.square.intersects(visible)) {
            let Some((rect, (stroke, fill))) = icon.icon else {
                continue;
            };
            painter.icon(&IconRun {
                icon: VectorIcon { stroke, fill },
                grid: kudelma_style::Icons::GRID,
                rect: Rect::new(to(rect.position()), rect.size() * scale),
                stroke: p.picture.icon_stroke * scale,
                colour: seen(p.icons.colour),
                clip: bounds,
            });
        }
        // Names are never drawn under their size at 100% (rule 11).
        let text = TextStyle {
            size: map.text_size * scale,
            line_height: p.type_scale.line_height,
            weight: kudelma_ui::paint::Weight::Regular,
        };
        if scale >= 1.0 {
            for icon in map.icons.iter().filter(|icon| icon.square.intersects(visible)) {
                self.paint_icon_name(icon, &to, text, (scale, faded), bounds, painter);
            }
        }
        // The hovered icon's whole name, else the focused one's, in a box
        // above its square.
        let shown = icons
            .hover
            .or(self.focused_tile)
            .filter(|_| icons.moving.is_none())
            .and_then(|module| map.icon(module));
        if let Some(icon) = shown {
            let hover = &p.canvas.hover;
            let style = TextStyle {
                size: hover.text,
                line_height: p.type_scale.line_height,
                weight: kudelma_ui::paint::Weight::Regular,
            };
            let title = icon.with_choice(&icon.title);
            let measured = painter.measure(&title, style, None);
            let size = Size::new(
                measured.width.ceil() + 2.0 * hover.padding,
                measured.height.ceil() + 2.0 * hover.padding,
            );
            let square = screen_rect(&camera, icon.square);
            let anchor = Rect::new(Point::new(bounds.x + square.x, bounds.y + square.y), square.size());
            let at = crate::hover::place(size, anchor, bounds, p);
            painter.begin_layer(bounds);
            painter.quad(Quad {
                relief: Default::default(),
                angle: 0.0,
                rect: Rect::new(at, size),
                fill: p.surfaces.tile,
                border: p.surfaces.tile_edge,
                border_width: hover.border,
                radius: hover.radius,
            });
            painter.text(&TextRun {
                text: &title,
                anchor: Point::new(at.x + hover.padding, at.y + hover.padding),
                bounds: measured,
                align: Align::Left,
                vertical: Vertical::Top,
                style,
                wrap: false,
                colour: p.surfaces.text,
                clip: bounds,
            });
            painter.end_layer();
        }
        true
    }

    /// Paints one icon's name, line by line, each over a box in the canvas
    /// colour so a line behind it still lets it read (rule 12).
    fn paint_icon_name(
        &self,
        icon: &IconTile,
        to: &dyn Fn(Point) -> Point,
        text: TextStyle,
        (scale, faded): (f32, f32),
        bounds: Rect,
        painter: &mut dyn TextPainter,
    ) {
        let p = self.style;
        let seen = |colour: kudelma_ui_core::Color| colour.faded(faded);
        let room = (icon.square.width + p.picture.column_gap) * scale;
        for (at, line) in &icon.name {
            let base = to(*at);
            let size = painter.measure(line, text, None);
            let pad = p.picture.name_pad * scale;
            let rect = Rect::new(
                Point::new(base.x - size.width / 2.0 - pad, base.y - size.height - pad / 2.0),
                Size::new(size.width + 2.0 * pad, size.height + pad),
            );
            painter.quad(Quad::filled(rect, seen(p.surfaces.canvas), pad));
            painter.text(&TextRun {
                text: line,
                anchor: Point::new(base.x, base.y - size.height),
                // A name wider than its column runs past it, centred: the
                // layout keeps it off its neighbours (rule 5).
                bounds: Size::new(room.max(size.width.ceil() + 1.0), size.height),
                align: Align::Center,
                vertical: Vertical::Top,
                style: text,
                wrap: false,
                colour: seen(p.surfaces.text),
                clip: bounds,
            });
        }
    }
}

/// The generation the icons' build keys carry, apart from the scene's.
const ICONS_GENERATION: u64 = 0x1C0;

/// `world` as `camera` puts it on screen.
fn screen_rect(camera: &Camera, world: Rect) -> Rect {
    Rect::new(camera.to_screen(world.position()), world.size() * camera.zoom)
}

/// The camera that shows all of `map` in a view of `size`, never over 100%.
fn fit_map(map: &IconMap, size: Size) -> Camera {
    let zoom = (size.width / map.size.width.max(1.0))
        .min(size.height / map.size.height.max(1.0))
        .clamp(MIN_ZOOM, 1.0);
    let mut camera = Camera {
        origin: Point::ORIGIN,
        zoom,
    };
    camera.centre(map.bounds().center(), size);
    camera
}

/// When the whole map fits in the view at the camera's zoom, slides the
/// camera only as far as it must to show all of it (rule 15).
fn slide_into_view(camera: &mut Camera, map: &IconMap, size: Size) {
    let (width, height) = (size.width / camera.zoom, size.height / camera.zoom);
    if map.size.width > width || map.size.height > height {
        return;
    }
    camera.origin.x = camera.origin.x.clamp(map.size.width - width, 0.0);
    camera.origin.y = camera.origin.y.clamp(map.size.height - height, 0.0);
}

#[cfg(test)]
mod tests;
