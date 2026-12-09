//! What the canvas shows: modules, ports, and cables in world coordinates.
//!
//! The application builds a [`Scene`] from its own data model and passes it to
//! the canvas. The canvas never edits the scene. It reports gestures as
//! messages, and the application changes its model and the scene.

use loom_style::{DARK, SignalRole};
use loom_ui_core::{Point, Rect, Size, Vector};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

/// Size of the snap grid and the panel's unit, in world units. Tile
/// geometry is layout, not look, so it is read from the one definition when
/// the canvas builds, never from a borrowed style: a style changes no
/// tile's size, and no saved patch moves (visual-system.md, How the
/// definition is built).
pub const GRID: f32 = DARK.canvas.tile.grid;
/// The fewest grid units a tile is wide.
pub const MIN_COLUMNS: u8 = 11;
/// Width of a module tile with a small or empty panel: [`MIN_COLUMNS`]
/// grid units.
pub const TILE_WIDTH: f32 = MIN_COLUMNS as f32 * GRID;
/// Width of each port label column, in grid units: a tile is at least two
/// of them wide.
pub const LABEL_COLUMNS: u8 = 4;
/// Space between the last port row and the panel.
const PANEL_TOP: f32 = DARK.canvas.tile.panel_top;
/// Height of the title row at the top of a tile.
pub const HEADER: f32 = DARK.canvas.tile.header;
/// Height of one port row: the port's pointer target.
pub const ROW: f32 = DARK.canvas.tile.row;
/// Space under the panel, or under the last port row.
pub const PADDING: f32 = DARK.canvas.tile.padding;
/// How far from a jack's centre a press still takes the port, outside its
/// row: half a row, so the part of the target outside the tile is as tall
/// as the row inside it.
pub const PORT_HIT_RADIUS: f32 = ROW * 0.5;
/// How close another tile may come to a badge's usual place before the
/// badge moves inside its own tile (`docs/design/modulation.md`, Seeing
/// assignments). One grid unit: more than a port sticks out, plus the end
/// of the cable that runs into it.
const BADGE_CLEARANCE: f32 = GRID;

/// The transport signal an unconnected input follows (`docs/design/clock.md`,
/// Default inputs). Mirrors `loom_core::PortDefault`, so the canvas does not
/// depend on the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportSignal {
    /// The bar phase.
    BarPhase,
    /// The beat phase.
    BeatPhase,
    /// The play gate.
    Playing,
    /// The transport's reset trigger.
    Reset,
}

impl TransportSignal {
    /// The line the port's hover text adds, so the transport signals, which share
    /// one mark, can be told apart (panels.md, Clock mark on transport inputs).
    pub fn hover_line(self) -> &'static str {
        match self {
            Self::BarPhase => "Follows the bar phase while nothing is connected.",
            Self::BeatPhase => "Follows the beat phase while nothing is connected.",
            Self::Playing => "Follows the transport's play gate while nothing is connected.",
            Self::Reset => "Follows the transport's reset while nothing is connected.",
        }
    }

    /// A short stable name, for the UI snapshot.
    pub fn name(self) -> &'static str {
        match self {
            Self::BarPhase => "bar_phase",
            Self::BeatPhase => "beat_phase",
            Self::Playing => "playing",
            Self::Reset => "transport_reset",
        }
    }
}

/// How a port's jack is drawn: the second cue of its signal type, after its
/// colour, so signal types do not rely on colour alone (NFR-UX-03,
/// ADR-0052, rule 2). The style gives each shape its sizes.
pub use loom_style::JackShape as PortShape;

/// The extra text that shows when the pointer rests on a port or control
/// (panels.md, Labels and hover text). Its first line is the label, or the
/// title of what draws none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HoverText {
    /// The first line of something that draws no label, such as a meter
    /// with a peak readout in its caption's row. Empty for the rest, which
    /// say their label there.
    pub title: String,
    /// What it does, in one sentence.
    pub description: String,
    /// The stable name used in patch files, or `None` when it reads the
    /// same as the label.
    pub name: Option<String>,
    /// One more line, between the description and the name: what a
    /// control stands for on a sub-patch's surface ("Exposed as Cutoff"),
    /// or what a surface control moves inside ("Controls Filter › Cutoff")
    /// (sub-patches.md, Exposing).
    pub note: Option<String>,
    /// On a port: what it carries and whether it is connected, and for an
    /// unconnected input what it reads ("Audio input. Not connected, reads
    /// 0."), so the words match the jack's shape and fill
    /// (visual-system.md, Jacks).
    pub connection: Option<String>,
}

impl HoverText {
    /// Hover text for a port or parameter. The name is kept only when it
    /// differs from the label other than in letter case, so "cutoff" does
    /// not repeat under "Cutoff".
    pub fn new(label: &str, description: &str, name: &str) -> Self {
        Self {
            description: description.to_string(),
            name: (!name.eq_ignore_ascii_case(label)).then(|| name.to_string()),
            ..Self::default()
        }
    }

    /// The same, for something that draws no label.
    pub fn titled(self, title: &str) -> Self {
        Self {
            title: title.to_string(),
            ..self
        }
    }
}

/// One input or output port.
#[derive(Debug, Clone)]
pub struct PortView {
    /// Label shown next to the port when zoomed in.
    pub label: String,
    /// Shown below the label when the pointer rests on the port.
    pub hover: HoverText,
    /// The signal it carries: the canvas draws its jack and its cables in
    /// this role's colour, read from the style (ADR-0054).
    pub signal: SignalRole,
    /// Marker shape.
    pub shape: PortShape,
    /// On an output: how many modulation assignments it drives, counting
    /// those that are off. 0 shows no badge (`docs/design/modulation.md`,
    /// Seeing assignments).
    pub badge: u32,
    /// On an input with no cable: the transport signal it follows, if its
    /// default is one. `Some` shows the clock mark (panels.md, Clock mark on
    /// transport inputs). The app sets it from the descriptor and the cables.
    pub follows_transport: Option<TransportSignal>,
}

/// The label and hover text of one value of a widget that binds two. Each
/// edge of an XY pad and each handle of a range has its parameter's text
/// (panel-widgets.md, XY pad).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartText {
    /// The parameter's label.
    pub label: String,
    /// The parameter's hover text.
    pub hover: HoverText,
}

