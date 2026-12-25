//! The patch canvas's input, as plain code with no UI toolkit in it.
//!
//! [`CanvasInput`] is the canvas's widget state, the part that lasts: the
//! camera, what the pointer is on, the drag in progress, and keyboard
//! focus. [`CanvasModel`] is its view model, what the app shows this
//! frame: the scene, the selection, and the values. A driver hands
//! `CanvasInput::handle` one event from `kudelma-ui-core` at a time, with the
//! [`Moment`] it arrived in, and gets back a
//! [`Reaction`](crate::Reaction): the messages to report as
//! [`CanvasEvent`]s, whether the input was used, and whether to redraw.
//! `CanvasInput::next_deadline` says when the canvas next needs to wake
//! with no input.
//!
//! The driver is the app's `kudelma-ui` custom element (`kudelma-app/src/canvas.rs`),
//! which hands it the element's events and moments.

use crate::camera::Camera;
use crate::controls::{
    ArmedInFocus, PanelValues, RangeGrab, ValueDrag, armed_in_focus, arrow_step, focus_ring, range_bar_at, range_cell,
    range_handle, range_nearest, range_part, xy_area, xy_bar_at, xy_edge_ring, xy_nearest_edge, xy_position, xy_throw,
};
use crate::draft::{DraftSubmit, TypedDraft};
use crate::gpu::{Cable, Overlay};
use crate::hover::{HoverTarget, HoverTimer};
use crate::reaction::Reaction;
use crate::scene::{
    AppList, GRID, HEADER, Hit, HoverText, PORT_HIT_RADIUS, PortRef, Scene, TILE_WIDTH, WidgetView, WidgetViewKind,
};
use crate::tile_text::{self, LABEL_SIZE, TITLE_SIZE, TextKind};
use crate::trace::ScopeTraces;
use kudelma_style::{DARK, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{
    Color, Cursor, Event, Key, KeyEvent, Modifiers, Point, PointerButton, PointerEvent, Rect, ScrollDelta, Size, Vector,
};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

mod crossing_input;
mod crossing_keys;
mod curve_input;
mod curve_keys;
mod drag_cancel;
mod event;
mod expose_hint;
mod face_input;
mod focus;
mod frame;
mod grid_input;
mod grid_keys;
mod grid_scroll;
mod handle;
mod hover_text;
mod icons;
mod keys_input;
mod map;
mod overlay;
mod paint;
mod panel_bars;
mod panel_edit;
mod panel_host;
mod panel_input;
mod select_popup;
mod spin_keys;
mod typed_field;
pub use map::{MapGraph, MapLine, MapLineKind, MapView};

pub use crossing_keys::{
    GRAB_HINT as CROSSING_GRAB_HINT, KEYS_HINT as CROSSING_KEYS_HINT, LEARN_HINT as CROSSING_LEARN_HINT,
    POINTER_HINT as CROSSING_HINT,
};
pub use curve_input::CurvePart;
pub use curve_keys::{
    CURVE_BEND_STEP, CURVE_POINT_STEP, POINT_GRAB_HINT, POINT_KEYS_HINT, SEGMENT_GRAB_HINT, SEGMENT_KEYS_HINT,
};
pub use event::{BrowserPlacement, CanvasEvent, ControlPart, CurveEdit, FocusedCell, FocusedCurve, GridEdit};
pub use expose_hint::HINT_DELAY;
pub use frame::FrameCache;
pub use grid_input::{
    BOTH_HINT, BOTH_SCROLL_HINT, CHORD_HINT, CHORD_SCROLL_HINT, GATE_HINT, GATE_SCROLL_HINT, KEYS_LEARN_HINT,
    VALUE_HINT, VALUE_SCROLL_HINT,
};
pub use grid_keys::{
    BOTH_KEYS_HINT, GATE_KEYS_HINT, GRAB_HINT, REPEAT_GRAB_HINT, VALUE_KEYS_HINT, grab_hint, grid_value_step,
};
pub use grid_scroll::{ARROW_WAIT, REDUCED_SCROLL_STEP, SCROLL_HINT, SCROLL_STEP, SCROLLS_TAIL, THUMB_HOVER};
pub use icons::{
    BACK_IN, ICONS_MOVE, IconLine, IconMap, IconStep, IconTile, Side, icons_edge, line_points, tiles_edge,
};
pub use panel_edit::{EditEvent, EditGrab, EditItem, EditKind, PanelEdit, outline_dashes, panel_grip, panel_room};
// What the widget's text drawing needs from the files below.
pub(crate) use overlay::learned_label;
pub(crate) use typed_field::{FIELD_HEIGHT_PX, FIELD_PADDING_PX, FIELD_TEXT_PX, FIELD_WIDTH_PX, typed_reason_bounds};
pub use typed_field::{REPEAT_NOT_A_NUMBER, cell_field_text, cell_field_value, cell_value, cell_value_text};

/// Two presses on the same control within this time reset it.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// How far in screen pixels the pointer may move between the two clicks of
/// a double-click.
const DOUBLE_CLICK_SLOP: f32 = 4.0;
/// How far a right press may move, in screen pixels, and still count as a
/// click that opens the probe menu rather than a pan.
const CLICK_SLOP: f32 = 4.0;
/// Height of a row in the choice popup, in screen pixels: a pointer target.
pub(crate) const SELECT_ROW_PX: f32 = DARK.canvas.select.row;
/// Minimum popup width in screen pixels, so names stay legible zoomed out.
const SELECT_WIDTH_PX: f32 = DARK.canvas.select.width;
/// The smallest zoom where port labels and captions are drawn: the Reduced
/// step's edge. Opening a patch never zooms out past it (#455).
pub const READABLE_ZOOM: f32 = DARK.detail_zooms().reduced;
/// The zoom a patch opens at: the Full step's edge (visual-system.md,
/// Default zoom). Opening a patch and framing it never zoom in past it.
pub const DEFAULT_ZOOM: f32 = DARK.default_zoom();
/// How far one wheel step zooms, and one press of a zoom key: a gesture
/// (visual-system.md, Zoom from the keyboard).
pub const ZOOM_STEP: f32 = 1.15;
/// The least a port's hit radius is on screen, in pixels, at any zoom:
/// how far a press reaches, not a look (visual-system.md, How a jack is
/// drawn).
const PORT_MIN_PX: f32 = 7.0;

/// What MIDI learn mode shows on the canvas. While the canvas has one, a
/// click on a control arms it instead of changing it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LearnView {
    /// The armed control, by module ID and widget index, wherever it shows:
    /// on its module's tile, and on each panel that exposes it.
    pub armed: BTreeSet<(u32, usize)>,
    /// Mapping labels, such as `CC 74`, by module ID and widget index. They
    /// show in place of the control's caption.
    pub labels: BTreeMap<(u32, usize), String>,
    /// Mapping labels of the values of a widget that binds two, by module ID,
    /// widget index, and part. They show in that part's hover text
    /// (midi-learn.md, Making a mapping).
    pub part_labels: BTreeMap<(u32, usize, ControlPart), String>,
}

/// Says why typed text is not a value of a control: module, widget, text.
type TypedCheck<'a> = Box<dyn Fn(u32, usize, &str) -> Result<(), String> + 'a>;

/// The check for the expose tip. See [`CanvasModel::expose_check`].
type ExposeCheck<'a> = Box<dyn Fn(u32, &[usize]) -> bool + 'a>;

/// The canvas's view model: what the canvas shows this frame, as the app
/// gives it. It holds the scene, the selection, the live values, and the
/// settings that change how input is read. It borrows from the app and
/// lasts one frame. The state that lasts is [`CanvasInput`], which is the
/// canvas's widget state.
pub struct CanvasModel<'a> {
    pub(crate) scene: &'a Scene,
    selection: &'a BTreeSet<u32>,
    /// The cables drawn selected, by index in the scene. See
    /// [`CanvasModel::selected_cables`].
    selected_cables: &'a [usize],
    /// The tile the keyboard focus is on. See [`CanvasModel::focused_tile`].
    focused_tile: Option<u32>,
    /// The port the keyboard follows. See [`CanvasModel::focused_port`].
    focused_port: Option<PortRef>,
    pub(crate) values: Option<&'a PanelValues>,
    pub(crate) traces: Option<&'a ScopeTraces>,
    /// What the step grids show (`data_view.rs`).
    pub(crate) data: Option<&'a crate::DataViews>,
    /// Each step grid's current cell, the app's (`current_cells.rs`).
    current: Option<&'a crate::CurrentCells>,
    /// The newest pictures of the moving faces, as the app hands them
    /// over: a store apart from `traces`, whose changes move no key, so a
    /// picture the frame budget holds back costs no rebuild (`budget.rs`).
    pub(crate) newest: Option<&'a ScopeTraces>,
    /// Outputs that currently carry a signal; their cable inputs follow.
    activity: Vec<(u32, usize)>,
    /// The style definition the canvas reads every colour from (ADR-0054).
    pub(crate) style: &'a Style,
    /// The style's fingerprint, taken when it is set: the caches' build
    /// keys hold it, so a new style rebuilds and uploads what it colours.
    pub(crate) style_key: u64,
    frame_key: u64,
    browser_key: u64,
    /// A request to move keyboard focus: a key that changes with each
    /// request, and the control to focus.
    /// The handle a focus request picks inside a face, if it names one: a
    /// screen reader's Focus on a handle's slider (module-faces.md, A face
    /// as a focus stop).
    focus_handle: Option<usize>,
    /// The cell a focus request puts the keys on inside a step grid, as
    /// lane and step: a screen reader's Focus on a cell (panel-widgets.md,
    /// Step grid, Screen reader).
    focus_cell: Option<(usize, usize)>,
    /// The key a focus request puts the keyboard on inside a Keys widget,
    /// from C: a screen reader's Focus on a key (panel-widgets.md, Keys).
    focus_piano: Option<u8>,
    /// The part of a curve a focus request selects: a screen reader's
    /// Focus on a point's or a segment's slider (panel-widgets.md, Curve,
    /// Screen reader).
    focus_curve: Option<CurvePart>,
    /// True when the focus request opens the typed field on its cell:
    /// the cell menu's "Set value…" (panel-widgets.md, Step grid, Context
    /// menu).
    focus_typing: bool,
    focus_request: (u64, Option<(u32, usize)>),
    /// The level shown, and its camera when the app has one. See
    /// [`CanvasModel::level`].
    level_key: u64,
    level_camera: Option<Camera>,
    animate: bool,
    pub(crate) learn: Option<&'a LearnView>,
    /// The words a level with no modules shows, centred. See
    /// [`CanvasModel::empty_hint`].
    pub(crate) empty_hint: Option<&'a str>,
    /// The row selected in the modulation matrix, without changing the pin.
    matrix_line: Option<crate::scene::ModulationView>,
    /// Who else in the window has the keys. See [`CanvasFocusPolicy`].
    focus_policy: CanvasFocusPolicy,
    /// The app's open edit group, as of this view. See
    /// [`CanvasModel::edit_group`].
    edit_group: EditGroupView,
    /// The check for typed values. See [`CanvasModel::typed_check`].
    typed_check: Option<TypedCheck<'a>>,
    /// Whether a listener needs changes to the editing field.
    report_typed: bool,
    pub(crate) typed_request: (u64, Option<&'a TypedRequest>),
    /// A request to open or close a choice list. See
    /// [`CanvasModel::list_request`].
    list_request: (u64, Option<ListRequest>),
    pub(crate) map: Option<MapView<'a>>,
    centre_request: (u64, Option<Point>),
    pub(crate) still: Option<Still>,
    /// The view a framing uses in place of fitting the whole scene.
    opening: Option<Opening>,
    window_drag_line: bool,
    /// Physical pixels per window logical pixel.
    pub(crate) display_scale: f32,
    /// True while motion is reduced: the player's choice resolved with the
    /// system's setting, by the app (module-faces.md, Reduced motion).
    pub(crate) reduced_motion: bool,
    /// The zoom a panel scene is shown at, which only the host sets
    /// (panels.md, The Panel pane).
    panel_zoom: f32,
    /// True for a larger view: its curves and step grids draw no corner
    /// mark, and Ctrl+Enter on one opens nothing (panel-widgets.md, Larger
    /// view). See [`CanvasModel::in_larger_view`].
    larger: bool,
    /// What a panel shows of its items, and whether it is edited
    /// (panels.md, Edit).
    panel_edit: Option<&'a PanelEdit>,
    /// The hover text's last line on a control a key-drag takes to the
    /// panel, while the Panel pane is open: "Cmd-drag to the panel to
    /// expose it." `None` while it is closed, which also turns off the hint
    /// of a held key (panels.md, Expose by drag, How a player finds it).
    expose_tip: Option<&'a str>,
    /// Whether a drag with the key would expose something new. See
    /// [`CanvasModel::expose_check`].
    expose_check: Option<ExposeCheck<'a>>,
    /// Icons view's map of the level on screen, when the app has worked it
    /// out (zoom-to-icons.md).
    icons: Option<&'a IconMap>,
}