/// What a widget on a panel is. Mirrors `loom_core::WidgetKind`, so the
/// canvas does not depend on the engine.
#[derive(Debug, Clone, PartialEq)]
pub enum WidgetViewKind {
    /// A dial. `steps` is the number of steps across its range for a
    /// whole-number parameter, or 0 for a continuous one.
    Knob {
        /// Steps across the range, or 0.
        steps: u32,
    },
    /// Off or on.
    Toggle,
    /// One button per option, top option first.
    Radio {
        /// Option labels.
        options: Vec<String>,
    },
    /// A straight track with a handle (panel-widgets.md, Fader).
    Fader {
        /// True for a vertical track, false for a horizontal one.
        vertical: bool,
        /// Whole-number values to step through, or 0, as for a knob.
        steps: u32,
    },
    /// A square with a point (panel-widgets.md, XY pad).
    XyPad {
        /// The text of `x`, then of `y`.
        parts: Box<[PartText; 2]>,
    },
    /// A track with two handles (panel-widgets.md, Range).
    Range {
        /// True for a vertical track, false for a horizontal one.
        vertical: bool,
        /// The text of `low`, then of `high`.
        parts: Box<[PartText; 2]>,
    },
    /// A value shown as text in a box (panel-widgets.md, Number).
    Number {
        /// Whole-number values to step through, or 0, as for a knob.
        steps: u32,
        /// What one arrow key press adds, as a share of the range, when the
        /// parameter declares its own step. Otherwise 0, as for a knob.
        key_step: f32,
    },
    /// Compact choice box with a pop-up list.
    Select {
        /// Option labels.
        options: Vec<String>,
        /// Set for an app list: a select list whose choices and current
        /// choice the app gives, bound to no parameter (panel-widgets.md,
        /// App list). `None` for a select list of a parameter.
        app: Option<AppList>,
    },
    /// A row of joined buttons, one per option (panel-widgets.md,
    /// Segmented control).
    Segmented {
        /// Option labels, left to right.
        options: Vec<String>,
        /// Width in panel grid units.
        width: u8,
    },
    /// A brightness.
    Light,
    /// A display value as text, in a box (panel-widgets.md, Readout).
    Readout {
        /// Width in panel grid units.
        width: u8,
    },
    /// A level meter: an RMS bar and a peak line. The bar starts from `zero`,
    /// from 0 at the bottom to 1 at the top. Above 0, the meter shows a display
    /// value that runs below 0, such as gain reduction, with no peak line.
    Meter {
        /// Where the bar starts.
        zero: f32,
        /// True for a meter on an output, with a clip light above the bar and
        /// a peak hold readout below it (`docs/design/panels.md`, Meter widget).
        clips: bool,
    },
    /// A scope: a frame, and the trace the app sets in
    /// [`crate::ScopeTraces`].
    Scope {
        /// The signal it shows, whose colour its line takes (panels.md,
        /// Drawing the scope trace).
        signal: SignalRole,
    },
    /// A level history: a frame, and the columns the app sets in
    /// [`crate::ScopeTraces`] (panel-widgets.md, Level history).
    LevelHistory,
    /// A spectrum: a frame, and the line the app sets in
    /// [`crate::ScopeTraces`] (panel-widgets.md, Spectrum).
    Spectrum,
    /// An XY scope: a frame, a cross at 0, and the line the app sets in
    /// [`crate::ScopeTraces`] (panel-widgets.md, XY scope).
    XyScope,
    /// Read-only result shape sampled from parameters.
    Shape {
        /// Width in panel grid units.
        width: u8,
        /// The signal of the output it describes, whose colour its line
        /// takes; `None` when no output is bound, and the line is dim text
        /// (panel-widgets.md, Read-only shape preview).
        signal: Option<SignalRole>,
        /// True when it is decoration only, which the accessibility tree
        /// leaves out.
        decorative: bool,
    },
    /// A large button. Its gesture depends on the mode stored with its value.
    Button,
    /// A module face (module-faces.md): not a control, but a focus stop,
    /// and its handles are hit targets.
    Face(Box<crate::face::FaceView>),
    /// A step grid on a pattern slot (panel-widgets.md, Step grid): not a
    /// control. Its cells are drawn from [`crate::DataViews`], in a buffer
    /// of their own.
    Grid(Box<crate::GridView>),
    /// A curve on a curve slot (panel-widgets.md, Curve): not a control,
    /// but a focus stop. Its picture is drawn from [`crate::DataViews`], in
    /// the step grids' buffer.
    Curve(Box<crate::CurveView>),
    /// A line of text with no control under it, as an empty slot's note:
    /// its label is the text. Not a control, never focused or hit
    /// (sub-patches.md, Empty slots).
    Note {
        /// Width in grid units.
        width: u8,
    },
}

impl WidgetViewKind {
    /// True for a one-number control: a knob, a fader, or a number box. Code
    /// that treats them alike asks this, not a list.
    pub fn is_one_number(&self) -> bool {
        matches!(self, Self::Knob { .. } | Self::Fader { .. } | Self::Number { .. })
    }

    /// The text of each value of a widget that binds two, or `None`.
    pub fn parts(&self) -> Option<&[PartText; 2]> {
        match self {
            Self::XyPad { parts } | Self::Range { parts, .. } => Some(parts),
            _ => None,
        }
    }

    /// True for a widget that binds two values.
    pub fn is_two_numbers(&self) -> bool {
        self.parts().is_some()
    }

    /// True for a display that takes a resized tile's extra size. A new kind
    /// that grows belongs here, so its tile gets a handle and the widget
    /// fills the room (`docs/design/panels.md`, Resizable tiles).
    pub fn is_growable(&self) -> bool {
        matches!(
            self,
            Self::Scope { .. } | Self::LevelHistory | Self::Spectrum | Self::XyScope | Self::Meter { .. }
        )
    }

    /// True for a display drawn from [`crate::ScopeTraces`], in its own
    /// buffer.
    pub fn draws_a_trace(&self) -> bool {
        matches!(
            self,
            Self::Scope { .. } | Self::LevelHistory | Self::Spectrum | Self::XyScope
        ) || matches!(self, Self::Face(face) if face.measured)
    }
}

/// What makes a select list an app list (panel-widgets.md, App list): its
/// choices and current choice come from the app, not from a parameter, so a
/// pick is a [`crate::CanvasEvent::AppListPicked`] the app applies, as view
/// state or as an edit of the module's data. It keeps a select list's keys,
/// list, hover text, and screen reader node, and nothing learns or
/// modulates it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AppList {
    /// The choice a double-click resets it to. `None` for a list a
    /// double-click does not change, such as a chord list, where a reset
    /// would be an edit.
    pub reset: Option<usize>,
    /// Moves whenever the app gives the list other choices, so a pick made
    /// in a list opened before the change is known as stale and dropped
    /// (p2-modules.md, The chord picker). 0 for a list whose choices never
    /// change.
    pub generation: u64,
    /// Why the list has nothing to choose, while it has nothing: it keeps
    /// the focus, but opens for nobody, the arrows step nothing, and it
    /// draws no down mark. The reason is its hover text's value line and
    /// its screen reader description (panel-widgets.md, App list). `None`
    /// for a list in use.
    pub inert: Option<&'static str>,
}

/// One widget on a panel, placed in grid units from the panel's corner.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetView {
    /// What it is.
    pub kind: WidgetViewKind,
    /// Column of its top-left corner.
    pub x: u8,
    /// Row of its top-left corner.
    pub y: u8,
    /// Label drawn with it.
    pub label: String,
    /// Shown below the label when the pointer rests on a control. Empty
    /// for lights and meters, which have no hover text.
    pub hover: HoverText,
    /// True while the module's mode does not use this control (ADR-0030).
    /// A hidden widget has no bounds, so it is not drawn, hit, or focused.
    pub hidden: bool,
    /// True for a control inside a sub-patch that is exposed on its
    /// surface. It gets a small square at its corner, a shape and not only
    /// a colour (sub-patches.md, Exposing; NFR-UX-03).
    pub exposed: bool,
    /// True for a control with nothing behind it, such as a surface control
    /// bound to an empty slot's role parameter: it is drawn, but not a
    /// control, so Tab, the arrow keys, and the pointer pass it by
    /// (sub-patches.md, Empty slots).
    pub inert: bool,
    /// The size a module's own panel gave a widget, or a designed panel gave
    /// one that can grow, in grid units, or `None` for its kind's own.
    pub given_size: Option<(u8, u8)>,
    /// True when a dropped output makes a modulation assignment on it. The
    /// app sets it from the descriptor's rule
    /// (`loom_core::control_takes_modulation`), the one the inspector and
    /// the matrix use, since the canvas does not see descriptors (#431).
    /// The canvas also asks [`Scene::is_live_control`], which refuses a drop
    /// on a schedule edit's control on its own.
    pub takes_modulation: bool,
}

/// A shape preview's height in grid units.
pub(crate) const SHAPE_ROWS: u8 = 5;

impl WidgetView {
    /// The first line of its hover text: its label, or its title while it
    /// draws no label.
    pub fn hover_title(&self) -> &str {
        if self.label.is_empty() {
            &self.hover.title
        } else {
            &self.label
        }
    }

    /// Width and height in grid units. Must match `Widget::size` in
    /// `loom-core`.
    pub fn size(&self) -> (u8, u8) {
        if let Some(size) = self.given_size {
            return size;
        }
        match &self.kind {
            WidgetViewKind::Knob { .. } => (3, 3),
            WidgetViewKind::Fader { vertical: true, .. } | WidgetViewKind::Range { vertical: true, .. } => (2, 6),
            WidgetViewKind::Fader { vertical: false, .. } | WidgetViewKind::Range { vertical: false, .. } => (6, 2),
            WidgetViewKind::XyPad { .. } => (6, 6),
            WidgetViewKind::Number { .. } => (5, 2),
            WidgetViewKind::Readout { width } => (*width, 2),
            WidgetViewKind::Meter { .. } => (3, 6),
            WidgetViewKind::Scope { .. } => (9, 5),
            WidgetViewKind::LevelHistory => (9, 6),
            WidgetViewKind::Spectrum => (9, 5),
            WidgetViewKind::XyScope => (6, 6),
            WidgetViewKind::Shape { width, .. } => (*width, SHAPE_ROWS),
            WidgetViewKind::Toggle | WidgetViewKind::Light => (3, 2),
            WidgetViewKind::Button => (6, 3),
            WidgetViewKind::Radio { options } => (6, 2 * options.len() as u8 + 1),
            WidgetViewKind::Select { .. } => (6, 2),
            WidgetViewKind::Segmented { width, .. } => (*width, 2),
            WidgetViewKind::Note { width } => (*width, 1),
            WidgetViewKind::Face(face) => (face.width, face.height),
            WidgetViewKind::Grid(grid) => grid.size(),
            WidgetViewKind::Curve(curve) => curve.size,
        }
    }