/// Everything a [`CanvasModel`] gives the canvas to show, as one value a
/// host can compare between frames: generations where the model holds a
/// generation, copies of the small parts. Two equal keys mean the model
/// shows nothing new, so a host that synced with an unchanged model needs
/// no frame for it (ui-layer.md, section 2, rule 8). What the canvas's own
/// state changes (its camera, hover, focus, a drag) asks for frames itself,
/// through its [`Reaction`]s.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawKey {
    scene: (u64, u64, u64),
    selection: Vec<u32>,
    selected_cables: Vec<usize>,
    focused_tile: Option<u32>,
    focused_port: Option<PortRef>,
    values: Option<u64>,
    traces: Option<u64>,
    /// What the step grids show.
    data: Option<u64>,
    /// The faces' live words and marks, read only while motion is reduced,
    /// when each comes as the app steps it. Otherwise the frame budget's
    /// tick asks for the frame that draws them, so they draw on the shared
    /// tick and never outside it (module-faces.md, rule 5). It builds no
    /// control.
    marks: Option<u64>,
    /// The step grids' playing steps, read at every motion setting, so a
    /// new step wakes the window: no tick asks for a grid's frame
    /// (panel-widgets.md, Step grid, Playing step). With reduced motion on,
    /// the app moves it at most once a step.
    playing: Option<u64>,
    activity: Vec<(u32, usize)>,
    style: Style,
    frame_key: u64,
    browser_key: u64,
    focus_request: (u64, Option<(u32, usize)>),
    level: (u64, Option<Camera>),
    animate: bool,
    learn: Option<LearnView>,
    /// Whether the empty level's hint shows.
    empty_hint: bool,
    matrix_line: Option<crate::scene::ModulationView>,
    focus_policy: CanvasFocusPolicy,
    edit_group: EditGroupView,
    report_typed: bool,
    typed_request: (u64, Option<TypedRequest>),
    list_request: (u64, Option<ListRequest>),
    map: Option<(u64, bool, f32)>,
    centre_request: (u64, Option<Point>),
    still: Option<Still>,
    window_drag_line: bool,
    display_scale: f32,
    reduced_motion: bool,
    panel_zoom: f32,
    larger: bool,
    panel_edit: Option<PanelEdit>,
    expose_tip: Option<String>,
    icons: Option<u64>,
}

/// The view a framing uses in place of fitting the whole scene. See
/// [`CanvasModel::opening`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Opening {
    /// A zoom, or else the default zoom, the edge of the Full step, around
    /// a point, or else the scene's centre. A measured run opens so, to
    /// measure what a player sees at the default zoom (module-faces.md,
    /// rule 5).
    At {
        /// The zoom. `None` is the default zoom.
        zoom: Option<f32>,
        /// The world point in the middle. `None` is the scene's centre.
        centre: Option<Point>,
    },
    /// One tile, as close as it fits ([`Camera::fit_between`]). The module
    /// view opens so (visual-system.md, One module at a time).
    Fit {
        /// The tile, in world coordinates.
        tile: Rect,
        /// The smallest zoom, also when the tile does not fit at it.
        least: f32,
        /// The largest zoom.
        most: f32,
    },
}

/// How a still image of the canvas starts: its camera, the control with
/// keyboard focus and its open list, the pointer, the pinned badge, and a
/// drag in progress.
/// See [`CanvasModel::still`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Still {
    /// The view. It replaces the framing the canvas does when it first
    /// appears.
    pub camera: Camera,
    /// Module ID and widget index of the control with keyboard focus. It
    /// draws as after a Tab press: with the focus ring and its value.
    pub focus: Option<(u32, usize)>,
    /// With the focus on a face of several handles, the handle the keyboard
    /// is on, as after Enter.
    pub handle: Option<usize>,
    /// With the focus on a step grid, the cell the keyboard is on, as
    /// (lane, step), as after Enter. It must be in view.
    pub cell: Option<(usize, usize)>,
    /// With the focus on a curve, the point or segment selected inside
    /// it, as after Enter and the arrows. Its mark shows on a selected
    /// tile.
    pub curve: Option<CurvePart>,
    /// Where the pointer is, in world coordinates. What is under it draws
    /// as hovered: the port ring, the cables and modulation lines in focus,
    /// and, during a wiring drag, the loose cable end and the drop
    /// highlight.
    pub pointer: Option<Point>,
    /// The output whose badge is pinned, as after a click on the badge.
    pub pinned: Option<PortRef>,
    /// A drag in progress.
    pub drag: Option<StillDrag>,
    /// Show hover text at once, as if the pointer or the keyboard focus had
    /// rested for the hover delay. A drag shows none.
    pub hover_text: bool,
    /// With the focus on a select list, its list open, as after Enter.
    pub open: bool,
}

/// A drag that a still image shows in progress. See [`Still::drag`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StillDrag {
    /// A cable being dragged from a port. Its loose end is at the pointer,
    /// or on the port under it.
    Wire {
        /// The port the cable starts at.
        from: PortRef,
        /// True when the cable was pulled off an input: `from` is the
        /// output it came from, and the scene no longer has the cable. A
        /// drop on a control then assigns nothing, so no control is
        /// highlighted.
        pulled: bool,
    },
    /// The range arc of this knob being dragged: module ID and widget
    /// index. The canvas draws no mark for it. The app shows the arc of
    /// the assignment being changed through [`PanelValues`].
    Depth(u32, usize),
}

/// Where the canvas is in the window and how it looks at the world. The
/// canvas reports it to widget operations as custom state, so an operation
/// can turn a world point (a port, a control) into window coordinates, for
/// example to send pointer events in a headless test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasView {
    /// The canvas bounds in the window.
    pub bounds: Rect,
    /// The current camera.
    pub camera: Camera,
    /// Icons view's camera, over the icon map's pixels, while icons view
    /// is shown (zoom-to-icons.md).
    pub icons: Option<Camera>,
}

/// What the pointer is on and what it does, as the canvas sees it. The
/// canvas reports it to widget operations as custom state, next to
/// [`CanvasView`], so the app can show it in its UI snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasPointer {
    /// What is under the pointer, while it is over the canvas.
    pub hover: Option<Hit>,
    /// The output whose badge is pinned, while its badge shows.
    pub pinned: Option<PortRef>,
    /// The drag in progress, if any.
    pub drag: Option<PointerDrag>,
}

/// The text field the canvas draws for a typed value, while one is open. The
/// canvas reports it to widget operations as custom state, as it does
/// [`CanvasPointer`], so a script can see it. The app works out the reason for
/// bad text itself, so it cannot differ from what the field shows.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasTyped {
    /// The module the field is over.
    pub module: u32,
    /// The widget the field is over, as an index into the panel.
    pub widget: usize,
    /// The text in the field.
    pub text: String,
    /// The caret as a byte offset in the text.
    pub caret: usize,
    /// The other end of the selection as a byte offset.
    pub anchor: usize,
    /// The field's bounds in the window, in logical pixels.
    pub bounds: Rect,
    /// The step grid's cell the field sets, as lane and step, or `None`
    /// on a one-number control.
    pub cell: Option<(usize, usize)>,
}

/// A text operation on the open canvas value editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedEdit {
    /// Moves both ends of the selection to these byte offsets.
    Select { anchor: usize, caret: usize },
    /// Inserts the text at the caret, replacing any selection.
    Replace(String),
}

/// An accessibility action and the editor state it was sent for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedRequest {
    /// The editor's module and control.
    pub control: (u32, usize),
    /// The reported value of the editor.
    pub text: String,
    /// The requested text interaction.
    pub edit: TypedEdit,
}

/// A request from outside the canvas to open or close a choice list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListRequest {
    /// The list's control: the module and the widget's index in its panel.
    pub control: (u32, usize),
    /// True to open the list, false to close it with no choice.
    pub open: bool,
}

/// The open choice list, for the accessibility tree.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasList {
    /// The list's control: the module and the widget's index in its panel.
    pub control: (u32, usize),
    /// The highlighted option.
    pub highlight: usize,
    /// The first option in view.
    pub scroll: usize,
    /// The list's bounds in the window, in logical pixels.
    pub bounds: Rect,
}

impl CanvasList {
    /// Where the option at `index` is in the window. One scrolled out of
    /// view has no height, at the list's nearer edge.
    pub fn option_bounds(&self, index: usize) -> Rect {
        let (top, bottom) = (self.bounds.y, self.bounds.y + self.bounds.height);
        let y = top + (index as f32 - self.scroll as f32) * SELECT_ROW_PX;
        let (from, to) = (y.clamp(top, bottom), (y + SELECT_ROW_PX).clamp(top, bottom));
        Rect::new(Point::new(self.bounds.x, from), Size::new(self.bounds.width, to - from))
    }
}

/// A drag in progress on the canvas. See [`CanvasPointer::drag`].
#[derive(Debug, Clone, PartialEq)]
pub enum PointerDrag {
    /// The view is panned.
    Pan,
    /// Tiles are moved.
    Move(Vec<u32>),
    /// A growable tile is being resized.
    Resize(u32),
    /// A knob or a fader is dragged: module ID and widget index.
    Knob(u32, usize),
    /// A button is held: module ID and widget index.
    Button(u32, usize),
    /// A cable is pulled from a port.
    Wire {
        /// The port the cable starts at.
        from: PortRef,
        /// True when the cable was pulled off an input.
        pulled: bool,
    },
    /// A knob's range arc or a fader's bar is dragged: module ID and widget
    /// index.
    Depth(u32, usize),
    /// A selection box is drawn.
    Select,
}

impl PointerDrag {
    /// The drag an interaction is, or `None` when idle.
    fn of(interaction: &Interaction) -> Option<Self> {
        Some(match interaction {
            // An expose drag is drawn by the app, over the panels, so the
            // canvas has no drag of its own to show for it.
            Interaction::Idle
            | Interaction::Scrolling { .. }
            | Interaction::Expose { .. }
            | Interaction::GridBar(_) => {
                return None;
            }
            Interaction::Panning { .. } => Self::Pan,
            Interaction::Moving { ids, .. } => Self::Move(ids.clone()),
            Interaction::Resizing { module, .. } => Self::Resize(*module),
            Interaction::Turning { module, widget, .. }
            | Interaction::Grid { module, widget, .. }
            | Interaction::Curve { module, widget, .. }
            | Interaction::Pad { module, widget, .. }
            | Interaction::Handle { module, widget, .. }
            | Interaction::Range { module, widget, .. }
            | Interaction::Crossing(crossing_input::CrossingPress { module, widget, .. }) => {
                Self::Knob(*module, *widget)
            }
            Interaction::Holding { module, widget } | Interaction::Playing { module, widget, .. } => {
                Self::Button(*module, *widget)
            }
            Interaction::Wiring { from, pulled } => Self::Wire {
                from: *from,
                pulled: *pulled,
            },
            Interaction::Depth { module, widget, .. } => Self::Depth(*module, *widget),
            Interaction::Selecting { .. } => Self::Select,
        })
    }
}

impl CanvasView {
    /// A world point in window coordinates.
    pub fn to_window(&self, world: Point) -> Point {
        let s = self.camera.to_screen(world);
        Point::new(self.bounds.x + s.x, self.bounds.y + s.y)
    }

    /// A world rectangle in window coordinates, in logical pixels: where
    /// something on the canvas is in the window, for a screen reader's
    /// cursor or a script's pointer.
    pub fn rect_to_window(&self, world: Rect) -> Rect {
        let a = self.to_window(Point::new(world.x, world.y));
        let b = self.to_window(Point::new(world.x + world.width, world.y + world.height));
        Rect::new(a, Size::new(b.x - a.x, b.y - a.y))
    }

    /// A rectangle of the icon map in window coordinates, while icons view
    /// is shown: where an icon is, for a screen reader's cursor.
    pub fn icon_to_window(&self, map: Rect) -> Option<Rect> {
        let camera = self.icons?;
        let a = camera.to_screen(Point::new(map.x, map.y));
        let b = camera.to_screen(Point::new(map.x + map.width, map.y + map.height));
        let at = Point::new(self.bounds.x + a.x, self.bounds.y + a.y);
        Some(Rect::new(at, Size::new(b.x - a.x, b.y - a.y)))
    }
}

/// The dark theme's fingerprint, taken once: a model that sets no style
/// reads it every frame.
fn dark_key() -> u64 {
    static KEY: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *KEY.get_or_init(|| kudelma_style::DARK.fingerprint())
}