    /// Whether a focused control's value replaces its caption on the tile.
    pub fn value_replaces_caption(&self) -> bool {
        self.is_control()
            && matches!(
                self.kind,
                WidgetViewKind::Knob { .. }
                    | WidgetViewKind::Fader { .. }
                    | WidgetViewKind::Range { .. }
                    | WidgetViewKind::XyPad { .. }
            )
    }

    /// Whether Enter opens the exact-value editor on this widget.
    pub fn accepts_typed_value(&self) -> bool {
        !self.hidden && !self.inert && self.kind.is_one_number()
    }

    /// True for a control MIDI learn arms: every control but an app list,
    /// which binds no parameter. A press or a key in learn mode acts on an
    /// app list as usual.
    pub fn learns(&self) -> bool {
        self.is_control() && !matches!(self.kind, WidgetViewKind::Select { app: Some(_), .. })
    }

    /// The app list this widget is, or `None` for any other widget.
    pub fn app_list(&self) -> Option<AppList> {
        match self.kind {
            WidgetViewKind::Select { app, .. } => app,
            _ => None,
        }
    }

    /// True for widgets the user operates (all but lights, meters, scopes,
    /// notes, and an inert control).
    pub fn is_control(&self) -> bool {
        !self.inert
            && !matches!(
                self.kind,
                WidgetViewKind::Light
                    | WidgetViewKind::Readout { .. }
                    | WidgetViewKind::Meter { .. }
                    | WidgetViewKind::Scope { .. }
                    | WidgetViewKind::LevelHistory
                    | WidgetViewKind::Spectrum
                    | WidgetViewKind::XyScope
                    | WidgetViewKind::Shape { .. }
                    | WidgetViewKind::Note { .. }
                    | WidgetViewKind::Face(_)
                    | WidgetViewKind::Grid(_)
                    | WidgetViewKind::Curve(_)
            )
    }

    /// True for a display that shows a still snapshot while motion is
    /// reduced: the scope, the level history, the XY Scope, the Spectrum
    /// widget, and a face that measures (module-faces.md, Reduced motion,
    /// The four displays).
    pub fn is_snapshot(&self) -> bool {
        matches!(
            self.kind,
            WidgetViewKind::Scope { .. }
                | WidgetViewKind::LevelHistory
                | WidgetViewKind::Spectrum
                | WidgetViewKind::XyScope
        ) || self.face().is_some_and(|face| face.measured)
    }

    /// The face's view, if this widget is one.
    pub fn face(&self) -> Option<&crate::face::FaceView> {
        match &self.kind {
            WidgetViewKind::Face(face) => Some(face),
            _ => None,
        }
    }

    /// True for a widget the keyboard can land on: a control, or a face or
    /// a step grid, which are focus stops though they are no controls
    /// (module-faces.md, A face as a focus stop; panel-widgets.md, rule 4).
    /// A curve is no stop: it has nothing to do with the keys yet.
    pub fn is_focus_stop(&self) -> bool {
        !self.hidden && (self.is_control() || self.face().is_some() || matches!(self.kind, WidgetViewKind::Grid(_)))
    }

    /// The whole-number steps of a one-number control (panel-widgets.md, One
    /// number), or `None` for any other widget. 0 means a smooth value.
    pub fn number_steps(&self) -> Option<u32> {
        match self.kind {
            WidgetViewKind::Knob { steps }
            | WidgetViewKind::Fader { steps, .. }
            | WidgetViewKind::Number { steps, .. } => Some(steps),
            _ => None,
        }
    }

    /// True for a control that takes a dropped output as a modulation
    /// assignment ([`WidgetView::takes_modulation`]; `docs/design/modulation.md`,
    /// Making an assignment).
    pub fn accepts_modulation(&self) -> bool {
        self.takes_modulation
    }
}

/// The controls and displays between a tile's port columns (ADR-0013).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelView {
    /// Width in grid units.
    pub width: u8,
    /// Height in grid units.
    pub height: u8,
    /// Widgets, in keyboard focus order.
    pub widgets: Vec<WidgetView>,
    /// Static text a designed panel places (panels.md, The panel editor).
    pub labels: Vec<LabelView>,
    /// The groups of a designed panel: a border with an optional title.
    pub frames: Vec<FrameView>,
    /// True for a designed panel, whose size is the tile's size: the tile
    /// has no resize grip, and its displays keep the size they were given.
    pub designed: bool,
}

/// Static text on a designed panel, in grid units from the panel's corner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelView {
    /// Column of its left end.
    pub x: u8,
    /// Its row.
    pub y: u8,
    /// Its room, in grid units.
    pub width: u8,
    /// What it says.
    pub text: String,
    /// The widget it is read before, by index, or past the last widget.
    pub before: usize,
    /// How many of the panel's frames are read before it.
    pub frames_before: usize,
    /// The frame it is inside, by index.
    pub frame: Option<usize>,
}

/// A group on a designed panel: a border around its widgets. Its title sits
/// in its top row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameView {
    /// Column of its top-left corner.
    pub x: u8,
    /// Row of its top-left corner.
    pub y: u8,
    /// Width in grid units.
    pub width: u8,
    /// Height in grid units.
    pub height: u8,
    /// What the group is called, or empty.
    pub title: String,
    /// The widgets it holds, by index, in focus order.
    pub widgets: std::ops::Range<usize>,
}

/// Size of a tile in world units, for layout code that places tiles before
/// building a scene (visual-system.md, Module anatomy, The layout): the
/// header, a row for each port of the side with more, the panel at the
/// tile's full width, and the padding, rounded up to whole grid units. The
/// width is the larger of the panel and the two label columns, and at least
/// [`MIN_COLUMNS`].
pub fn tile_size(inputs: usize, outputs: usize, panel_width: u8, panel_height: u8) -> Size {
    let units = panel_width.max(2 * LABEL_COLUMNS).max(MIN_COLUMNS);
    let height = (content_height(inputs.max(outputs), panel_height) / GRID).ceil() * GRID;
    Size::new(f32::from(units) * GRID, height)
}

/// The height a tile's parts take, before it rounds up to the grid.
fn content_height(rows: usize, panel_height: u8) -> f32 {
    let panel = if panel_height > 0 {
        PANEL_TOP + f32::from(panel_height) * GRID
    } else {
        0.0
    };
    HEADER + rows as f32 * ROW + panel + PADDING
}

/// One module tile.
#[derive(Debug, Clone)]
pub struct ModuleView {
    /// Stable ID, chosen by the application.
    pub id: u32,
    /// Title shown in the header.
    pub title: String,
    /// Shown when the pointer rests on the header: the module's family
    /// and description, and its type ID as the name (ADR-0029).
    pub hover: HoverText,
    /// The name of the icon on its header (`loom_style::Style::icon`): its
    /// family's, or `sub_patch`. `None` for a tile with no family, such as
    /// an empty slot or an unknown module (visual-system.md, Family icons).
    pub icon: Option<&'static str>,
    /// Top-left corner in world coordinates.
    pub position: Point,
    /// Optional tile dimensions in grid units for growable panels.
    pub size: Option<(u8, u8)>,
    /// Whether this tile represents a module missing from this build.
    pub unknown: bool,
    /// How many voices the module runs as, as compiled: more than one
    /// shows POLY in its header (visual-system.md, Module anatomy).
    pub voices: u32,
    /// Inputs, drawn on the left edge from the top.
    pub inputs: Vec<PortView>,
    /// Outputs, drawn on the right edge from the top.
    pub outputs: Vec<PortView>,
    /// Controls and displays between the port columns.
    pub panel: PanelView,
}

/// The far edges of a panel's shown trace displays, in grid units: where
/// the extra size of a resized tile goes. `None` with no shown trace display.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct DisplayEdges {
    /// The furthest right edge: `x` plus width.
    right: Option<u16>,
    /// The lowest bottom edge: `y` plus height.
    bottom: Option<u16>,
}

impl ModuleView {
    /// Whether the tile can be resized: its panel holds a display that can
    /// grow, and its size is not a designed panel's own.
    pub fn is_growable(&self) -> bool {
        !self.panel.designed && self.panel.widgets.iter().any(|w| !w.hidden && w.kind.is_growable())
    }

    /// The panel's minimum tile size in world units.
    pub fn minimum_size(&self) -> Size {
        tile_size(
            self.inputs.len(),
            self.outputs.len(),
            self.panel.width,
            self.panel.height,
        )
    }

    fn size(&self) -> Size {
        let minimum = self.minimum_size();
        match self.size.filter(|_| self.is_growable()) {
            Some((w, h)) => Size::new(
                (f32::from(w) * GRID).clamp(minimum.width, minimum.width.max(64.0 * GRID)),
                (f32::from(h) * GRID).clamp(minimum.height, minimum.height.max(64.0 * GRID)),
            ),
            None => minimum,
        }
    }

    /// Tile width: the panel between two port label columns, and at least
    /// [`TILE_WIDTH`].
    pub fn width(&self) -> f32 {
        self.size().width
    }

    /// Tile height: the header plus the taller of the port rows and the
    /// panel, rounded up to the grid so tiles stack neatly.
    pub fn height(&self) -> f32 {
        self.size().height
    }

    /// The tile rectangle in world coordinates.
    pub fn bounds(&self) -> Rect {
        Rect::new(self.position, self.size())
    }

    /// Top-left corner of the panel: under the port rows, centred in the
    /// tile's least width when narrower. The room that comes from rounding
    /// the tile's height up to the grid is above it, so every tile ends its
    /// padding under its panel (visual-system.md, The layout).
    pub fn panel_origin(&self) -> Point {
        let least = self.minimum_size();
        let spare = (least.width - f32::from(self.panel.width) * GRID).max(0.0);
        let rounding = least.height - content_height(self.rows(), self.panel.height);
        Point::new(
            self.position.x + spare * 0.5,
            self.position.y + HEADER + self.rows() as f32 * ROW + PANEL_TOP + rounding,
        )
    }

    /// How many port rows the tile has: as many as the side with more
    /// ports.
    pub fn rows(&self) -> usize {
        self.inputs.len().max(self.outputs.len())
    }

    /// Whether the header shows POLY: the module runs as more than one
    /// voice.
    pub fn is_poly(&self) -> bool {
        self.voices > 1
    }

    /// The row of a port, in world units: its side's half of the tile's
    /// row, from the tile's edge, where its jack sits, to the tile's middle
    /// (visual-system.md, Jacks, The port row's marks). It is the port's
    /// pointer target at every zoom.
    pub fn port_row(&self, output: bool, index: usize) -> Rect {
        let half = self.width() * 0.5;
        let x = if output {
            self.position.x + half
        } else {
            self.position.x
        };
        Rect::new(
            Point::new(x, self.position.y + HEADER + ROW * index as f32),
            Size::new(half, ROW),
        )
    }

    /// A widget's rectangle in world coordinates.
    /// The light or meter under a world point, by widget index. `Scene::hit`
    /// gives these to the tile, so a press on one still moves the tile; this
    /// finds them for hover text (port-and-parameter-text.md, Display values).
    pub fn display_at(&self, point: Point) -> Option<usize> {
        (0..self.panel.widgets.len())
            .find(|&i| !self.panel.widgets[i].is_control() && self.widget_bounds(i).is_some_and(|b| b.contains(point)))
    }

    /// The meter with a clip light under a world point, by widget index.
    pub fn clip_meter_at(&self, point: Point) -> Option<usize> {
        self.display_at(point)
            .filter(|&i| matches!(self.panel.widgets[i].kind, WidgetViewKind::Meter { clips: true, .. }))
    }

    /// The face under a world point, by widget index: a double-click there
    /// is the face's own where its archetype gives one, as Divide's reset
    /// of its counts is (module-faces.md, A face as a focus stop).
    pub fn face_at(&self, point: Point) -> Option<usize> {
        self.display_at(point)
            .filter(|&i| matches!(self.panel.widgets[i].kind, WidgetViewKind::Face(_)))
    }

    /// The meter whose clip light is under a world point, by widget index. The
    /// light takes the top grid row, so it is an easy target.
    pub fn clip_light_at(&self, point: Point) -> Option<usize> {
        self.clip_meter_at(point).filter(|&i| {
            self.widget_bounds(i)
                .is_some_and(|rect| point.y < rect.y + crate::controls::CLIP_ROW)
        })
    }

    /// The world bounds of panel widget `index`.
    ///
    /// On a resized tile, the trace displays on the far edges take the extra
    /// size, and the widgets past those edges move with them
    /// (`docs/design/panels.md`, Resizable tiles): every shown trace display
    /// whose right edge is level with the furthest right one grows wider, and
    /// every one whose bottom edge is level with the lowest one grows taller.
    /// A meter moved by an edge keeps its declared size in that direction.
    pub fn widget_bounds(&self, index: usize) -> Option<Rect> {
        let widget = self.panel.widgets.get(index).filter(|w| !w.hidden)?;
        let origin = self.panel_origin();
        let (w, h) = widget.size();
        let push = self.display_push(widget);
        let extra = match widget.kind {
            WidgetViewKind::Scope { .. }
            | WidgetViewKind::LevelHistory
            | WidgetViewKind::Spectrum
            | WidgetViewKind::XyScope => {
                let extra = self.size() - self.minimum_size();
                let edges = self.display_edges();
                let on = |edge: Option<u16>, end: u16, room: f32| if edge == Some(end) { room } else { 0.0 };
                Size::new(
                    on(edges.right, u16::from(widget.x) + u16::from(w), extra.width),
                    on(edges.bottom, u16::from(widget.y) + u16::from(h), extra.height),
                )
            }
            WidgetViewKind::Meter { .. } => {
                // The room it moved into is the room it would grow into.
                let growth = self.meter_growth(widget);
                Size::new(
                    if push.x > 0.0 { 0.0 } else { growth.width },
                    if push.y > 0.0 { 0.0 } else { growth.height },
                )
            }
            _ => Size::ZERO,
        };
        Some(Rect::new(
            Point::new(
                origin.x + f32::from(widget.x) * GRID + push.x,
                origin.y + f32::from(widget.y) * GRID + push.y,
            ),
            Size::new(f32::from(w) * GRID + extra.width, f32::from(h) * GRID + extra.height),
        ))
    }

    /// The world bounds of the rectangle at (`x`, `y`) of the panel, in grid
    /// units.
    fn panel_rect(&self, x: u8, y: u8, width: u8, height: u8) -> Rect {
        let origin = self.panel_origin();
        Rect::new(
            Point::new(origin.x + f32::from(x) * GRID, origin.y + f32::from(y) * GRID),
            Size::new(f32::from(width) * GRID, f32::from(height) * GRID),
        )
    }

    /// The world bounds of the panel's frame `index`: the border of a group.
    pub fn frame_bounds(&self, index: usize) -> Option<Rect> {
        let frame = self.panel.frames.get(index)?;
        Some(self.panel_rect(frame.x, frame.y, frame.width, frame.height))
    }

    /// The world bounds of the panel's label `index`: the room of its text.
    pub fn label_bounds(&self, index: usize) -> Option<Rect> {
        let label = self.panel.labels.get(index)?;
        Some(self.panel_rect(label.x, label.y, label.width, 1))
    }