impl<'a> CanvasModel<'a> {
    /// What to show for a scene and the current selection, with every other
    /// setting at its default.
    pub fn new(scene: &'a Scene, selection: &'a BTreeSet<u32>) -> Self {
        Self {
            scene,
            selection,
            selected_cables: &[],
            focused_tile: None,
            focused_port: None,
            values: None,
            traces: None,
            data: None,
            current: None,
            newest: None,
            activity: Vec::new(),
            style: kudelma_style::dark(),
            style_key: dark_key(),
            frame_key: 0,
            browser_key: 0,
            focus_request: (0, None),
            focus_handle: None,
            focus_cell: None,
            focus_piano: None,
            focus_curve: None,
            focus_typing: false,
            level_key: 0,
            level_camera: None,
            animate: false,
            learn: None,
            empty_hint: None,
            matrix_line: None,
            focus_policy: CanvasFocusPolicy::default(),
            edit_group: EditGroupView::Closed,
            typed_check: None,
            report_typed: false,
            typed_request: (0, None),
            list_request: (0, None),
            map: None,
            centre_request: (0, None),
            still: None,
            opening: None,
            window_drag_line: false,
            display_scale: 1.0,
            reduced_motion: false,
            panel_zoom: 1.0,
            larger: false,
            panel_edit: None,
            expose_tip: None,
            expose_check: None,
            icons: None,
        }
    }

    /// What this model shows, as a value to compare with the last frame's
    /// (see [`DrawKey`]). The typed value check is left out: it decides
    /// what typing does, not what is drawn.
    pub fn draw_key(&self) -> DrawKey {
        // Every field is named, so a field added to the model fails to
        // build here until someone decides whether it is drawn.
        let Self {
            scene,
            selection,
            selected_cables,
            focused_tile,
            focused_port,
            values,
            traces,
            data,
            // The current cell draws nothing: the focus ring shows the
            // keys' cell.
            current: _,
            // A new picture there is drawn only from the frame budget's
            // tick, which asks for its own frame.
            newest: _,
            activity,
            style,
            style_key: _,
            frame_key,
            browser_key,
            focus_request,
            focus_handle: _,
            focus_cell: _,
            focus_piano: _,
            focus_curve: _,
            focus_typing: _,
            level_key,
            level_camera,
            animate,
            learn,
            empty_hint,
            matrix_line,
            focus_policy,
            edit_group,
            typed_check: _,
            report_typed,
            typed_request,
            list_request,
            map,
            centre_request,
            still,
            opening: _,
            window_drag_line,
            display_scale,
            reduced_motion,
            panel_zoom,
            larger,
            panel_edit,
            expose_tip,
            expose_check: _,
            icons,
        } = self;
        DrawKey {
            scene: (scene.generation(), scene.overlay_generation(), scene.lists_generation()),
            selection: selection.iter().copied().collect(),
            selected_cables: selected_cables.to_vec(),
            focused_tile: *focused_tile,
            focused_port: *focused_port,
            values: values.map(PanelValues::generation),
            traces: traces.map(ScopeTraces::generation),
            data: data.map(crate::DataViews::generation),
            marks: values.filter(|_| *reduced_motion).map(PanelValues::marks_generation),
            playing: values.map(PanelValues::playing_generation),
            activity: activity.clone(),
            style: (*style).clone(),
            frame_key: *frame_key,
            browser_key: *browser_key,
            focus_request: *focus_request,
            level: (*level_key, *level_camera),
            animate: *animate,
            learn: learn.cloned(),
            empty_hint: empty_hint.is_some(),
            matrix_line: matrix_line.clone(),
            focus_policy: *focus_policy,
            edit_group: *edit_group,
            report_typed: *report_typed,
            typed_request: (typed_request.0, typed_request.1.cloned()),
            list_request: *list_request,
            map: map.map(|map| (map.generation, map.auto, map.text_size)),
            centre_request: *centre_request,
            still: *still,
            window_drag_line: *window_drag_line,
            display_scale: *display_scale,
            reduced_motion: *reduced_motion,
            panel_zoom: *panel_zoom,
            larger: *larger,
            panel_edit: panel_edit.cloned(),
            expose_tip: expose_tip.map(str::to_string),
            icons: icons.map(|map| map.key),
        }
    }

    /// What the pointer hits, with cables at their actual rendered width. A
    /// face's handle, within its target, wins over the tile under it
    /// (module-faces.md, A face as a focus stop), where the face is drawn.
    fn hit(&self, state: &CanvasInput, world: Point) -> Hit {
        let hit = self.scene.hit_at_scale(
            world,
            state.hit_radius(),
            state.camera.zoom * self.display_scale,
            self.steps(state),
            &self.style.canvas.cable,
        );
        if let Hit::Module(module) = hit
            // A handle is drawn, and so hit, only at Full.
            && self.steps(state).of(module) == Detail::Full
            && let Some((widget, handle)) = self.handle_at(module, world)
        {
            return Hit::Handle { module, widget, handle };
        }
        // The keys take the pointer where a tile draws its controls, as a
        // step grid does.
        if let Hit::Module(module) = hit
            && self.steps(state).of(module) != Detail::HeaderAndJacks
            && let Some((widget, key)) = self.key_at(module, world)
        {
            return Hit::Key { module, widget, key };
        }
        // A step grid is drawn, and so takes the pointer, where a tile draws
        // its controls.
        if let Hit::Module(module) = hit
            && self.steps(state).of(module) != Detail::HeaderAndJacks
            && let Some((widget, cell)) = self.grid_at(module, world)
        {
            return Hit::Grid { module, widget, cell };
        }
        // A curve too: its points and line are edited, and a press on its
        // empty space adds a point or moves the tile.
        if let Hit::Module(module) | Hit::Widget { module, .. } = hit
            && self.steps(state).of(module) != Detail::HeaderAndJacks
            && let Some((widget, part)) = self.curve_at(module, world)
        {
            return Hit::Curve { module, widget, part };
        }
        hit
    }

    /// The moving faces: each face that draws from a probe, on a tile at
    /// the Full or Reduced step, with its newest picture. The frame budget
    /// shares out the Full step's (`held`). Farther out a face redraws only
    /// on change, so it takes its pictures as they come, at most once a
    /// tick (ui-layer.md, section 3, rule 9). At the header-and-jacks step
    /// it draws no picture.
    pub(crate) fn moving_faces(&self, state: &CanvasInput) -> Vec<crate::budget::MovingFace<'_>> {
        let steps = self.steps(state);
        let focus = state.focus.control();
        let mut faces = Vec::new();
        for module in self.scene.modules() {
            let held = match steps.of(module.id) {
                Detail::Full => true,
                Detail::Reduced => false,
                Detail::HeaderAndJacks => continue,
            };
            for (widget, view) in module.panel.widgets.iter().enumerate() {
                let Some(face) = view.face().filter(|_| !view.hidden) else {
                    continue;
                };
                // A measured face's newest trace; a number line's or a
                // ring's live marks (module-faces.md, Drawing).
                let value = self
                    .values
                    .and_then(|v| v.get(module.id, widget))
                    .and_then(|v| v.face.as_ref());
                let newest = if face.measured {
                    self.newest
                        .and_then(|newest| newest.get(module.id, widget))
                        .map(crate::budget::Newest::Trace)
                } else {
                    // A face with no live marks, as a response curve, takes
                    // no part.
                    let marks = value.and_then(|v| self.values?.newest_marks(&v.picture, module.id, widget));
                    let Some(marks) = marks else {
                        continue;
                    };
                    marks
                };
                faces.push(crate::budget::MovingFace {
                    face: (module.id, widget),
                    newest,
                    key: self
                        .values
                        .and_then(|values| values.get(module.id, widget))
                        .and_then(|value| value.face.as_ref())
                        .map(|value| value.key),
                    focused: focus == Some((module.id, widget)),
                    selected: self.selection.contains(&module.id),
                    area: module
                        .widget_bounds(widget)
                        .map_or(0.0, |rect| rect.width * rect.height),
                    held,
                });
            }
        }
        faces
    }

    /// The step each tile draws at now: the zoom's, but the focused tile's.
    pub(crate) fn steps(&self, state: &CanvasInput) -> Steps {
        Steps::new(state.camera.zoom, state.full_tile(self)).reduced_motion(self.reduced_motion)
    }

    /// Starts the canvas with this camera and focus instead of framing the
    /// scene, so one drawn frame shows a chosen state. For saving the
    /// canvas as an image without a window (`kudelma-app --screenshot`).
    /// Only the first appearance uses it: later frames keep the state as
    /// usual.
    pub fn still(mut self, still: Still) -> Self {
        self.still = Some(still);
        self
    }

    /// Frames the patch as `opening` says, instead of fitting the whole
    /// scene.
    pub fn opening(mut self, opening: Opening) -> Self {
        self.opening = Some(opening);
        self
    }

    /// The words an empty level shows, centred on the canvas, in body text
    /// in `chrome.quiet`: what to do first. The app gives them while the
    /// level holds nothing the player added (visual-system.md, The empty
    /// patch).
    pub fn empty_hint(mut self, hint: Option<&'a str>) -> Self {
        self.empty_hint = hint;
        self
    }

    /// Turns on MIDI learn mode, with what it shows.
    pub fn learn(mut self, learn: Option<&'a LearnView>) -> Self {
        self.learn = learn;
        self
    }

    /// Shows one matrix-selected assignment line without pinning its source.
    pub fn matrix_line(mut self, line: Option<crate::scene::ModulationView>) -> Self {
        self.matrix_line = line;
        self
    }

    /// Says who else in the window has the keyboard, so the canvas leaves
    /// them alone (panels.md, Keyboard without a mouse). The app builds it
    /// from who has the input.
    pub fn focus_policy(mut self, policy: CanvasFocusPolicy) -> Self {
        self.focus_policy = policy;
        self
    }

    /// Says where the app's open edit group is: the run of edits that make
    /// one undo step (`docs/design/undo.md`). Arrow keys open one, and so
    /// can the app for edits that come from outside the canvas. The app
    /// owns the group; the canvas only reads it, to know when an arrow
    /// press or another key matters, and to wake for its deadline. It is
    /// not told who opened the group.
    pub fn edit_group(mut self, group: EditGroupView) -> Self {
        self.edit_group = group;
        self
    }

    /// Sets the check for typed values: given a module, a widget, and the
    /// text, why it is not a value. The field shows the reason and Enter does
    /// nothing (panel-widgets.md, Typing a value). Only the app knows the
    /// parameter, so the canvas asks.
    pub fn typed_check(mut self, check: impl Fn(u32, usize, &str) -> Result<(), String> + 'a) -> Self {
        self.typed_check = Some(Box::new(check));
        self
    }

    /// Reports typed field changes while a screen reader is listening.
    pub fn report_typed(mut self, report: bool) -> Self {
        self.report_typed = report;
        self
    }

    /// Centres on a point when a request with a new key arrives.
    pub fn centre_request(mut self, key: u64, point: Option<Point>) -> Self {
        self.centre_request = (key, point);
        self
    }

    /// Sets the live values of panel controls and lights.
    pub fn values(mut self, values: &'a PanelValues) -> Self {
        self.values = Some(values);
        self
    }

    /// The app draws output drags in its window layer, including the canvas.
    pub fn window_drag_line(mut self, enabled: bool) -> Self {
        self.window_drag_line = enabled;
        self
    }

    /// Sets the moving faces' newest pictures, a store apart from the
    /// traces: the canvas takes from it only on the frame budget's tick, so
    /// a new picture there asks for no frame and rebuilds nothing until then
    /// (module-faces.md, rule 5).
    pub fn newest(mut self, newest: &'a ScopeTraces) -> Self {
        self.newest = Some(newest);
        self
    }

    /// Sets the scope traces (`docs/design/panels.md`, Drawing the scope
    /// trace). They have their own GPU buffer: a new trace uploads only it.
    pub fn traces(mut self, traces: &'a ScopeTraces) -> Self {
        self.traces = Some(traces);
        self
    }

    /// Sets what the step grids show (panel-widgets.md, Step grid). Their
    /// pictures have their own GPU buffer: new data rebuilds only the grid
    /// that changed, and no control.
    pub fn data(mut self, data: &'a crate::DataViews) -> Self {
        self.data = Some(data);
        self
    }

    /// Sets each step grid's current cell, as the app keeps it: Enter goes
    /// back inside a grid there, and the canvas reports a move to another
    /// cell (panel-widgets.md, Step grid, The current cell).
    pub fn current_cells(mut self, cells: &'a crate::CurrentCells) -> Self {
        self.current = Some(cells);
        self
    }

    /// The current cell of the grid `widget` on `module`, as the app keeps
    /// it.
    pub(crate) fn current_cell(&self, module: u32, widget: usize) -> Option<(usize, usize)> {
        self.current.and_then(|cells| cells.get(module, widget))
    }

    /// Sets live port activity without changing the scene's GPU geometry.
    pub fn activity(mut self, outputs: impl IntoIterator<Item = (u32, usize)>) -> Self {
        self.activity = outputs.into_iter().collect();
        self
    }

    /// The cables drawn selected, by their index in the scene: each with a
    /// white edge along its length (visual-system.md, Selection and focus).
    /// No gesture selects a cable in M2.5, so the app names none.
    pub fn selected_cables(mut self, cables: &'a [usize]) -> Self {
        self.selected_cables = cables;
        self
    }

    /// The tile the keyboard focus is on, which draws the focus ring
    /// outside its white edge. The app sets it when a key or a screen
    /// reader reached the one selected tile, and clears it on a pointer
    /// press, so a tile selected by the pointer shows its edge and no ring
    /// (visual-system.md, Selection and focus, When each shows).
    pub fn focused_tile(mut self, tile: Option<u32>) -> Self {
        self.focused_tile = tile;
        self
    }

    /// The tile this model draws the focus ring round, as the host set it
    /// with [`CanvasModel::focused_tile`].
    pub fn tile_with_ring(&self) -> Option<u32> {
        self.focused_tile
    }

    /// The port the keyboard follows, whose row draws the focus ring. The
    /// app sets it on the same terms as [`CanvasModel::focused_tile`]: the
    /// last move was by key, and the canvas holds the focus
    /// (visual-system.md, Jacks).
    pub fn focused_port(mut self, port: Option<PortRef>) -> Self {
        self.focused_port = port;
        self
    }

    /// The port whose row draws the focus ring, as the host set it with
    /// [`CanvasModel::focused_port`].
    pub fn port_with_ring(&self) -> Option<PortRef> {
        self.focused_port
    }

    /// The style this model draws with: a host that draws beside the canvas,
    /// such as a cable dragged over the window's panels, takes its colours
    /// from it too.
    pub fn drawn_style(&self) -> &'a Style {
        self.style
    }

    /// The style with the fingerprint taken when it was set, for the
    /// cached builds' keys.
    pub(crate) fn styled(&self) -> crate::gpu::Styled<'a> {
        crate::gpu::Styled::with_key(self.style, self.style_key)
    }

    /// Sets the style definition the canvas reads its colours from. The
    /// default is [`kudelma_style::dark`].
    ///
    /// The style the model already has keeps its fingerprint. *Why:* the app
    /// sets the style on every model it builds, several in each turn, and the
    /// fingerprint reads every token.
    pub fn style(mut self, style: &'a Style) -> Self {
        if !std::ptr::eq(self.style, style) {
            self.style = style;
            self.style_key = style.fingerprint();
        }
        self
    }

    /// The canvas frames the whole scene when it first appears and whenever
    /// this key changes (for example after loading a patch).
    pub fn frame_key(mut self, key: u64) -> Self {
        self.frame_key = key;
        self
    }

    /// Says which level of a nested patch the scene shows, and the camera
    /// that level had when it was last shown, if any. When the key changes,
    /// the canvas adopts that camera, or frames the scene when there is
    /// none (a first visit), and reports [`CanvasEvent::Camera`]. A
    /// [`frame_key`](Self::frame_key) change still frames the scene, and
    /// wins over a camera given here. The default key 0 never changes, so
    /// a caller that shows one level needs nothing.
    pub fn level(mut self, key: u64, camera: Option<Camera>) -> Self {
        self.level_key = key;
        self.level_camera = camera;
        self
    }

    /// The canvas sends [`CanvasEvent::OpenBrowser`] at the centre of the
    /// view whenever this key changes, but not when it first appears. The
    /// app uses it for a toolbar button, because only the canvas knows its
    /// camera.
    pub fn browser_key(mut self, key: u64) -> Self {
        self.browser_key = key;
        self
    }

    /// Moves keyboard focus to a control whenever this key changes, but
    /// not when the canvas first appears: `control` is the module ID and
    /// the widget's index in its panel. The focus shows as after a Tab
    /// press. Nothing happens when the widget is gone, hidden, or not a
    /// control. The control's tile becomes the one selected, as a press on
    /// the control makes it, so the keys reach the control.
    ///
    /// This is how something outside the canvas asks for focus on one of
    /// its parts: a screen reader's Focus action now, the UI layer's focus
    /// effect later (ui-layer.md, section 7 and section 9).
    pub fn focus_request(mut self, key: u64, control: Option<(u32, usize)>) -> Self {
        self.focus_request = (key, control);
        self
    }

    /// The handle the focus request picks, when its control is a face.
    pub fn focus_handle(mut self, handle: Option<usize>) -> Self {
        self.focus_handle = handle;
        self
    }

    /// The cell the focus request puts the keys on, as lane and step, when
    /// its control is a step grid: the keyboard is then inside the grid.
    pub fn focus_cell(mut self, cell: Option<(usize, usize)>) -> Self {
        self.focus_cell = cell;
        self
    }

    /// The key the focus request puts the keyboard on, from C, when its
    /// control is a Keys widget.
    pub fn focus_piano(mut self, key: Option<u8>) -> Self {
        self.focus_piano = key;
        self
    }

    /// The part of a curve the focus request selects inside it.
    pub fn focus_curve(mut self, part: Option<CurvePart>) -> Self {
        self.focus_curve = part;
        self
    }

    /// True when the focus request's cell opens the typed field on it, a
    /// value or both cell only: the cell menu's "Set value…".
    pub fn focus_typing(mut self, typing: bool) -> Self {
        self.focus_typing = typing;
        self
    }

    /// Moves the camera continuously in a slow loop. For measuring frame
    /// rate while panning and zooming (ADR-0010 performance gates).
    pub fn animate(mut self, animate: bool) -> Self {
        self.animate = animate;
        self
    }

    /// The window's physical pixels per logical pixel, for cable hit
    /// testing.
    pub fn display_scale(mut self, scale: f32) -> Self {
        self.display_scale = scale;
        self
    }

    /// Whether motion is reduced (module-faces.md, Reduced motion): the
    /// app resolves the player's choice with the system's setting.
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    /// The hover text's last line on a control a key-drag takes to the
    /// panel, while the Panel pane is open, or `None` while it is closed.
    /// While it is set, the shortcut key held for half a second reports
    /// [`CanvasEvent::ExposeHint`] (panels.md, Expose by drag, How a player
    /// finds it).
    pub fn expose_tip(mut self, tip: Option<&'a str>) -> Self {
        self.expose_tip = tip;
        self
    }

    /// Whether a drag with the key from these widgets of a module would
    /// expose something not on the panel yet. The hover text shows the
    /// expose tip only where it says yes, so the tip never promises a drag
    /// that only says no, and a control exposed already keeps its note
    /// alone. It is asked only for the control under the pointer, while
    /// hover text shows. Without it, every control a drag with the key
    /// takes shows the tip (panels.md, Expose by drag, How a player finds
    /// it).
    pub fn expose_check(mut self, check: impl Fn(u32, &[usize]) -> bool + 'a) -> Self {
        self.expose_check = Some(Box::new(check));
        self
    }

    /// Icons view's map of the level on screen (zoom-to-icons.md). The
    /// canvas goes to icons view past the Reduced step only while it has
    /// one, so an app gives it once the zoom is under [`tiles_edge`].
    pub fn icons(mut self, map: Option<&'a IconMap>) -> Self {
        self.icons = map;
        self
    }

    /// The zoom to show a panel scene at ([`Scene::panel`]). It does nothing
    /// on a patch's canvas, whose zoom is the player's.
    pub fn panel_zoom(mut self, zoom: f32) -> Self {
        self.panel_zoom = zoom;
        self
    }

    /// Marks the view as a larger view of one widget (panel-widgets.md,
    /// Larger view): its widget draws no corner mark, and Ctrl+Enter on it
    /// opens nothing.
    pub fn in_larger_view(mut self) -> Self {
        self.larger = true;
        self
    }

    /// True for a larger view. See [`Self::in_larger_view`].
    pub fn is_larger_view(&self) -> bool {
        self.larger
    }

    /// True while motion is reduced.
    pub fn is_motion_reduced(&self) -> bool {
        self.reduced_motion
    }

    /// A screen reader's draft edit, applied when its key changes.
    pub fn typed_request(mut self, key: u64, request: Option<&'a TypedRequest>) -> Self {
        self.typed_request = (key, request);
        self
    }

    /// Opens or closes a choice list whenever this key changes, but not
    /// when the canvas first appears: a screen reader's Expand, its
    /// Collapse, or its Click on an option. Opening takes the keys to the
    /// list's control, so it goes with a [`Self::focus_request`] for it.
    /// Nothing opens when the control is gone, hidden, or inert. While MIDI
    /// learn is on, a request to open arms the control instead, as a click
    /// does.
    pub fn list_request(mut self, key: u64, request: Option<ListRequest>) -> Self {
        self.list_request = (key, request);
        self
    }

    /// The level overview, shown by the view's visibility policy.
    pub fn overview(mut self, map: Option<MapView<'a>>) -> Self {
        self.map = map;
        self
    }

    /// True if dropping `from` on this control makes an assignment: an
    /// output, a control that takes modulation, and not in MIDI learn mode,
    /// where touching a control arms it instead.
    fn takes_assignment(&self, from: PortRef, module: u32, widget: usize) -> bool {
        self.scene.is_live_control(module, widget)
            && from.output
            && self.learn.is_none()
            && self
                .scene
                .module(module)
                .and_then(|m| m.panel.widgets.get(widget))
                .is_some_and(WidgetView::accepts_modulation)
    }

    /// Reports an output drag in window coordinates for the inspector layer.
    fn assign_drag(&self, from: PortRef, at: Option<Point>, camera: Camera, bounds: Rect, out: &mut Reaction) {
        if let Some(world) = self.scene.port_position(from) {
            let screen = camera.to_screen(world);
            self.emit(
                out,
                CanvasEvent::AssignDrag {
                    from,
                    start: Point::new(bounds.x + screen.x, bounds.y + screen.y),
                    at,
                    zoom: camera.zoom,
                },
            );
        }
    }

    /// Everything one event does: what it means, and the hover text. When
    /// the canvas next needs to wake is not part of it: see
    /// [`CanvasInput::next_deadline`].
    ///
    /// `event` is `None` for something the window reported that means
    /// nothing to the canvas. The steps that run on every event still run.
    /// `pointer` is the pointer in window pixels, or `None` when the canvas
    /// may not see it. `now` is the time of the event.
    fn on_event(
        &self,
        state: &mut CanvasInput,
        event: Option<&Event>,
        pointer: Option<Point>,
        bounds: Rect,
        now: Instant,
        out: &mut Reaction,
    ) {
        // A list that changed while open closes before the event acts, so
        // a pick never lands on rows the player did not see.
        self.sync_popup(state, out);
        // The keys and the pointer something else owns stay with it in
        // icons view too: the shared checks in `handle` run first, and the
        // icons never see the event.
        let owned_elsewhere = self.keys_elsewhere(event)
            || (!self.focus_policy.interactive && matches!(event, Some(Event::Key(_) | Event::Pointer(_))));
        if state.icons.is_some() && owned_elsewhere {
            self.handle(state, event, pointer, bounds, now, out);
            return;
        }
        if self.icons_event(state, event, pointer, bounds, now, out) {
            return;
        }
        self.handle(state, event, pointer, bounds, now, out);
        let over = pointer.filter(|at| bounds.contains(*at));
        self.follow_icons(state, relative(over, bounds), bounds, now, out);
        if state.icons.is_some() {
            return;
        }
        self.sync_hover_text(state, now, out);
        self.sync_expose_hint(state, now, out);
        self.sync_grid_hint(state, out);
    }

    /// Reports `event`. A change of an app list's choice (a pick in its
    /// list, an arrow on it closed, or a double-click's reset) is reported
    /// as [`CanvasEvent::AppListPicked`]: this is the one place it is made,
    /// so every select list path reaches the app list too (panel-widgets.md,
    /// App list). A change of an inert app list, and a reset of one that
    /// names no reset, are dropped.
    fn emit(&self, out: &mut Reaction, event: CanvasEvent) {
        if let Some(event) = self.app_list_event(event) {
            out.emit(event);
        }
    }

    /// The app list `widget` on `module`, or `None` for any other widget.
    pub(crate) fn app_list(&self, module: u32, widget: usize) -> Option<AppList> {
        self.scene
            .module(module)
            .and_then(|m| m.panel.widgets.get(widget))
            .and_then(WidgetView::app_list)
    }

    /// `event`, or the pick it is on an app list, or `None` when an app
    /// list takes no change.
    fn app_list_event(&self, event: CanvasEvent) -> Option<CanvasEvent> {
        match event {
            CanvasEvent::SetControl {
                module,
                widget,
                part: ControlPart::Main,
                position,
            } => match self.app_list(module, widget) {
                Some(list) if list.inert.is_some() => None,
                Some(list) => Some(CanvasEvent::AppListPicked {
                    module,
                    widget,
                    choice: position.round().max(0.0) as usize,
                    generation: list.generation,
                }),
                None => Some(event),
            },
            CanvasEvent::ResetControl { module, widget, .. } => match self.app_list(module, widget) {
                Some(list) if list.inert.is_some() => None,
                Some(list) => list.reset.map(|choice| CanvasEvent::AppListPicked {
                    module,
                    widget,
                    choice,
                    generation: list.generation,
                }),
                None => Some(event),
            },
            _ => Some(event),
        }
    }

    /// Starts a gesture and sets the interaction that lasts through it.
    fn begin(&self, state: &mut CanvasInput, interaction: Interaction, out: &mut Reaction) {
        self.emit(out, CanvasEvent::GestureStart);
        state.interaction = interaction;
    }

    /// Ends the gesture of the current interaction, if it has one. Used when
    /// the interaction is replaced or cut off, so a start always has an end.
    /// The edit group ends separately, with [`CanvasModel::end_edit_group`].
    fn end_gestures(&self, state: &mut CanvasInput, out: &mut Reaction) {
        if let Interaction::Expose { moved, .. } = &state.interaction {
            let moved = *moved;
            // Only a drag that has begun has anything to cancel
            // (panels.md, Expose by drag, What ends it).
            if moved {
                self.emit(out, CanvasEvent::ExposeCancel { escape: false });
            }
            state.interaction = Interaction::Idle;
        }
        if matches!(
            state.interaction,
            Interaction::Wiring {
                from: PortRef { output: true, .. },
                pulled: false
            }
        ) {
            self.emit(out, CanvasEvent::AssignCancel);
        }
        if matches!(state.interaction, Interaction::GridBar(_)) {
            state.interaction = Interaction::Idle;
        }
        if let Interaction::Grid { module, widget, .. } = state.interaction {
            // A drag cut off ends as a drag: nothing flips, and no click is
            // held for a double-click.
            state.interaction = Interaction::Idle;
            self.emit(
                out,
                CanvasEvent::GridRelease {
                    module,
                    widget,
                    moved: true,
                    hold_for: DOUBLE_CLICK,
                },
            );
        }
        state.forget_cut_crossing();
        if matches!(
            state.interaction,
            Interaction::Moving { .. }
                | Interaction::Resizing { .. }
                | Interaction::Turning { .. }
                | Interaction::Pad { .. }
                | Interaction::Handle { .. }
                | Interaction::Range { .. }
                | Interaction::Crossing(_)
                | Interaction::Wiring { .. }
                | Interaction::Depth { .. }
        ) {
            state.interaction = Interaction::Idle;
            self.emit(out, CanvasEvent::GestureEnd);
        }
    }

    /// Ends the edit group. With `always` false, only when this view shows
    /// one open, so the paths that run on every key or redraw stay quiet.
    /// The app ignores an end with no group open, so sending one too many is
    /// safe; with `always` true it is sent where no key-up or timer would
    /// follow to close a group the view does not show yet.
    fn end_edit_group(&self, out: &mut Reaction, always: bool) {
        if always || self.edit_group != EditGroupView::Closed {
            self.emit(out, CanvasEvent::EditGroupEnd);
        }
    }

    /// Reports an arrow key about to edit.
    fn arrow_step(&self, now: Instant, out: &mut Reaction) {
        self.emit(out, CanvasEvent::ArrowStep { at: now });
    }
}