    /// The far edges of the shown trace displays, in grid units as declared:
    /// the furthest right edge and the lowest bottom edge. There is no single
    /// chosen display and no tie-break: every display level with an edge
    /// grows across it (`docs/design/panels.md`, Resizable tiles, How the
    /// rule is built).
    fn display_edges(&self) -> DisplayEdges {
        let displays = self
            .panel
            .widgets
            .iter()
            .filter(|w| !w.hidden && w.kind.draws_a_trace());
        displays.fold(DisplayEdges::default(), |edges, w| {
            let (width, height) = w.size();
            DisplayEdges {
                right: edges.right.max(Some(u16::from(w.x) + u16::from(width))),
                bottom: edges.bottom.max(Some(u16::from(w.y) + u16::from(height))),
            }
        })
    }

    /// How far the growing trace displays move `widget`: right by the extra
    /// width when its left edge is at or past the far right edge, whatever
    /// its rows, and down by the extra height when its top edge is at or
    /// below the lowest bottom edge, whatever its columns. Each shift moves a
    /// whole half of the panel, so the widgets in it keep their places among
    /// themselves and nothing can overlap (`docs/design/panels.md`, Resizable
    /// tiles).
    fn display_push(&self, widget: &WidgetView) -> Vector {
        let extra = self.size() - self.minimum_size();
        let edges = self.display_edges();
        let past = |edge: Option<u16>, start: u8, room: f32| {
            if edge.is_some_and(|edge| u16::from(start) >= edge) {
                room
            } else {
                0.0
            }
        };
        Vector::new(
            past(edges.right, widget.x, extra.width),
            past(edges.bottom, widget.y, extra.height),
        )
    }

    /// The tile's extra size that `meter` can take without covering another
    /// widget. A hidden widget counts, so a meter does not jump when a setting
    /// shows or hides one, unless its columns closed up and it lies past the
    /// panel's edge (`docs/design/panels.md`, Resizable tiles).
    fn meter_growth(&self, meter: &WidgetView) -> Size {
        let extra = self.size() - self.minimum_size();
        let (width, height) = meter.size();
        let (right, bottom) = (meter.x + width, meter.y + height);
        let others = || {
            self.panel
                .widgets
                .iter()
                .filter(|other| !other.hidden || other.x < self.panel.width)
                .map(|other| (other, other.size()))
        };
        let below = others().any(|(o, (w, _))| o.y >= bottom && o.x < right && o.x + w > meter.x);
        let beside = others().any(|(o, (_, h))| o.x >= right && o.y < bottom && o.y + h > meter.y);
        // Growing both ways would reach a widget past the corner. A meter's
        // bar is tall, so it keeps its height and gives up the width.
        let past_corner = !below && others().any(|(o, _)| o.x >= right && o.y >= bottom);
        Size::new(
            if beside || past_corner { 0.0 } else { extra.width },
            if below { 0.0 } else { extra.height },
        )
    }

    /// Where a port's label starts, from its jack's centre along its row:
    /// inside the row's focus ring (G5). An input's label moves on by the
    /// clock mark's room when it shows one.
    pub fn label_start(&self, output: bool, index: usize) -> f32 {
        let port = if output {
            self.outputs.get(index)
        } else {
            self.inputs.get(index)
        };
        let Some(port) = port else {
            return 0.0;
        };
        let mark = if !output && port.follows_transport.is_some() {
            DARK.canvas.clock_mark.space
        } else {
            0.0
        };
        DARK.label_start(port.shape) + mark
    }

    /// Room for a port's label, in world units: from its start to the
    /// focus ring's inner edge, short of the tile's middle by the ring's
    /// gap and width, where it is cut (visual-system.md, Jacks).
    pub fn label_width(&self, output: bool, index: usize) -> f32 {
        let focus = &DARK.chrome.focus;
        (self.width() * 0.5 - focus.gap - focus.width - self.label_start(output, index)).max(0.0)
    }

    /// Centre of an input port.
    pub fn input_position(&self, index: usize) -> Point {
        Point::new(self.position.x, self.port_y(index))
    }

    /// The middle of port row `index`: ports sit in their rows, and a
    /// resized tile's extra height goes to its displays.
    fn port_y(&self, index: usize) -> f32 {
        self.position.y + HEADER + ROW * (index as f32 + 0.5)
    }

    /// Centre of the clock mark of input `index`, if it shows one: at the
    /// label's start, which moves on to make room for it (panels.md, Clock
    /// mark).
    pub fn clock_mark_centre(&self, index: usize) -> Option<Point> {
        let port = self.inputs.get(index)?;
        port.follows_transport?;
        let at = self.input_position(index);
        let start = DARK.label_start(port.shape) + DARK.canvas.clock_mark.space * 0.5;
        Some(Point::new(at.x + start, at.y))
    }

    /// Centre of an output port.
    pub fn output_position(&self, index: usize) -> Point {
        Point::new(self.position.x + self.width(), self.port_y(index))
    }

    /// Where the assignment count badge of an output goes, if it shows
    /// one: a small pill above the port. Outside, it starts just right of
    /// the port, past the tile's edge. Inside, it ends just left of the
    /// port, within the tile. Either way it covers neither the port nor its
    /// cable, which leaves the port to the right. [`Scene::badge_bounds`]
    /// picks the side.
    fn badge_place(&self, index: usize, inside: bool) -> Option<Rect> {
        let port = self.outputs.get(index).filter(|p| p.badge > 0)?;
        let badge = &DARK.canvas.badge;
        let digits = port.badge.to_string().len() as f32;
        let width = (digits * DARK.canvas.text.badge * 0.6 + 2.0 * badge.pad).max(badge.height);
        let at = self.output_position(index);
        let reach = DARK.jack_reach(port.shape);
        let x = if inside {
            at.x - reach - badge.gap - width
        } else {
            at.x + reach + badge.gap
        };
        Some(Rect::new(
            Point::new(x, at.y - reach - badge.gap - badge.height),
            Size::new(width, badge.height),
        ))
    }
}

/// The least pointer target at 100% zoom, each way (WCAG 2.2, SC 2.5.8).
pub const TARGET: f32 = loom_style::floors::HANDLE_TARGET;

/// Where a press takes a growable tile's resize grip: a [`TARGET`] square
/// in its bottom-right corner, larger than the grip's mark (visual-system.md,
/// Module anatomy, Pointer targets). `None` for a tile that does not grow.
/// A port row or a control in that corner keeps its press: the canvas asks
/// the hit test first, and the grip takes only a press the tile itself
/// would take.
pub fn grip_target(module: &ModuleView) -> Option<Rect> {
    let b = module.bounds();
    module.is_growable().then(|| {
        Rect::new(
            Point::new(b.x + b.width - TARGET, b.y + b.height - TARGET),
            Size::new(TARGET, TARGET),
        )
    })
}

/// `rect` grown about its centre to at least [`TARGET`] each way.
pub fn at_least_target(rect: Rect) -> Rect {
    let grow = |size: f32| (TARGET - size).max(0.0) * 0.5;
    let (dx, dy) = (grow(rect.width), grow(rect.height));
    Rect::new(
        Point::new(rect.x - dx, rect.y - dy),
        Size::new(rect.width + 2.0 * dx, rect.height + 2.0 * dy),
    )
}

/// A port address: module ID, direction, and index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortRef {
    /// Module ID.
    pub module: u32,
    /// True for outputs.
    pub output: bool,
    /// Port index within its direction.
    pub index: usize,
}

/// A cable from an output to an input.
#[derive(Debug, Clone)]
pub struct CableView {
    /// Source module and output index.
    pub from: (u32, usize),
    /// Destination module and input index.
    pub to: (u32, usize),
    /// The signal it carries, the one leaving its output: the cable takes
    /// its role's colour from end to end, whatever type its input expects
    /// (visual-system.md, Signal colours and shapes).
    pub signal: SignalRole,
    /// The drawing weight for the signal leaving the source.
    pub width: CableWidth,
    /// True if the engine runs this cable through a one-sample delay to
    /// break a feedback loop. Drawn dashed.
    pub delayed: bool,
}

/// The four cable stroke weights in the visual system.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CableWidth {
    /// One voice, one side.
    #[default]
    Mono,
    /// One voice, two sides.
    Stereo,
    /// Several voices, one side each.
    Bundle,
    /// Several voices, two sides each.
    StereoBundle,
}

impl CableWidth {
    /// The width relative to one mono voice, in world and distant screen units.
    pub(crate) const fn scale(self) -> f32 {
        match self {
            Self::Mono => 1.0,
            Self::Stereo => 1.5,
            Self::Bundle => 2.0,
            Self::StereoBundle => 2.5,
        }
    }
}