/// The app's open edit group, as the canvas sees it in one view
/// (`docs/design/undo.md`): edits that make one undo step. The app owns the
/// group and its history step. The canvas does not know who opened it.
/// Arrow keys do, and the app may show one of its own that waits in the
/// same way, with a deadline.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EditGroupView {
    /// No group is open.
    #[default]
    Closed,
    /// An arrow key is down, and its edits are one step.
    Held,
    /// The group waits: no key is held. An arrow press before `due` is
    /// reported, so the app can join it to the step or end the group, and
    /// any other key or a pointer press ends it.
    Open {
        /// When the group ends if nothing comes.
        due: Instant,
    },
}

/// Who else in the window has the keyboard, so the canvas knows which
/// keys and presses are its own. The app builds it from who has the input,
/// once per view.
///
/// It is a set of flags rather than one enum because they combine: the
/// Outline's tree has the keys and the pointer still works on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasFocusPolicy {
    /// False while a pop-up such as the module browser has the input. The
    /// canvas then ignores the keyboard and the pointer, and lets go of any
    /// hold or drag.
    pub interactive: bool,
    /// A part of the right column or the toolbar has the keys (the
    /// Outline's tree, a toolbar button, an inspector action): unmodified
    /// keys are left to it, and the pointer still works. The name is the
    /// matrix's, which had it first.
    pub matrix_keyboard: bool,
    /// A cable jump list takes only its navigation keys.
    pub jump_keyboard: bool,
    /// An app text field has focus. The canvas then leaves every key to it
    /// except Tab, which moves focus as usual. The pointer still works
    /// (panel-widgets.md, Typing a value).
    pub text_field_keys: bool,
    /// Whether the focused text field also takes Tab and Shift+Tab, in
    /// that order (panels.md, Keyboard without a mouse).
    pub text_field_keeps_tab: [bool; 2],
}

impl Default for CanvasFocusPolicy {
    /// The canvas has the keys and the pointer.
    fn default() -> Self {
        Self {
            interactive: true,
            matrix_keyboard: false,
            jump_keyboard: false,
            text_field_keys: false,
            text_field_keeps_tab: [false; 2],
        }
    }
}

/// The modulation lines and outlines last built, and what they were built
/// from. They are rebuilt only when that changes, not every frame
/// (ADR-0010). The driver keeps one beside its [`CanvasInput`].
#[derive(Default)]
pub(crate) struct LinesCache(pub(crate) RefCell<Option<(LinesKey, Overlay)>>);

/// What the modulation lines depend on: the scene (assignments and module
/// positions), the pin, what the pointer is on, the selection, and the
/// style.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LinesKey {
    scene: u64,
    overlay: u64,
    pinned: Option<PortRef>,
    hover: Option<Hit>,
    selection: Vec<u32>,
    matrix_line: Option<crate::scene::ModulationView>,
    /// The fingerprint of the style the lines were coloured with.
    style: u64,
}

/// A face handle's axes in a drag: each axis's twin, the piece of it the
/// axis moves, and its position now; along first, then across.
type HandleAxes = [Option<(usize, ControlPart, f32)>; 2];

#[derive(Debug, Clone, Default)]
enum Interaction {
    #[default]
    Idle,
    Panning {
        last: Point,
        /// Where a right press began, on screen, until the pointer moves
        /// away from it. A release while it is set is a click, which may
        /// open the probe menu.
        click: Option<Point>,
        /// The view at the press. The release reports the view only when
        /// it differs, so a click or a drag back to the start says nothing.
        start: Camera,
    },
    Moving {
        ids: Vec<u32>,
        start: Point,
        applied: Vector,
        /// A choice press: applied on release if the tile did not move,
        /// so dragging a closed choice control moves the tile.
        click: Option<ChoiceClick>,
    },
    /// A resize preview, committed only when the pointer is released.
    Resizing {
        module: u32,
        start: Point,
        original: Size,
        current: Size,
        minimum: Size,
    },
    /// A step grid's cell is pressed: the grid's gesture, from the press to
    /// the release (panel-widgets.md, Step grid, Pointer).
    Grid {
        module: u32,
        /// The grid's index in the module's panel widgets.
        widget: usize,
        /// The pressed cell's lane and step.
        lane: usize,
        step: usize,
        /// Where the press was, on screen.
        start: Point,
        /// True once the pointer has gone past the click slop: a drag, not
        /// a click.
        moved: bool,
        /// What the drag does.
        drag: grid_input::GridDrag,
        /// What the grid showed at the press: every edit of the gesture
        /// writes it, so a gesture never splits between two attributes.
        shows: crate::GridAttribute,
        /// When a paint or a draw held past the cells next scrolls a step.
        due: Option<Instant>,
    },
    /// A step grid's scrollbar is pressed: an arrow, the track, or the
    /// thumb (panel-widgets.md, Step grid, Scrolling).
    GridBar(grid_scroll::BarPress),
    /// A crossing grid's cell is pressed: a click flips its mute, a drag
    /// moves its level (panel-widgets.md, Crossing grid, Pointer).
    Crossing(crossing_input::CrossingPress),
    /// A curve's point or segment is pressed: the curve's drag, from the
    /// press to the release (panel-widgets.md, Curve, Pointer).
    Curve {
        module: u32,
        /// The curve's index in the module's panel widgets.
        widget: usize,
        /// What the press was on.
        part: curve_input::CurvePart,
        /// Where the press was, on screen.
        start: Point,
        /// Where the pointer was at the last move, on screen.
        last: Point,
        /// True once the pointer has gone past the click slop.
        moved: bool,
        /// True once the curve's gesture has started, at its first edit.
        pressed: bool,
        /// What the drag does.
        drag: curve_input::CurveDrag,
    },
    /// A face's handle is dragged: each axis, `along` then `across`, moves
    /// its knob twin's position through the knob's throw
    /// (module-faces.md, How a handle moves).
    Handle {
        module: u32,
        /// The face's widget index.
        widget: usize,
        /// Where the pointer was on screen at the last move.
        last: Point,
        /// Each axis's twin, the piece of it the axis moves, and its
        /// position now.
        axes: HandleAxes,
        /// True for a falling level handle, whose value rises as the
        /// pointer moves down (module-faces.md, The level form).
        falls: bool,
        /// For a handle on a choice: where the pointer is along the axis,
        /// and the choices' places (module-faces.md, A choice as a
        /// handle's twin).
        choice: Option<face_input::ChoiceDrag>,
        /// For a handle with a track: where the handle and the pointer
        /// were across the plot at the press (module-faces.md, The bells
        /// form).
        track: Option<face_input::TrackDrag>,
    },
    Turning {
        module: u32,
        widget: usize,
        /// How pointer movement changes the value.
        drag: ValueDrag,
        /// Where the pointer was along the drag at the last move.
        last: f32,
        position: f32,
        /// Where a press on a number began, while it may still be a click
        /// that opens the number for typing. `None` once it has moved, and
        /// on every other control (panel-widgets.md, Number).
        still: Option<Point>,
    },
    /// The thumb of a panel's scrollbar is dragged.
    Scrolling {
        /// Which bar it is in.
        axis: panel_bars::Axis,
        /// How far along the thumb the pointer holds it.
        grab: f32,
    },
    /// A button is held. Pointer up reports a release, wherever the pointer
    /// is, so a release always follows the press. The tile does not move.
    /// The app decides whether that release changes a parameter.
    Holding { module: u32, widget: usize },
    /// The pointer holds one key of a Keys widget. Dragging onto another
    /// key moves the hold there; pointer up lets go (panel-widgets.md,
    /// Keys).
    Playing { module: u32, widget: usize, key: u8 },
    Wiring {
        from: PortRef,
        /// True when the drag began by pulling a cable off an input. Then a
        /// drop on a control assigns nothing: the user is discarding the
        /// cable (modulation.md, Making an assignment).
        pulled: bool,
    },
    /// Dragging the point of an XY pad.
    Pad {
        module: u32,
        widget: usize,
        /// Screen pixels for the full range.
        throw: f32,
        /// Where the pointer was at the last move.
        last: Point,
        /// The positions last sent.
        position: (f32, f32),
    },
    /// Dragging a range's handle or band.
    Range {
        module: u32,
        widget: usize,
        /// What the press took.
        grab: RangeGrab,
        /// How pointer movement changes the position.
        drag: ValueDrag,
        /// Where the pointer was along the drag at the last move.
        last: f32,
        /// The positions last sent.
        position: (f32, f32),
    },
    /// A press with the shortcut key on a control or a display, to drag it
    /// to the panel and expose it (panels.md, Expose by drag). The value is
    /// never touched.
    Expose {
        module: u32,
        /// The widget, or the controls a face's handle moves.
        widgets: Vec<usize>,
        /// Where the press was, in world coordinates.
        start: Point,
        /// True once the pointer has gone half a grid step from `start`, as
        /// a tile move needs: from then on it is a drag.
        moved: bool,
        /// The frame key of the patch it was pressed in. A press not yet
        /// dragged is dropped once another patch opens, so it never starts
        /// a drag of the old patch's widget on the new one.
        frame: u64,
    },
    /// Dragging a knob's range arc or a fader's bar: its depth, not its value.
    Depth {
        module: u32,
        widget: usize,
        /// Which of the control's values the depth belongs to.
        part: ControlPart,
        /// How pointer movement changes the depth.
        drag: ValueDrag,
        /// Where the pointer was along the drag at the last move.
        last: f32,
    },
    Selecting {
        start: Point,
        current: Point,
        base: BTreeSet<u32>,
    },
}

/// The cursor that says which way a value drag goes.
fn drag_cursor(drag: &ValueDrag) -> Cursor {
    if drag.is_horizontal() {
        Cursor::ResizeHorizontal
    } else {
        Cursor::ResizeVertical
    }
}

impl Interaction {
    /// The cursor during this gesture, or `None` with no gesture. A value drag
    /// shows its own direction, so a horizontal fader keeps the cursor it had
    /// on hover.
    fn cursor(&self) -> Option<Cursor> {
        Some(match self {
            Self::Panning { .. } | Self::Moving { .. } | Self::Expose { .. } => Cursor::Grabbing,
            Self::Resizing { .. } => Cursor::ResizeDiagonal,
            Self::Turning { drag, .. } | Self::Depth { drag, .. } | Self::Range { drag, .. } => drag_cursor(drag),
            Self::Scrolling { .. } | Self::GridBar(_) => Cursor::Default,
            Self::Holding { .. } | Self::Playing { .. } => Cursor::Pointer,
            // A cell's level goes up and down; a click is a press.
            Self::Crossing(press) => [Cursor::Pointer, Cursor::ResizeVertical][usize::from(press.moved)],
            // A value's drag goes up and down, as a fader's; painting and
            // drawing follow the pointer across the cells.
            Self::Grid { drag, moved, .. } => match drag {
                grid_input::GridDrag::Value { drag, .. } => drag_cursor(drag),
                grid_input::GridDrag::Both { drag, .. } if *moved => drag_cursor(drag),
                _ => Cursor::Pointer,
            },
            // A bend goes up and down; a point follows the pointer.
            Self::Curve { drag, .. } => match drag {
                curve_input::CurveDrag::Bend { .. } => Cursor::ResizeVertical,
                _ => Cursor::Crosshair,
            },
            Self::Pad { .. } | Self::Handle { .. } | Self::Wiring { .. } | Self::Selecting { .. } => Cursor::Crosshair,
            Self::Idle => return None,
        })
    }
}

/// What a stationary click on a choice control does.
#[derive(Debug, Clone)]
enum ChoiceClick {
    Set(u32, usize, f32),
    Open(u32, usize),
    /// A press on a meter's clip light, which clears it on release.
    ClearClip(u32, usize),
    /// A press on a curve's empty space, at `x` across the curve, which
    /// adds a point there on release (panel-widgets.md, Curve, Pointer).
    CurveAdd(u32, usize, f32),
    /// A press on a curve's expand mark, which opens its larger view on
    /// release (panel-widgets.md, Larger view).
    OpenLarger(u32, usize),
}

/// The choice list that is open above the canvas, for the focused control.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SelectPopup {
    pub(crate) highlight: usize,
    /// The app list's generation when the list opened, which a pick in it
    /// carries ([`crate::AppList::generation`]). 0 for a parameter's list.
    pub(crate) generation: u64,
    /// The first row that shows, for a list longer than it can show.
    pub(crate) scroll: usize,
    /// Wheel movement that has not yet made a whole row.
    wheel: f32,
}

/// The canvas's lasting input state: the camera, what the pointer is on,
/// the drag in progress, keyboard focus, and the timing of clicks and hover
/// text. It lives as long as the canvas is on screen. It holds nothing that
/// is only for drawing.
#[derive(Default)]
pub struct CanvasInput {
    map_press: Option<map::MapPress>,
    map_artwork: std::cell::RefCell<Option<map::Artwork>>,
    centre_key: Option<u64>,
    typed_key: u64,
    /// The last list request acted on, `None` before the first.
    list_key: Option<u64>,
    pub(crate) camera: Camera,
    /// The canvas size at the last event, for key handling that needs it.
    size: Size,
    framed_key: Option<u64>,
    /// The level key last shown, so a change is seen on the next redraw.
    level_key: Option<u64>,
    /// The size the canvas framed a new patch or a level's first visit
    /// at, until a press, a wheel step, or a key press: a host that ran the
    /// redraw before a layout resized the canvas frames again with
    /// [`CanvasInput::refit`].
    fitted: Option<Size>,
    interaction: Interaction,
    /// A release after CursorLeft cannot target the inspector until the
    /// window reports CursorEntered again.
    outside_window: bool,
    hover: Option<Hit>,
    /// Cursor in world coordinates, while over the canvas or dragging.
    cursor: Option<Point>,
    modifiers: Modifiers,
    /// Whether scopes were last reported as drawing full traces.
    reported_full_traces: Option<bool>,
    animation: Option<(Instant, Camera)>,
    /// The control with keyboard focus, and what the keys do on it.
    focus: focus::FocusState,
    /// True from a Tab press until the pointer moves: the focused control's
    /// hover text wins over the port or control under a resting pointer. It
    /// is not part of [`focus::FocusState`], because it outlives a control:
    /// Tab off a module and then Enter keep it.
    focus_first: bool,
    /// The output whose modulation lines stay on screen: its badge was
    /// clicked (`docs/design/modulation.md`, Lines).
    pinned: Option<PortRef>,
    /// When hover text shows (panels.md, Labels and hover text).
    hover_text: HoverTimer,
    /// The last press on a control, for double-click.
    last_click: Option<(Instant, u32, usize, ControlPart)>,
    /// The last press on a face's handle, for double-click: when, the
    /// module, the face, and the handle, so two presses on two handles of
    /// one face are no double-click.
    last_handle_click: Option<(Instant, u32, usize, usize)>,
    /// The last click on a step grid's cell, so a second press on it can be
    /// a double-click.
    last_grid_click: Option<grid_input::GridClick>,
    /// The last click on a curve, so a second press can be a double-click.
    last_curve_click: Option<curve_input::CurveClick>,
    /// The scrolls of step grids this reaction made, by tile and widget,
    /// which the app has not given back yet: later steps of the same
    /// reaction see them. Cleared at the start of each.
    scrolled: HashMap<(u32, usize), usize>,
    /// A wheel's or a trackpad's scroll of a step grid not yet a whole
    /// step.
    grid_wheel: f32,
    /// True when a scroll the pointer made let go of a grab: the reaction
    /// says so after the focus moves.
    let_go: bool,
    /// The step grid's cell the keys were on when the canvas last looked:
    /// the tile, the grid, the lane, and the step. A cell that moved since
    /// scrolls into view; a view that moved under a cell that stayed takes
    /// the cell along (`grid_scroll.rs`).
    revealed_cell: Option<(u32, usize, usize, usize)>,
    /// The keys' cell the larger view last looked at: the tile, the grid,
    /// the lane, and the step (`show_larger_cell`).
    larger_cell: Option<(u32, usize, usize, usize)>,
    /// The larger view's size and zoom when it last looked, so a change of
    /// either shows the keys' cell again.
    larger_room: Option<(Size, f32)>,
    /// True when this reaction must show the keys' cell in the larger view
    /// even if it stayed: a key the grid took, or a focus request.
    show_cell: bool,
    /// The last press on empty canvas, in screen coordinates, for
    /// double-click.
    last_empty_click: Option<(Instant, Point)>,
    /// The last press on a tile's header, for double-click: when, the
    /// module, and where on screen.
    last_header_click: Option<(Instant, u32, Point)>,
    /// The last press on a meter with a clip light, for double-click: when,
    /// the module, the widget, and where on screen.
    last_meter_click: Option<(Instant, u32, usize, Point)>,
    /// The browser key last seen.
    browser_key: Option<u64>,
    /// The focus request key last seen.
    focus_key: Option<u64>,
    /// True for a view that opened for one control: the focus request
    /// standing when it first looks is applied, where any other view only
    /// notes it, as one made before it was there. See
    /// [`CanvasInput::taking_the_standing_focus`].
    takes_standing_focus: bool,
    /// The selection as of the last redraw, to notice one that changed
    /// from outside the canvas.
    selection_seen: Option<Vec<u32>>,
    /// Buttons held from the keyboard, one slot for Space and one for Enter.
    ///
    /// Each key is its own hold. Releasing one leaves a button high while the
    /// other key is still down on it. Replacing a key's hold releases the
    /// button that key was holding, when nothing else is holding it.
    key_holds: [Option<KeyHold>; 2],
    /// The key of each Keys widget last pressed or moved to, so Tab lands
    /// on it again (panel-widgets.md, Keys). Keyed by module and widget.
    keys_last: std::collections::BTreeMap<(u32, usize), u8>,
    /// Modules with lights on screen, as last reported.
    reported_lights: Option<Vec<u32>>,
    /// Modules with controls on screen, as last reported.
    reported_controls: Option<Vec<u32>>,
    /// True from a key press or a focus request until the next pointer
    /// press: a focus that moves meanwhile was moved by the keys, so the
    /// camera reveals it ([`Camera::reveal`]). A press moves no camera.
    keyed: bool,
    /// What had the keys when the canvas last looked: the focused control,
    /// or else the one selected tile, so a change is noticed once.
    revealed: Option<(u32, Option<usize>)>,
    /// What is held on a panel that is edited, and what it last showed.
    panel_edit: panel_edit::EditState,
    /// The moving faces' pictures under the frame budget (`budget.rs`).
    pub(crate) faces: crate::budget::MovingFaces,
    /// Icons view, while it is shown (zoom-to-icons.md).
    icons: Option<icons::IconsView>,
    /// The move from icons view back to tiles, while it runs.
    leaving: Option<icons::Leaving>,
    /// The time of the last event, for a tick due at once.
    last_now: Option<Instant>,
    /// The held shortcut key and the expose hint it shows (`expose_hint.rs`).
    expose_hint: expose_hint::HintState,
    /// What the status line says over the step grid cell under the
    /// pointer, or on the focused cell, as last reported (`grid_input.rs`).
    grid_hint: Option<&'static str>,
    /// The step grid cell this event made current: the module, the grid,
    /// the lane, and the step. Cleared as each event starts, and reported
    /// at its end when it is not the app's current cell already. The app
    /// keeps the current cells (`CanvasModel::current_cells`).
    grid_moved: Option<(u32, usize, usize, usize)>,
}

/// The moment an event arrives in: where the pointer is, where the canvas
/// is, and the time. The driver knows these and the canvas does not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// The pointer in window logical pixels, or `None` when the canvas may
    /// not see it: it is outside the window, or under something drawn above
    /// the canvas.
    pub pointer: Option<Point>,
    /// The canvas's place and size in the window, in logical pixels.
    pub bounds: Rect,
    /// The time of the event. No handler reads the clock itself, so timing
    /// such as a double-click can be tested without waiting.
    pub now: Instant,
}

impl CanvasInput {
    /// A canvas for a view that opens for one control, such as a larger
    /// view of a curve: the focus request standing when it first looks is
    /// applied, as the one it opened for (panel-widgets.md, Larger view).
    pub fn taking_the_standing_focus(mut self) -> Self {
        self.takes_standing_focus = true;
        self
    }

    /// Handles one event and says what it led to.
    pub fn handle(&mut self, model: &CanvasModel<'_>, event: &Event, moment: Moment) -> Reaction {
        self.run(model, Some(event), moment)
    }

    /// Handles something the driver received that means nothing to the
    /// canvas, such as the window moving. The steps that run on every event
    /// still run: the canvas notes its size, lets go of what a pop-up took
    /// over, and checks its hover text.
    pub fn pass(&mut self, model: &CanvasModel<'_>, moment: Moment) -> Reaction {
        self.run(model, None, moment)
    }

    /// Pans the least distance that shows the tile with the keys, when they
    /// moved to another control or tile by a key or a focus request since
    /// the canvas last looked (WCAG 2.2, SC 2.4.11; canvas-accessibility.md,
    /// Revealing the focus). A focus a pointer press moved pans nothing, so
    /// nothing slides under the pointer mid-gesture.
    fn reveal_focus(&mut self, model: &CanvasModel<'_>, bounds: Rect, out: &mut Reaction) {
        let target = match self.focus.control() {
            Some((module, widget)) => Some((module, Some(widget))),
            None => {
                let mut selected = model.selection.iter();
                match (selected.next(), selected.next()) {
                    (Some(&module), None) => Some((module, None)),
                    _ => None,
                }
            }
        };
        if target == self.revealed {
            return;
        }
        self.revealed = target;
        if self.icons.is_some() {
            if let Some((module, _)) = target.filter(|_| self.keyed) {
                model.reveal_in_icons(self, module, bounds, out);
            }
            return;
        }
        // The larger view has one widget, and shows its cell instead
        // (`show_larger_cell`).
        let Some((module, widget)) = target.filter(|_| self.keyed && !model.larger) else {
            return;
        };
        let Some(tile) = model.scene.module(module) else {
            return;
        };
        let rect = tile.bounds();
        let part = widget.and_then(|widget| tile.widget_bounds(widget)).unwrap_or(rect);
        // On a panel alone the control is what must show, never the rest.
        let panel = model.is_panel();
        if panel && widget.is_none() {
            return;
        }
        let rect = if panel { part } else { rect };
        let view = Rect::new(Point::ORIGIN, bounds.size());
        let map = model
            .map
            .and_then(|map| map.bounds(model.scene, self.camera, bounds))
            .map(|map| Rect::new(Point::new(map.x - bounds.x, map.y - bounds.y), map.size()));
        if let Some(camera) = reveal_clear_of(self.camera, rect, part, view, map) {
            self.camera = camera;
            self.animation = None;
            model.hold_panel(self, bounds.size());
            out.emit(CanvasEvent::Camera(self.camera));
            out.redraw();
        }
    }