/// One modulation assignment, as the canvas draws its line
/// (`docs/design/modulation.md`, Lines).
#[derive(Debug, Clone, PartialEq)]
pub struct ModulationView {
    /// Assignment ID, used to update its line without rebuilding tile geometry.
    pub id: u32,
    /// Source module and output index.
    pub from: (u32, usize),
    /// Target module.
    pub to: u32,
    /// The control on the target's panel bound to the parameter, if it has
    /// one. Without one, the line ends at the target's title.
    pub widget: Option<usize>,
    /// Whether the assignment currently affects its target.
    pub enabled: bool,
}

/// Everything the canvas draws.
///
/// Each change gives the scene a new generation number. The canvas rebuilds
/// its GPU data only when the generation changes, so a still patch costs
/// almost nothing to draw.
#[derive(Debug, Clone)]
pub struct Scene {
    modules: Vec<ModuleView>,
    index: HashMap<u32, usize>,
    cables: Vec<CableView>,
    modulations: Vec<ModulationView>,
    /// Badges moved inside their tile, because another tile is close to
    /// their usual place. Found when modules are added or moved, not on
    /// every frame.
    badges_inside: HashSet<(u32, usize)>,
    generation: u64,
    overlay_generation: u64,
    /// Moves when an app list's choices or state change
    /// ([`Scene::set_app_list`]). Apart from `generation`, since no built
    /// picture draws from them: a frame draws them as text.
    lists_generation: u64,
    /// Moves when an app list turns read-only or back, which draws or
    /// drops its down mark in the control geometry
    /// ([`Scene::controls_generation`]).
    inert_generation: u64,
    non_live_controls: HashSet<(u32, usize)>,
    /// True when a tile holds a face, whose picture differs at the Full
    /// and Reduced steps, so the control cache keys on the step.
    faces: bool,
    /// True for a panel scene ([`Scene::panel`]).
    panel: bool,
}

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

/// A generation no scene or data store has had before.
pub(crate) fn next_generation() -> u64 {
    NEXT_GENERATION.fetch_add(1, Ordering::Relaxed)
}

impl Default for Scene {
    fn default() -> Self {
        Self::new(Vec::new(), Vec::new())
    }
}

impl Scene {
    /// Tiles in the order the keyboard visits them.
    pub fn reading_order(&self) -> Vec<&ModuleView> {
        let mut order: Vec<_> = self.modules().iter().collect();
        order.sort_by(|a, b| {
            a.position
                .y
                .total_cmp(&b.position.y)
                .then_with(|| a.position.x.total_cmp(&b.position.x))
                .then_with(|| a.id.cmp(&b.id))
        });
        // Anchor each row to its first top. Comparing pairs with a
        // tolerance would give a non-transitive ordering.
        let mut rest = order.as_mut_slice();
        while let Some(first) = rest.first() {
            let bottom = first.position.y + 3.0 * GRID;
            let count = rest.partition_point(|tile| tile.position.y <= bottom);
            let (row, next) = rest.split_at_mut(count.max(1));
            row.sort_by(|a, b| {
                a.position
                    .x
                    .total_cmp(&b.position.x)
                    .then_with(|| a.position.y.total_cmp(&b.position.y))
                    .then_with(|| a.id.cmp(&b.id))
            });
            rest = next;
        }
        order
    }

    /// Creates a scene. Modules are drawn in this order, last on top.
    /// Cables that refer to unknown modules or ports are skipped when drawn.
    pub fn new(modules: Vec<ModuleView>, cables: Vec<CableView>) -> Self {
        let index = modules.iter().enumerate().map(|(i, m)| (m.id, i)).collect();
        let faces = modules
            .iter()
            .any(|m| m.panel.widgets.iter().any(|w| w.face().is_some()));
        let mut scene = Self {
            modules,
            index,
            cables,
            modulations: Vec::new(),
            badges_inside: HashSet::new(),
            generation: next_generation(),
            overlay_generation: next_generation(),
            lists_generation: next_generation(),
            inert_generation: 0,
            non_live_controls: HashSet::new(),
            faces,
            panel: false,
        };
        scene.place_badges();
        scene
    }

    /// A scene of one panel and nothing else, for a canvas that shows it
    /// alone (panels.md, The Panel pane): the panel of `tile`, with no
    /// header, no card, and no port, at its own size, with no grip.
    pub fn panel(mut tile: ModuleView) -> Self {
        tile.inputs.clear();
        tile.outputs.clear();
        tile.size = None;
        tile.panel.designed = true;
        Self {
            panel: true,
            ..Self::new(vec![tile], Vec::new())
        }
    }

    /// Where a panel scene's panel is, with the room around it, in world
    /// units. `None` for any other scene.
    pub fn panel_area(&self) -> Option<Rect> {
        let tile = self.modules.first().filter(|_| self.panel)?;
        let bounds = tile.bounds();
        Some(Rect::new(
            Point::new(bounds.x, bounds.y + HEADER),
            Size::new(bounds.width, bounds.height - HEADER),
        ))
    }

    /// Where a panel scene's grid is, in world units: what its size counts.
    /// `None` for any other scene.
    pub fn panel_grid(&self) -> Option<Rect> {
        let tile = self.modules.first().filter(|_| self.panel)?;
        Some(tile.panel_rect(0, 0, tile.panel.width, tile.panel.height))
    }

    /// True when a tile holds a face.
    pub fn has_faces(&self) -> bool {
        self.faces
    }

    /// Marks structural controls that take edits but never MIDI learn or modulation.
    pub fn with_non_live_controls(mut self, controls: impl IntoIterator<Item = (u32, usize)>) -> Self {
        self.non_live_controls = controls.into_iter().collect();
        self.generation = next_generation();
        self
    }

    /// Whether the host allows this control to take MIDI learn or modulation.
    pub fn is_live_control(&self, module: u32, widget: usize) -> bool {
        !self.non_live_controls.contains(&(module, widget))
    }

    /// Decides which badges go inside their tile (`docs/design/modulation.md`,
    /// Seeing assignments): those whose usual place, outside the tile's
    /// right edge, comes within [`BADGE_CLEARANCE`] of another tile. That
    /// covers the other tile's ports, which stick out of its edge, and the
    /// cables that run into them (#249).
    fn place_badges(&mut self) {
        self.badges_inside.clear();
        for module in &self.modules {
            for index in 0..module.outputs.len() {
                let Some(badge) = module.badge_place(index, false) else {
                    continue;
                };
                let crowded = self
                    .modules
                    .iter()
                    .any(|other| other.id != module.id && other.bounds().expand(BADGE_CLEARANCE).intersects(badge));
                if crowded {
                    self.badges_inside.insert((module.id, index));
                }
            }
        }
    }

    /// The assignment count badge of output `index` on `module`, if it
    /// shows one. Above the port, outside the tile's right edge, or inside
    /// the tile when another tile is close to that place.
    pub fn badge_bounds(&self, module: u32, index: usize) -> Option<Rect> {
        let inside = self.badges_inside.contains(&(module, index));
        self.module(module)?.badge_place(index, inside)
    }

    /// Where a press takes the badge of output `index` on `module`: its
    /// pill, grown about its centre to at least [`TARGET`] each way
    /// (visual-system.md, Module anatomy, Pointer targets).
    pub fn badge_target(&self, module: u32, index: usize) -> Option<Rect> {
        self.badge_bounds(module, index).map(at_least_target)
    }

    /// Changes whenever the scene changes. Unique across all scenes.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Changes when modulation line styling changes without tile geometry.
    pub fn overlay_generation(&self) -> u64 {
        self.overlay_generation
    }

    /// Changes when an app list's choices or state change, as a chord list's
    /// do when its grid's current cell moves. No built picture keys on it,
    /// so such a change rebuilds no tile, control, or grid: it asks for a
    /// frame, and a screen reader's nodes, only.
    pub fn lists_generation(&self) -> u64 {
        self.lists_generation
    }

    /// The generation the control geometry keys on: the scene's, moved
    /// also when an app list turns read-only or back, since a read-only
    /// list draws no down mark. Both come from one rising counter, so the
    /// larger changes whenever either does. A cell move that keeps every
    /// list's state keeps it.
    pub fn controls_generation(&self) -> u64 {
        self.generation.max(self.inert_generation)
    }