    /// The shared path of [`CanvasInput::handle`] and [`CanvasInput::pass`].
    fn run(&mut self, model: &CanvasModel<'_>, event: Option<&Event>, moment: Moment) -> Reaction {
        let mut out = Reaction::default();
        // The app has the scrolls of the last reaction by now: it applies
        // each `GridScrolled` before it hands the canvas a new model. A
        // host that runs two reactions on one model, as the app's sync
        // does with the keys the focused part left and then a redraw,
        // relies on no grid key arriving among those keys: a step grid's
        // keys come while the canvas holds the focus, as its own events.
        // A debug build checks that every scroll was given back.
        debug_assert!(
            self.scrolled.iter().all(|(&(module, widget), &first)| {
                model.data.is_none_or(|views| views.first(module, widget) == first)
            }),
            "a step grid's scroll was not given back before the next reaction"
        );
        self.scrolled.clear();
        if model.bar_event(self, event, moment, &mut out) {
            return out;
        }
        // A panel shows beside its scrollbars.
        let moment = Moment {
            bounds: model.panel_view(moment.bounds),
            ..moment
        };
        if model.edit_event(self, event, moment, &mut out) {
            return out;
        }
        // A framing is the canvas's own only until the person acts on the
        // view: a press, a wheel step, or a key press. A pointer move, or a
        // change in the held modifiers, which the host sends with any event,
        // moves nothing.
        if matches!(
            event,
            Some(
                Event::Pointer(PointerEvent::Pressed(_) | PointerEvent::Scrolled(_))
                    | Event::Key(KeyEvent::Pressed { .. })
            )
        ) {
            self.fitted = None;
        }
        let before = self.focus.control();
        let handle_before = self.focus.face_handle().map(|face| face.handle);
        let cell_before = self.focus.grid_cell();
        let key_before = self.focus.piano_key();
        let curve_before = self.focus.curve_part();
        self.grid_moved = None;
        let typed = model.report_typed.then(|| self.focus.typed().cloned()).flatten();
        model.grid_tick(self, moment.now, &mut out);
        model.on_event(self, event, moment.pointer, moment.bounds, moment.now, &mut out);
        model.reveal_grid_cell(self, &mut out);
        match event {
            Some(Event::Pointer(PointerEvent::Pressed(_))) => self.keyed = false,
            Some(Event::Key(KeyEvent::Pressed { .. })) => self.keyed = true,
            _ => {}
        }
        // A key the larger view's grid took shows its cell and its focus
        // ring, which a press leaves off.
        if model.larger
            && matches!(event, Some(Event::Key(KeyEvent::Pressed { .. })))
            && out.taken
            && !matches!(self.interaction, Interaction::Grid { .. })
            && self.focus.grid_cell().is_some()
        {
            self.show_cell = true;
            if self.focus.tab_control().is_none() {
                self.focus.keyed();
                out.redraw();
            }
        }
        self.reveal_focus(model, moment.bounds, &mut out);
        model.show_larger_cell(self, moment.bounds.size(), &mut out);
        self.last_now = Some(moment.now);
        self.tick_faces(model, moment.now, &mut out);
        // Whatever moved the focus, the app hears of it once, here.
        let after = self.focus.control();
        let handle_after = self.focus.face_handle().map(|face| face.handle);
        let cell_after = self.focus.grid_cell();
        let key_after = self.focus.piano_key();
        let curve_after = self.focus.curve_part();
        // The keys on a cell make it the grid's current cell, however they
        // got there: a key, or a screen reader's Focus.
        if let (Some((module, widget)), Some(cell)) = (after, cell_after)
            && (after != before || cell_after.map(|c| (c.lane, c.step)) != cell_before.map(|c| (c.lane, c.step)))
        {
            self.grid_moved = Some((module, widget, cell.lane, cell.step));
        }
        if let Some((module, widget, lane, step)) = self.grid_moved.take()
            && model.current_cell(module, widget) != Some((lane, step))
        {
            out.emit(CanvasEvent::GridCurrent {
                module,
                widget,
                lane,
                step,
            });
        }
        let shows = self
            .focus
            .control()
            .map_or(crate::GridAttribute::Value, |(module, widget)| {
                model.grid_shows(module, widget)
            });
        let crossing =
            (self.focus.control()).is_some_and(|(module, widget)| model.crossings_of(module, widget).is_some());
        let cell = cell_after.map(|cell| FocusedCell {
            lane: cell.lane,
            step: cell.step,
            grab: cell.grab,
            shows,
            crossing,
        });
        if after != before {
            out.emit(CanvasEvent::FocusChanged(after));
            if handle_after.is_some() {
                out.emit(CanvasEvent::HandleFocused(handle_after));
            }
            if cell.is_some() {
                out.emit(CanvasEvent::CellFocused(cell));
            }
            if key_after.is_some() {
                out.emit(CanvasEvent::KeyFocused(key_after));
            }
            if curve_after.is_some() {
                out.emit(CanvasEvent::CurveFocused(curve_after.map(FocusedCurve::from)));
            }
        } else if key_after != key_before {
            out.emit(CanvasEvent::KeyFocused(key_after));
        } else if curve_after != curve_before {
            out.emit(CanvasEvent::CurveFocused(curve_after.map(FocusedCurve::from)));
        } else if handle_after != handle_before {
            out.emit(CanvasEvent::HandleFocused(handle_after));
        } else if cell_after != cell_before {
            out.emit(CanvasEvent::CellFocused(cell));
        } else if model.report_typed && typed.as_ref() != self.focus.typed() {
            out.emit(CanvasEvent::TypedFieldChanged);
        }
        if std::mem::take(&mut self.let_go) {
            out.emit(CanvasEvent::GridLetGo);
        }
        out
    }

    /// Something else in the window has the keys now: what they were
    /// holding here lets go, since their releases go there.
    pub fn keys_left(&mut self, model: &CanvasModel<'_>) -> Reaction {
        let mut out = Reaction::default();
        model.release_every_key_hold(self, &mut out);
        out
    }

    /// The control with keyboard focus: its module ID and the widget's
    /// index in the module's panel.
    pub fn focused_control(&self) -> Option<(u32, usize)> {
        self.focus.control()
    }

    /// Frames the patch or level again at the canvas's size now, when the
    /// last redraw framed it at another size and no press, wheel step, or
    /// key press came since. A host whose redraw ran before a layout resized the
    /// canvas calls it once the new size is known: opening a sub-patch
    /// shows the breadcrumb, which takes room from the canvas in the same
    /// update that changed the level. A camera the person moved, or one a
    /// level kept from an earlier visit, is left as it is.
    pub fn refit(&mut self, model: &CanvasModel<'_>, moment: Moment) -> Reaction {
        let mut out = Reaction::default();
        let size = moment.bounds.size();
        // A placement at the size framed for keeps the framing the canvas's,
        // so a later resize still frames again.
        // A panel is held in view at any size, where it was scrolled to.
        let fits = !model.is_panel() && size.width > 0.0;
        if self.fitted.is_some_and(|fitted| fitted != size) && fits {
            model.fit(self, size);
            self.fitted = Some(size);
            out.redraw();
            out.emit(CanvasEvent::Camera(self.camera));
        }
        out
    }

    /// The part whose hover text shows now, if any.
    pub fn hover_text_shown(&self) -> Option<crate::hover::HoverTarget> {
        self.hover_text.shown()
    }

    /// Hides the hover text shown for the pointer, for an Escape the host's
    /// runtime heard before the focus (ui-layer.md, section 5, rule 11). It
    /// stays hidden until its target changes. Returns true if such text was
    /// shown. Text shown for the focus is left to the canvas's own Escape,
    /// which hears it while the canvas has the keys.
    pub fn dismiss_hover_text(&mut self) -> bool {
        self.hover_text.shown_for_pointer() && self.hover_text.dismiss()
    }

    /// True while a select's choice list is open, over the canvas.
    pub fn list_open(&self) -> bool {
        self.focus.popup().is_some()
    }

    /// True while the measuring animation runs: the host gives the canvas
    /// a [`CanvasInput::animation_frame`] at each display refresh until it
    /// stops.
    pub fn animating(&self, model: &CanvasModel<'_>) -> bool {
        model.animate
    }

    /// One step of the measuring animation, at an animation frame: moves
    /// the camera and asks for a frame, and reports nothing, since a frame
    /// runs no update (ui-layer.md, section 9, rule 4). The camera stays
    /// the canvas's while it moves; the lights on screen and the traces'
    /// detail are reported once, at the first redraw after the animation
    /// ends, which puts the camera back. So the bench measures drawing, not
    /// the app's work for each step.
    pub fn animation_frame(&mut self, model: &CanvasModel<'_>, moment: Moment) -> Reaction {
        let mut out = Reaction::default();
        if model.animate {
            let (start, base) = *self.animation.get_or_insert((moment.now, self.camera));
            let t = (moment.now - start).as_secs_f32();
            self.camera = animated(base, moment.bounds.size(), t);
            out.redraw();
        }
        out
    }