    /// All modules, in drawing order.
    pub fn modules(&self) -> &[ModuleView] {
        &self.modules
    }

    /// All cables.
    pub fn cables(&self) -> &[CableView] {
        &self.cables
    }

    /// Sets the modulation assignments, for their lines.
    pub fn with_modulations(mut self, modulations: Vec<ModulationView>) -> Self {
        self.modulations = modulations;
        self.generation = next_generation();
        self.overlay_generation = next_generation();
        self
    }

    /// Changes one assignment's line state without rebuilding tiles or cables.
    pub fn set_modulation_enabled(&mut self, id: u32, enabled: bool) {
        if let Some(view) = self.modulations.iter_mut().find(|m| m.id == id)
            && view.enabled != enabled
        {
            view.enabled = enabled;
            self.overlay_generation = next_generation();
        }
    }

    /// All modulation assignments.
    pub fn modulations(&self) -> &[ModulationView] {
        &self.modulations
    }

    /// Where a modulation line ends: on its control, or at the target's
    /// title when the parameter has no control on the panel. A knob's
    /// centre is `style`'s.
    pub fn modulation_end(&self, modulation: &ModulationView, style: &loom_style::Style) -> Option<Point> {
        let module = self.module(modulation.to)?;
        let control = modulation.widget.and_then(|w| {
            let rect = module.widget_bounds(w)?;
            Some(match module.panel.widgets[w].kind {
                WidgetViewKind::Knob { .. } => crate::controls::knob_centre(rect, style),
                _ => rect.center(),
            })
        });
        Some(control.unwrap_or_else(|| {
            Point::new(
                module.position.x + module.width() * 0.5,
                module.position.y + HEADER * 0.5,
            )
        }))
    }

    /// One module by ID.
    pub fn module(&self, id: u32) -> Option<&ModuleView> {
        self.index.get(&id).map(|&i| &self.modules[i])
    }

    /// Every port a cable touches, as (module, output, index): the patched
    /// ports, which draw their jacks filled (ADR-0052, rule 3).
    pub fn patched_ports(&self) -> std::collections::HashSet<(u32, bool, usize)> {
        self.cables
            .iter()
            .flat_map(|cable| [(cable.from.0, true, cable.from.1), (cable.to.0, false, cable.to.1)])
            .collect()
    }

    /// Gives the app list `widget` on `module` the choices `options` and
    /// the state `list`, as the app works them out: a chord list's choices
    /// follow its grid's current cell and the scale. True when either
    /// changed, which moves [`Scene::lists_generation`], not the
    /// generation the built pictures key on: the choices are painted as
    /// text each frame, so a cell move rebuilds no tile. A change of the
    /// read-only state also moves [`Scene::controls_generation`]. A widget that is
    /// no app list is left alone.
    pub fn set_app_list(&mut self, module: u32, widget: usize, options: &[String], list: AppList) -> bool {
        let Some(&i) = self.index.get(&module) else {
            return false;
        };
        let Some(view) = self.modules[i].panel.widgets.get_mut(widget) else {
            return false;
        };
        let WidgetViewKind::Select {
            options: shown,
            app: Some(app),
        } = &mut view.kind
        else {
            return false;
        };
        if *app == list && shown.as_slice() == options {
            return false;
        }
        if app.inert.is_some() != list.inert.is_some() {
            self.inert_generation = next_generation();
        }
        *app = list;
        if shown.as_slice() != options {
            *shown = options.to_vec();
        }
        self.lists_generation = next_generation();
        true
    }

    /// Moves modules by a world offset.
    pub fn move_modules(&mut self, ids: &[u32], delta: Vector) {
        for id in ids {
            if let Some(&i) = self.index.get(id) {
                self.modules[i].position += delta;
            }
        }
        self.place_badges();
        self.generation = next_generation();
    }

    /// Centre of a port, if it exists.
    pub fn port_position(&self, port: PortRef) -> Option<Point> {
        let module = self.module(port.module)?;
        if port.output {
            (port.index < module.outputs.len()).then(|| module.output_position(port.index))
        } else {
            (port.index < module.inputs.len()).then(|| module.input_position(port.index))
        }
    }

    /// The port view, if it exists.
    pub fn port(&self, port: PortRef) -> Option<&PortView> {
        let module = self.module(port.module)?;
        if port.output {
            module.outputs.get(port.index)
        } else {
            module.inputs.get(port.index)
        }
    }

    /// The bounding box of all modules, or `None` for an empty scene.
    pub fn bounds(&self) -> Option<Rect> {
        self.modules.iter().map(ModuleView::bounds).reduce(|a, b| a.union(b))
    }

    /// What is under a world point, with every tile at Full. Ports win
    /// over tiles, because they sit on the tile edges. Tiles drawn later win
    /// over earlier ones.
    pub fn hit(&self, point: Point, port_radius: f32) -> Hit {
        self.hit_at_scale(point, port_radius, 1.0, crate::Steps::default(), &DARK.canvas.cable)
    }

    /// The widget of tile `module` under a world point, as drawn: a control
    /// or a display. A tile at the header-and-jacks step draws none, so it
    /// has none, as [`Scene::hit_at_scale`] finds no control there.
    pub(crate) fn widget_under(&self, module: u32, point: Point, steps: crate::Steps) -> Option<usize> {
        let module = self.module(module)?;
        if steps.of(module.id) == crate::Detail::HeaderAndJacks {
            return None;
        }
        (0..module.panel.widgets.len()).find(|&i| module.widget_bounds(i).is_some_and(|b| b.contains(point)))
    }

    /// Hit-tests at the current number of physical pixels per world unit,
    /// with each tile at its step in `steps`: a tile at the header-and-jacks
    /// step draws no control, so its panel takes no control's press and
    /// moves the tile; its port rows stay targets at every step
    /// (visual-system.md, Jacks; panels.md, Level of detail).
    pub(crate) fn hit_at_scale(
        &self,
        point: Point,
        port_radius: f32,
        px_per_world: f32,
        steps: crate::Steps,
        widths: &loom_style::Cable,
    ) -> Hit {
        // Badges sit beside their own port. The pill as drawn wins over its
        // own tile's ports, so a click on it never starts a cable, though
        // an inside badge lies over the row of the output above. Its grown
        // target, round the pill, wins only over its own output: there the
        // other ports keep their presses. A port of another tile, moved on
        // top of a badge, wins over it (#249).
        let badge = self.modules.iter().rev().find_map(|module| {
            (0..module.outputs.len()).find_map(|index| {
                self.badge_target(module.id, index)
                    .is_some_and(|b| b.contains(point))
                    .then_some(PortRef {
                        module: module.id,
                        output: true,
                        index,
                    })
            })
        });
        let on_pill = badge
            .and_then(|b| self.badge_bounds(b.module, b.index))
            .is_some_and(|pill| pill.contains(point));
        let r2 = port_radius * port_radius;
        let near = |p: Point| {
            let d = point - p;
            d.x * d.x + d.y * d.y <= r2
        };
        let mut best: Option<(f32, PortRef)> = None;
        for (at, module) in self.modules.iter().enumerate().rev() {
            let b = module.bounds();
            // Quick reject: ports stick out of the tile by at most the radius.
            if point.x < b.x - port_radius
                || point.x > b.x + b.width + port_radius
                || point.y < b.y
                || point.y > b.y + b.height
            {
                continue;
            }
            // A tile drawn later covers this one's rows there. Jacks are
            // drawn above every tile, so a press on a drawn jack keeps its
            // port, and so does the part of its disc outside its own tile.
            let covered = self.modules[at + 1..]
                .iter()
                .any(|later| later.bounds().contains(point));
            let inside = b.contains(point);
            let ports = (0..module.inputs.len())
                .map(|i| {
                    (
                        module.input_position(i),
                        PortRef {
                            module: module.id,
                            output: false,
                            index: i,
                        },
                    )
                })
                .chain((0..module.outputs.len()).map(|i| {
                    (
                        module.output_position(i),
                        PortRef {
                            module: module.id,
                            output: true,
                            index: i,
                        },
                    )
                }));
            // A port takes a press on its row, or near its jack outside the
            // tile, at every zoom (visual-system.md, Jacks).
            for (p, port) in ports {
                let on_row = !covered && module.port_row(port.output, port.index).contains(point);
                let d = point - p;
                let dist = d.x * d.x + d.y * d.y;
                let views = if port.output { &module.outputs } else { &module.inputs };
                let reach = views.get(port.index).map_or(0.0, |view| DARK.jack_reach(view.shape));
                let on_jack = dist <= reach * reach;
                let on_disc = near(p) && (!covered || !inside || on_jack);
                if (on_disc || on_row) && best.is_none_or(|(bd, _)| dist < bd) {
                    best = Some((dist, port));
                }
            }
        }
        match (badge, best) {
            (Some(badge), Some((_, port))) if port.module != badge.module || (!on_pill && port != badge) => {
                return Hit::Port(port);
            }
            (Some(badge), _) => return Hit::Badge(badge),
            (None, Some((_, port))) => return Hit::Port(port),
            (None, None) => {}
        }
        for module in self.modules.iter().rev() {
            if module.bounds().contains(point) {
                // Controls take the press; lights and empty panel space
                // belong to the tile, so dragging them moves it. A tile at
                // the header-and-jacks step draws no control, so its panel
                // is the tile's.
                let drawn = steps.of(module.id) != crate::Detail::HeaderAndJacks;
                let control = (0..module.panel.widgets.len()).filter(|_| drawn).find(|&i| {
                    module.panel.widgets[i].is_control() && module.widget_bounds(i).is_some_and(|b| b.contains(point))
                });
                return match control {
                    Some(widget) => Hit::Widget {
                        module: module.id,
                        widget,
                    },
                    None => Hit::Module(module.id),
                };
            }
        }
        // Cables last, with a tighter tolerance than ports: they are thin,
        // and empty canvas near a cable should still start a selection box.
        if let Some(index) = self.cable_at(point, port_radius * 0.5, px_per_world, widths) {
            return Hit::Cable(index);
        }
        Hit::Nothing
    }