    /// When the canvas next needs to wake with no input, if it does: the
    /// earliest of an edit group closing, hover text appearing, a moving
    /// face's tick, and the hint of a held shortcut key.
    ///
    /// This is a fact of the state, so it can be asked at any time and
    /// gives the same answer until an event changes it. The driver wakes
    /// the canvas with an [`Event::Redraw`] at or after that time.
    pub fn next_deadline(&self, model: &CanvasModel<'_>) -> Option<Instant> {
        let edit_group = match model.edit_group {
            EditGroupView::Open { due } => Some(due),
            _ => None,
        };
        let faces = (!model.reduced_motion && self.faces.waiting(&model.moving_faces(self)))
            .then(|| self.faces.budget.next_tick().or(self.last_now))
            .flatten();
        let hint = self.expose_hint.due().filter(|_| model.expose_tip.is_some());
        let grid = CanvasModel::grid_due(self);
        [
            edit_group,
            self.hover_text.due(),
            faces,
            hint,
            grid,
            self.icons_due(model),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Notes the canvas's last frame: how long the shell measured it took
    /// to build and upload, and the units it built, which the host counts
    /// with [`FrameCache::built`]. The frame budget learns from it what a
    /// unit costs (module-faces.md, rule 5).
    pub fn frame_measured(&mut self, took: std::time::Duration, units: u32) {
        self.faces.budget.measured(took, units);
    }

    /// What one unit of drawing costs, as the frame budget last learned it
    /// from the shell's frame times; `None` before the first.
    pub fn unit_cost(&self) -> Option<std::time::Duration> {
        self.faces.budget.unit()
    }

    /// True for a moving face the frame budget stepped down.
    pub fn is_simplified(&self, module: u32, widget: usize) -> bool {
        self.faces.is_simplified((module, widget))
    }

    /// One tick of the moving faces' budget at `now`, when one is due: the
    /// pictures it lets draw ask for a frame, and the first face stepped
    /// down, or the last stepped back up, is reported. With reduced motion
    /// each face shows its snapshot as it comes, so nothing is held.
    fn tick_faces(&mut self, model: &CanvasModel<'_>, now: Instant, out: &mut Reaction) {
        if model.reduced_motion {
            if let Some(simplified) = self.faces.clear() {
                out.emit(CanvasEvent::FacesSimplified(simplified));
            }
            return;
        }
        let faces = model.moving_faces(self);
        let (redraw, simplified) = self.faces.tick(now, &faces);
        if redraw {
            out.redraw();
        }
        if let Some(simplified) = simplified {
            out.emit(CanvasEvent::FacesSimplified(simplified));
        }
    }

    /// The pointer shape to show: the one of the gesture in progress, or
    /// else, with the pointer over the canvas, the one for what is under it.
    pub fn cursor(&self, model: &CanvasModel<'_>, pointer_over: bool) -> Cursor {
        // A press on a panel's choice drags no tile.
        let on_panel = model.is_panel() && matches!(self.interaction, Interaction::Moving { .. });
        match self.interaction.cursor().filter(|_| !on_panel) {
            Some(gesture) => gesture,
            None if model.edits_panel() && (pointer_over || self.holds_edit()) => model.edit_cursor(self),
            None if pointer_over => model.hover_interaction(self),
            None => Cursor::default(),
        }
    }

    /// The state for one still image: the camera, focus, pointer, pin, and
    /// drag that `still` describes, as if input had led there.
    pub fn still(model: &CanvasModel<'_>, still: Still, now: Instant) -> Self {
        model.still_state(still, now)
    }

    /// Where the canvas is in the window and how it looks at the patch, for
    /// the control channel.
    pub fn view(&self, bounds: Rect) -> CanvasView {
        CanvasView {
            bounds,
            camera: self.camera,
            icons: self.icons.as_ref().map(|icons| icons.camera),
        }
    }

    /// What the pointer is on, what is pinned, and the drag in progress,
    /// for the control channel.
    pub fn pointer(&self, model: &CanvasModel<'_>) -> CanvasPointer {
        CanvasPointer {
            hover: self.hover.filter(|hit| *hit != Hit::Nothing),
            pinned: model.pin(self),
            drag: PointerDrag::of(&self.interaction),
        }
    }

    /// The open choice list for the accessibility tree, in a canvas at
    /// `canvas` in the window. On a panel it is beside the scrollbars, as it
    /// is drawn and clicked.
    pub fn open_list(&self, model: &CanvasModel<'_>, canvas: Rect) -> Option<CanvasList> {
        let popup = self.focus.popup()?;
        let control = self.focus.control()?;
        let view = model.panel_view(canvas);
        let list = model.select_popup_bounds(self, Rect::new(Point::ORIGIN, view.size()))?;
        Some(CanvasList {
            control,
            highlight: popup.highlight,
            scroll: popup.scroll,
            bounds: Rect::new(Point::new(canvas.x + list.x, canvas.y + list.y), list.size()),
        })
    }

    /// The open field for the control channel and the accessibility tree.
    pub fn typed_field(&self, model: &CanvasModel<'_>, canvas: Rect) -> Option<CanvasTyped> {
        self.typed(model, canvas)
    }

    /// The open field for the control channel and the accessibility tree.
    pub(crate) fn typed(&self, model: &CanvasModel<'_>, canvas: Rect) -> Option<CanvasTyped> {
        let (module, widget) = self.focus.control()?;
        let field = self.focus.typed()?;
        let bounds = model.typed_field_bounds(self, model.panel_view(canvas))?;
        Some(CanvasTyped {
            module,
            widget,
            text: field.draft.text.clone(),
            caret: field.caret,
            anchor: field.anchor,
            bounds: Rect::new(Point::new(canvas.x + bounds.x, canvas.y + bounds.y), bounds.size()),
            cell: field.cell,
        })
    }

    /// The control whose value shows in place of its label: the one being
    /// turned, the box twin of a face handle being dragged, so the box the
    /// hand moves lights with it (module-faces.md, The contour form,
    /// Handles), or else the one with keyboard focus.
    fn value_shown(&self) -> Option<(u32, usize)> {
        match self.interaction {
            Interaction::Turning { module, widget, .. } => Some((module, widget)),
            Interaction::Handle { module, axes, .. } => axes.iter().flatten().next().map(|(twin, ..)| (module, *twin)),
            _ => self.focus.control(),
        }
    }

    /// The tile drawn at Full at every zoom: the one the keyboard focus is
    /// on, the one whose port the keys follow, or the one whose control has
    /// the focus (visual-system.md, Level of detail, F4).
    pub(crate) fn full_tile(&self, model: &CanvasModel<'_>) -> Option<u32> {
        model
            .focused_tile
            .or(model.focused_port.map(|port| port.module))
            .or(self.focus.control().map(|(module, _)| module))
    }

    fn hit_radius(&self) -> f32 {
        // At least 7 screen pixels, so ports stay easy to grab when zoomed
        // out. At most a quarter of a tile's width, so the middle of a tile
        // always grabs the tile, not a port.
        PORT_HIT_RADIUS
            .max(PORT_MIN_PX / self.camera.zoom)
            .min(TILE_WIDTH * 0.25)
    }
}

/// One key holding one button, or one key of a Keys widget, down.
#[derive(Clone, Copy)]
struct KeyHold {
    key: Key,
    module: u32,
    widget: usize,
    /// The key of a Keys widget it plays, from C, or `None` for a button.
    piano: Option<u8>,
}

/// True when a press at `screen` is the second click of a double-click
/// after the `last` press.
fn double_click(last: Option<(Instant, Point)>, screen: Point, now: Instant) -> bool {
    last.is_some_and(|(at, point)| {
        now.saturating_duration_since(at) < DOUBLE_CLICK && point.distance(screen) < DOUBLE_CLICK_SLOP
    })
}

/// The pointer's place measured from the top-left corner of `bounds`.
fn relative(pointer: Option<Point>, bounds: Rect) -> Option<Point> {
    pointer.map(|p| Point::new(p.x - bounds.x, p.y - bounds.y))
}

/// What a tile draws at a zoom: the steps of visual-system.md, Level of
/// detail. Each step's edge is a zoom from `Style::detail_zooms`, compared
/// with no rounding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Detail {
    /// Everything: the face in full, the controls, labels, values, and jacks
    /// with their activity rings. At the default zoom and closer.
    Full,
    /// The controls, labels, values, and jacks; a face shows its main mark
    /// and a trace display its simple form.
    Reduced,
    /// The header (its icon and name) and the jacks, with their shape and
    /// fill: no rows, controls, labels, or activity rings.
    HeaderAndJacks,
}

/// The step a tile at `zoom` draws, unless it is the focused tile, which
/// draws at Full at every zoom (`CanvasInput::full_tile`).
pub fn detail(zoom: f32) -> Detail {
    let zooms = DARK.detail_zooms();
    if zoom >= zooms.full {
        Detail::Full
    } else if zoom >= zooms.reduced {
        Detail::Reduced
    } else {
        Detail::HeaderAndJacks
    }
}

/// The step `module` draws: Full for the focused tile `full`, else the
/// zoom's.
pub(crate) fn tile_detail(zoom: f32, module: u32, full: Option<u32>) -> Detail {
    Steps::new(zoom, full).of(module)
}

/// The step each tile draws in one frame: the zoom's, but the focused
/// tile's, which is Full at every zoom (visual-system.md, Level of
/// detail). A cache whose content depends on the step keys on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Steps {
    /// The zoom's step.
    pub zoom: Detail,
    /// The tile drawn at Full whatever the zoom: the one that holds the
    /// keyboard focus, or whose part does. `None` at the Full step, where
    /// every tile is at Full anyway.
    pub full: Option<u32>,
    /// True while motion is reduced: a display at Full keeps a row for its
    /// snapshot's age (module-faces.md, Reduced motion).
    pub reduced_motion: bool,
}

impl Default for Steps {
    /// Every tile at Full.
    fn default() -> Self {
        Self {
            zoom: Detail::Full,
            full: None,
            reduced_motion: false,
        }
    }
}

impl Steps {
    /// The steps at `zoom`, with `full` the focused tile.
    pub fn new(zoom: f32, full: Option<u32>) -> Self {
        let zoom = detail(zoom);
        Self {
            zoom,
            full: full.filter(|_| zoom != Detail::Full),
            reduced_motion: false,
        }
    }

    /// The same steps, with motion reduced or not.
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    /// True when `module`'s still snapshots show their age, so they keep a
    /// row for it: at Full, while motion is reduced.
    pub fn shows_age(self, module: u32) -> bool {
        self.reduced_motion && self.of(module) == Detail::Full
    }

    /// The step `module` draws.
    pub fn of(self, module: u32) -> Detail {
        if Some(module) == self.full {
            Detail::Full
        } else {
            self.zoom
        }
    }

    /// These steps as the control cache sees them. The controls draw the
    /// same at Full and Reduced, so with no face every tile is at Full
    /// until the header-and-jacks step, and a focus move at Reduced
    /// rebuilds nothing. A face draws only its main mark at Reduced, and a
    /// still snapshot keeps its age row only at Full, so with `faces` or
    /// with motion reduced the cache keys on the steps themselves
    /// (panel-widgets.md, rule 9).
    pub fn for_controls(self, faces: bool) -> Self {
        if faces || self.reduced_motion || self.zoom == Detail::HeaderAndJacks {
            self
        } else {
            Self::default()
        }
    }

    /// These steps as the step grids see them. A grid draws the same at
    /// Full and Reduced, and motion does not change it, so above the
    /// header-and-jacks step every tile draws its grids and a focus move
    /// builds and uploads nothing. At that step only the tile at Full draws
    /// one, so the focus counts there.
    pub fn for_grids(self) -> Self {
        if self.zoom == Detail::HeaderAndJacks {
            Self {
                reduced_motion: false,
                ..self
            }
        } else {
            Self::default()
        }
    }
}

/// Modules with a light or meter on screen, at a step where they are drawn:
/// every one but at the header-and-jacks step, where only the focused tile
/// `full` draws them, so its live values still move.
fn visible_lights(scene: &Scene, camera: &Camera, size: Size, full: Option<u32>) -> Vec<u32> {
    let visible = camera.visible(size);
    scene
        .modules()
        .iter()
        .filter(|m| tile_detail(camera.zoom, m.id, full) != Detail::HeaderAndJacks)
        .filter(|m| m.panel.widgets.iter().any(|w| w.reads_live()) && m.bounds().intersects(visible))
        .map(|m| m.id)
        .collect()
}

/// Modules with a control on screen, at a step where controls are drawn:
/// the ones whose live dots need moving (ui-layer.md, section 2, rule 8).
fn visible_controls(scene: &Scene, camera: &Camera, size: Size, full: Option<u32>) -> Vec<u32> {
    let visible = camera.visible(size);
    scene
        .modules()
        .iter()
        .filter(|m| tile_detail(camera.zoom, m.id, full) != Detail::HeaderAndJacks)
        .filter(|m| m.panel.widgets.iter().any(|w| w.is_control()) && m.bounds().intersects(visible))
        .map(|m| m.id)
        .collect()
}

/// A slow figure-eight pan with a zoom swing, around the starting view.
fn animated(base: Camera, size: Size, t: f32) -> Camera {
    let centre = base.to_world(Point::new(size.width * 0.5, size.height * 0.5));
    let zoom = (base.zoom * (1.0 + 0.4 * (t * 0.45).sin())).clamp(crate::camera::MIN_ZOOM, crate::camera::MAX_ZOOM);
    let reach = 0.25 * size.width / base.zoom;
    let target = Point::new(
        centre.x + reach * (t * 0.31).sin(),
        centre.y + 0.5 * reach * (t * 0.62).sin(),
    );
    Camera {
        origin: Point::new(target.x - size.width * 0.5 / zoom, target.y - size.height * 0.5 / zoom),
        zoom,
    }
}

#[cfg(test)]
mod tests;

/// Where the camera goes to show `tile` (and its focused `part`) in `view`,
/// clear of the patch map floating over the canvas's corner, or `None` when
/// no pan is needed (canvas-accessibility.md, section 6a, rule 42).
///
/// The map is a box in the bottom-right corner, so what it leaves free is
/// not one rectangle. The full view is tried first; if the tile would then
/// sit under the map, the view above the map and the view left of it are
/// tried, and the one that pans less while keeping the tile clear wins. A
/// tile no cut clears takes the cut that pans less.
fn reveal_clear_of(camera: Camera, tile: Rect, part: Rect, view: Rect, map: Option<Rect>) -> Option<Camera> {
    let margin = crate::camera::REVEAL_MARGIN;
    let screen = |camera: Camera| {
        let start = camera.to_screen(Point::new(tile.x, tile.y));
        Rect::new(start, Size::new(tile.width * camera.zoom, tile.height * camera.zoom))
    };
    let try_view = |view: Rect| {
        let mut moved = camera;
        moved.reveal(tile, part, view, margin);
        moved
    };
    let full = try_view(view);
    let Some(map) = map.filter(|map| screen(full).intersects(*map)) else {
        return (full != camera).then_some(full);
    };
    let above = Rect::new(view.position(), Size::new(view.width, (map.y - view.y).max(0.0)));
    let left = Rect::new(view.position(), Size::new((map.x - view.x).max(0.0), view.height));
    let distance = |moved: Camera| moved.origin.distance(camera.origin);
    let mut cuts = [try_view(above), try_view(left)];
    cuts.sort_by(|a, b| distance(*a).total_cmp(&distance(*b)));
    let best = cuts
        .iter()
        .copied()
        .find(|moved| !screen(*moved).intersects(map))
        .unwrap_or(cuts[0]);
    (best != camera).then_some(best)
}