    /// The topmost cable within `tolerance` of a world point, or of its
    /// stroke at `widths`, as drawn.
    fn cable_at(&self, point: Point, tolerance: f32, px_per_world: f32, widths: &loom_style::Cable) -> Option<usize> {
        self.cables.iter().enumerate().rev().find_map(|(index, cable)| {
            let width = widths.width.max(widths.min / px_per_world);
            let tolerance = tolerance.max(width * cable.width.scale() * 0.5);
            let t2 = tolerance * tolerance;
            let from = self.port_position(PortRef {
                module: cable.from.0,
                output: true,
                index: cable.from.1,
            })?;
            let to = self.port_position(PortRef {
                module: cable.to.0,
                output: false,
                index: cable.to.1,
            })?;
            let curve = cable_curve(from, to);
            // Quick reject: a cubic Bezier lies inside its control points' box.
            let (min_x, max_x) = curve
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
            let (min_y, max_y) = curve
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
            if point.x < min_x - tolerance
                || point.x > max_x + tolerance
                || point.y < min_y - tolerance
                || point.y > max_y + tolerance
            {
                return None;
            }
            let mut previous = from;
            for i in 1..=CABLE_SEGMENTS {
                let next = bezier(&curve, i as f32 / CABLE_SEGMENTS as f32);
                if distance_squared_to_segment(point, previous, next) <= t2 {
                    return Some(index);
                }
                previous = next;
            }
            None
        })
    }

    /// IDs of modules whose tiles intersect a world rectangle.
    pub fn modules_in(&self, area: Rect) -> Vec<u32> {
        self.modules
            .iter()
            .filter(|m| m.bounds().intersects(area))
            .map(|m| m.id)
            .collect()
    }
}

/// Result of [`Scene::hit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// A port.
    Port(PortRef),
    /// A module tile (not on a port or control).
    Module(u32),
    /// A handle on a face: within its target, ahead of the tile under it
    /// (module-faces.md, A face as a focus stop).
    Handle {
        /// Module ID.
        module: u32,
        /// The face's index in the module's panel widgets.
        widget: usize,
        /// The handle's index in the face's handles.
        handle: usize,
    },
    /// A step grid, ahead of the tile under it: a press there never moves
    /// the tile (panel-widgets.md, Step grid).
    Grid {
        /// Module ID.
        module: u32,
        /// The grid's index in the module's panel widgets.
        widget: usize,
        /// The drawn cell under the point, as (lane, step), or `None` on
        /// the grid's other parts: its column of lane names, its marker
        /// row, and the room past a lane's drawn steps.
        cell: Option<(usize, usize)>,
    },
    /// A control on a module's panel.
    Widget {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
    },
    /// A cable, by index in [`Scene::cables`].
    Cable(usize),
    /// The assignment count badge of an output.
    Badge(PortRef),
    /// Empty canvas.
    Nothing,
}

/// Segments per cable. Must match `SEGMENTS` in `canvas.wgsl`.
pub(crate) const CABLE_SEGMENTS: u32 = 32;

/// Control points of a cable's cubic Bezier curve.
///
/// Must match `vs_cable` in `canvas.wgsl`, so a cable is hit where it is
/// drawn. Horizontal tangents at both ends; cables that run backwards (right
/// to left, usually feedback) loop out and sag below the modules.
pub(crate) fn cable_curve(from: Point, to: Point) -> [Point; 4] {
    let span = (to.x - from.x).abs();
    let (reach, sag) = if to.x < from.x {
        (40.0 + span * 0.15, 30.0 + (span * 0.2).min(120.0))
    } else {
        ((span * 0.5).max(30.0), 0.0)
    };
    [
        from,
        Point::new(from.x + reach, from.y + sag),
        Point::new(to.x - reach, to.y + sag),
        to,
    ]
}

fn bezier(c: &[Point; 4], t: f32) -> Point {
    let u = 1.0 - t;
    let (a, b, cc, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    Point::new(
        a * c[0].x + b * c[1].x + cc * c[2].x + d * c[3].x,
        a * c[0].y + b * c[1].y + cc * c[2].y + d * c[3].y,
    )
}

fn distance_squared_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let ab = b - a;
    let ap = p - a;
    let length2 = ab.x * ab.x + ab.y * ab.y;
    let t = if length2 > 0.0 {
        ((ap.x * ab.x + ap.y * ab.y) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = Point::new(a.x + ab.x * t, a.y + ab.y * t);
    let d = p - closest;
    d.x * d.x + d.y * d.y
}

/// A label cut to fit `width` world units at `size`, with "…" when it is
/// too long. Used for port labels and panel captions.
///
/// Widths are estimated per character, not measured, so drawing never waits
/// on text layout. Narrow letters such as "i" count for less, so a short
/// word such as "Division" is not cut where an average width would cut it.
pub fn fit_label(label: &str, width: f32, size: f32) -> std::borrow::Cow<'_, str> {
    if text_width(label, size) <= width {
        return std::borrow::Cow::Borrowed(label);
    }
    let room = width / size - glyph_width('…');
    let mut used = 0.0;
    let kept: String = label
        .chars()
        .take_while(|&c| {
            used += glyph_width(c);
            used <= room
        })
        .collect();
    std::borrow::Cow::Owned(format!("{kept}…"))
}

/// Estimated width of `text` at font size `size`, in the same units as
/// `size`. See [`fit_label`].
pub fn text_width(text: &str, size: f32) -> f32 {
    text.chars().map(glyph_width).sum::<f32>() * size
}

/// Rough width of a character in a proportional sans font, as a share of
/// the font size. A little generous, so a label that fits by this count
/// fits on screen.
fn glyph_width(c: char) -> f32 {
    match c {
        'i' | 'j' | 'l' | 't' | 'f' | 'r' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | ' ' => 0.28,
        '…' | 'M' | 'W' => 1.0,
        'm' => 0.82,
        'w' => 0.72,
        c if c.is_uppercase() => 0.66,
        _ => 0.53,
    }
}

/// Rounds a world point to the snap grid.
pub fn snap(point: Point) -> Point {
    Point::new((point.x / GRID).round() * GRID, (point.y / GRID).round() * GRID)
}

#[cfg(test)]
pub(crate) mod tests;
