//! What the user sees, as plain data: the tiles, the inspector, the status
//! bar, the undo and redo steps, and the window title.
//!
//! Tests read it with [`App::ui_snapshot`], and `kudelma-app --dump-ui` prints
//! it as JSON, so a person or an agent can check a patch without a window.
//! It is built from the same scene, panel values, and inspector model the
//! window draws, so it cannot drift from the view.
//!
//! Places and sizes are in world units, the canvas's own coordinates, so a
//! script can check layout rules (a badge covers no port) without a
//! screenshot, and aim `--pointer` or `--center` without working them out.

use crate::inspector::Inspector;
use crate::live::Levels;
use crate::matrix::MatrixModel;
use crate::{App, Args};
use kudelma_canvas::{ModulationMark, ModuleView, PORT_HIT_RADIUS, PortRef, TextKind, WidgetViewKind};
use serde::Serialize;

/// How much of a `--frames` run the meters show: the last 100 ms at
/// 48 kHz.
const METER_WINDOW: usize = 4_800;

/// How much of a `--frames` run the scopes keep: the last second at
/// 48 kHz, the history a trace looks back in for a trigger.
const SCOPE_WINDOW: usize = 48_000;

/// A run of the idle engine in progress ([`App::start_run`]): the
/// telemetry reducer the live path uses, fed with the run's own time, and
/// the meter readings of the end of the run.
pub(crate) struct EngineRun {
    /// How many frames are left.
    left: usize,
    /// What was watched when the run started.
    watch: crate::monitor::WatchList,
    /// The same reducer the telemetry thread runs (#424), so the run's
    /// traces, peaks, and port activity follow the live rules.
    watcher: crate::monitor::Watcher,
    /// The sample rate the run plays at.
    rate: f32,
    /// When the run started, the clock the watcher reads.
    start: std::time::Instant,
    /// How many frames the run has played, which sets the watcher's time.
    played: usize,
    /// Frames between two reads of the watcher: [`crate::monitor::SCOPE_INTERVAL`]
    /// of audio, as often as the telemetry thread reads with a scope on screen.
    read_every: usize,
    /// Frames played since the watcher last read.
    since_read: usize,
    /// What arrived since the watcher last read: meter readings, scope
    /// chunks, and pair chunks.
    pending: (
        Vec<kudelma_core::MeterReading>,
        Vec<kudelma_core::ScopeChunk>,
        Vec<kudelma_core::PairChunk>,
    ),
    /// The meter readings of the last slice's last 100 ms.
    readings: Vec<kudelma_core::MeterReading>,
}

impl EngineRun {
    /// The watcher's time: the start plus the frames played.
    fn now(&self) -> std::time::Instant {
        self.start + std::time::Duration::from_secs_f64(self.played as f64 / f64::from(self.rate))
    }

    /// One read of the watcher, as the telemetry thread makes: it takes
    /// what arrived since the last read, at the time the frames set.
    fn read(&mut self) {
        let now = self.now();
        let pending = &mut self.pending;
        self.watcher
            .take(&self.watch, &pending.0, pending.1.drain(..), self.rate, now);
        self.watcher.take_pairs(&self.watch, pending.2.drain(..), self.rate);
        pending.0.clear();
        self.since_read = 0;
    }
}

/// Everything the snapshot holds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UiSnapshot {
    /// The window title.
    pub title: String,
    /// The latest status message.
    pub status: String,
    /// How the latest status message reads: `info`, `warning`, or `error`.
    pub status_severity: crate::alerts::Severity,
    /// The problems kept on screen, oldest first.
    pub errors: Vec<crate::alerts::KeptError>,
    /// True while MIDI learn mode is on and the status bar says so.
    pub learning: bool,
    /// The toolbar's buttons: what each says, whether it works, and its
    /// hover text.
    pub toolbar: crate::toolbar::Model,
    /// The step Undo would take back, by name.
    pub undo: Option<String>,
    /// The step Redo would replay, by name.
    pub redo: Option<String>,
    /// The selected module IDs.
    pub selection: Vec<u32>,
    /// The names along the shown level's path, outermost first: what the
    /// breadcrumb bar shows. Empty at the top level.
    pub level: Vec<String>,
    /// How far from a port's centre a click still hits it, in world units.
    /// The canvas widens it when zoomed out below 7 / 9 (about 0.78).
    pub port_hit_radius: f32,
    /// One per module, in scene order.
    pub tiles: Vec<Tile>,
    /// One per cable the canvas draws.
    pub cables: Vec<Cable>,
    /// The Panel pane, while it is open.
    pub pane: Option<PaneShown>,
    /// The larger view of a curve or a step grid, while it is open.
    pub larger: Option<LargerShown>,
    pub inspector: Inspector,
    /// The open module help view, if any.
    pub help: Option<crate::help::Model>,
    /// The rows of the recent list, while it is open.
    pub recent: Option<Vec<crate::recent::Row>>,
    /// The module browser, while it is open: its query, rows, and highlight.
    pub browser: Option<crate::browser::Model>,
    /// Your patches, while it is open: its fields, filters, and rows.
    pub patches: Option<crate::patches::Model>,
    /// The open question, if any (`docs/design/files.md`).
    pub question: Option<crate::question::Model>,
    /// The Preferences window, while it is open.
    pub preferences: Option<crate::settings::Model>,
    /// The licence chooser, while it is open.
    pub licence: Option<crate::licence_chooser::Model>,
    /// The active right-hand tab and visible modulation matrix rows.
    pub matrix: MatrixModel,
    /// The visible signal-flow rows for the shown level.
    pub(crate) outline: Vec<crate::outline::Row>,
    /// The stats bar's audio numbers.
    pub stats: Stats,
    /// The stats bar's fixed items as it draws them: each one's look and
    /// the words a screen reader hears.
    pub stats_items: Vec<StatsItem>,
    /// How the status line is drawn: its colour, and the word in bold.
    pub status_look: StatusLook,
    /// The pointer and what it is on, as the canvas last drew it. `None`
    /// with no window (`--dump-ui`) or without the control channel.
    pub pointer: Option<crate::pointer::PointerState>,
    /// The text field the canvas draws for a typed value, as it last drew it.
    /// `None` while none is open, with no window (`--dump-ui`), or without the
    /// control channel.
    pub typed_field: Option<crate::pointer::TypedFieldState>,
}

/// The Panel pane as it is shown (panels.md, The Panel pane).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PaneShown {
    /// What its header says, and its region's name: `Panel: Voice`.
    pub title: String,
    /// What it says in place of controls, while its panel is empty.
    pub empty: Option<&'static str>,
    /// Its panel, as a tile of its own. Its bounds are in its own world
    /// units, which are not the canvas's.
    pub tile: Tile,
    /// What Edit shows, while it is on.
    pub edit: Option<EditShown>,
}

/// The larger view of a curve or a step grid (panel-widgets.md, Larger
/// view).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LargerShown {
    /// Its title and accessible name: `Curve: LFO shape`.
    pub title: String,
    /// The widget's index in its module's panel.
    pub widget: usize,
    /// Its tile, with only the widget shown. Its bounds are in its own world
    /// units, which are not the canvas's.
    pub tile: Tile,
}

/// What Edit shows of the panel (panels.md, Edit).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EditShown {
    /// The panel's size, in grid units.
    pub size: (u8, u8),
    /// Its items, in reading order.
    pub items: Vec<EditItemShown>,
    /// What a screen reader hears of the item, or of the grip, that has the
    /// focus in the panel.
    pub focus: Option<String>,
}

/// One item of a panel in Edit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EditItemShown {
    /// Its UI ID, which names a label and a frame by a key the app gave it.
    #[serde(skip)]
    pub id: kudelma_ui_core::UiId,
    /// What a screen reader hears: "Cutoff, knob".
    pub said: String,
    /// Its place on the grid: the column, the row, the width, and the height.
    pub area: (i64, i64, i64, i64),
    /// It is selected.
    pub selected: bool,
}

impl UiSnapshot {
    /// The tile `id` that some view shows.
    pub(crate) fn tile(&self, id: u32) -> Option<&Tile> {
        self.tiles
            .iter()
            .chain(self.pane.as_ref().map(|pane| &pane.tile))
            .find(|tile| tile.id == id)
    }
}

/// One fixed item of the stats bar as it draws it (visual-system.md,
/// Status bar, a fixed item's severity).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatsItem {
    /// Its fixed name, the last key of its UI ID, such as `load`.
    pub name: &'static str,
    /// The text it shows.
    pub text: String,
    /// Its tone, or none for the window's plain text.
    pub severity: Option<crate::alerts::Severity>,
    /// Its text's colour as `#RRGGBB`, when it has a tone.
    pub colour: Option<String>,
    /// It shows in bold: at Alarm.
    pub bold: bool,
    /// The word that ends what a screen reader hears, at Warning or Alarm.
    pub word: Option<&'static str>,
    /// The triangle before it (`icons.warning` or `icons.error`), drawn in
    /// its colour, at Warning or Alarm.
    pub icon: Option<&'static str>,
}

/// How the status line draws its words (visual-system.md, Status
/// messages).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatusLook {
    /// Its colour as `#RRGGBB`.
    pub colour: String,
    /// The word it shows in bold, if any: `Error:` on an error.
    pub bold: Option<&'static str>,
    /// The triangle before its words, in its colour: `warning` before
    /// `Warning:`, `error` before `Error:`, none for plain text.
    pub icon: Option<&'static str>,
}

/// A colour as `#RRGGBB`, for the snapshot.
pub(crate) fn colour_text(colour: kudelma_ui_core::Color) -> String {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", byte(colour.r), byte(colour.g), byte(colour.b))
}

/// The stats bar's audio numbers, as the bar shows them (#234). Values
/// that change every frame, such as the frame rate, are left out, so two
/// snapshots of an idle app are equal.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    /// The audio label: the device and its rate, such as
    /// `no device (clock) at 48000 Hz`, or why nothing plays.
    pub label: String,
    /// True when a stream plays. Only then does the bar show the load and
    /// the dropouts.
    pub playing: bool,
    /// The latest callback's load, as a share of its time budget (1.0 is
    /// 100%). 0 when nothing plays.
    pub load: f64,
    /// The highest tick peak in the last ten seconds.
    pub max_load: f64,
    /// Callbacks that ran late or failed since the stream started.
    pub dropouts: u64,
    /// Meter and scope readings the engine had to drop.
    pub telemetry_dropped: u64,
    /// Recent input underrun and overrun corrections.
    pub input_alert: Option<(u64, u64)>,
    /// The bar says the output silenced bad samples.
    pub output_silenced: bool,
    /// The bar says the output clipped.
    pub output_clipped: bool,
}

impl Stats {
    /// The load as the bar shows it: `load 3% (max 12%)`.
    pub fn load_text(&self) -> String {
        load_text(self.load, self.max_load)
    }
}

/// The load as the bar shows it, from the latest load and the highest, as
/// shares of the time budget: `load 3% (max 12%)`. Each share is shown up
/// to 999%, so the text stays within [`LOAD_SAMPLE`], the room the bar
/// keeps for it (ui-layer.md, section 3, rule 7).
pub fn load_text(load: f64, max_load: f64) -> String {
    let percent = |share: f64| (share * 100.0).clamp(0.0, 999.0);
    format!("load {:.0}% (max {:.0}%)", percent(load), percent(max_load))
}

/// The widest load text: the room the stats bar keeps for the load, so a
/// new reading never moves what is beside it.
pub const LOAD_SAMPLE: &str = "load 999% (max 999%)";

/// The dropout count as the bar shows it, `dropouts 3`, with `9999+` past
/// 9999, so the text stays within [`DROPOUTS_SAMPLE`].
pub fn dropouts_text(dropouts: u64) -> String {
    if dropouts > 9999 {
        "dropouts 9999+".to_string()
    } else {
        format!("dropouts {dropouts}")
    }
}

/// The widest dropout text: the room the stats bar keeps for it.
pub const DROPOUTS_SAMPLE: &str = "dropouts 9999+";

/// A point in world units.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl From<kudelma_ui_core::Point> for Point {
    fn from(p: kudelma_ui_core::Point) -> Self {
        Self { x: p.x, y: p.y }
    }
}

/// A rectangle in world units, from its top-left corner.
#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl From<kudelma_ui_core::Rect> for Rect {
    fn from(r: kudelma_ui_core::Rect) -> Self {
        Self {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}

/// One module tile on the canvas.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tile {
    pub id: u32,
    pub title: String,
    /// The icon on its header (`icons.<name>`), and the family word it
    /// stands for, which the tile's accessible name ends with. Left out
    /// for a tile with no family (visual-system.md, Family icons).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<&'static str>,
    /// What a screen reader says of the tile beyond its title: a slot's
    /// hover description, such as `Slot for Filter. No part. …`, so an
    /// empty slot's note is not only in pointer hover text (sub-patches.md,
    /// Empty slots). Left out for other tiles.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The spoken line of a module whose face is not built yet but whose
    /// spec writes the line, such as the Delay's "Delay, Tape. 375 ms, a
    /// dotted eighth. …". A screen reader hears it after the neighbours
    /// (canvas-accessibility.md, rule 19). Left out for other tiles.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spoken: Option<String>,
    /// What a tile with nothing to show says it is: its module's
    /// description, for a module with an empty panel, such as the 1-Sample
    /// Delay. A screen reader hears it after the neighbours
    /// (module-faces.md, A module with nothing to show). Left out for other
    /// tiles.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// How many voices the module runs as, when more than one: its header
    /// shows POLY, and a screen reader hears "N voices" (visual-system.md,
    /// Module anatomy). Left out for one voice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voices: Option<u32>,
    pub bounds: Rect,
    /// One per input, from the top.
    pub inputs: Vec<Input>,
    /// One per output: its label and how many assignments it drives.
    pub outputs: Vec<Output>,
    /// The panel's widgets, in focus order.
    pub widgets: Vec<Widget>,
    /// The labels of a designed panel. Left out when it has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<LabelShown>,
    /// The frames of a designed panel. Left out when it has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<FrameShown>,
}

/// Static text on a designed panel (panels.md, The panel editor).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LabelShown {
    /// What it says.
    pub text: String,
    /// Where it is, in world units.
    pub bounds: Rect,
    /// The widget it is read before, by index.
    pub before: usize,
    /// How many of the panel's frames are read before it.
    #[serde(skip)]
    pub frames_before: usize,
    /// The frame it is inside, by index.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<usize>,
}

/// A group on a designed panel: a border around its widgets.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FrameShown {
    /// What the group is called, or empty.
    pub title: String,
    /// Where it is, in world units.
    pub bounds: Rect,
    /// The widgets it holds, by index: the first, and the one after the
    /// last.
    pub widgets: (usize, usize),
}

/// An input port on a tile.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Input {
    pub label: String,
    /// The label as drawn, when the tile cuts it with "…" to fit, as
    /// `Reson…` for `Resonance`. Left out when the whole label shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    pub centre: Point,
    /// The transport signal the input follows while it has no cable, which
    /// shows the clock mark: `bar_phase`, `beat_phase`, or `playing`. Left
    /// out when it shows none (panels.md, Clock mark on transport inputs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follows_transport: Option<&'static str>,
    /// True while the output feeding it carries a signal (panels.md,
    /// Signal activity on ports).
    pub carrying: bool,
}

/// An output port on a tile.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Output {
    pub label: String,
    /// The label as drawn, when the tile cuts it with "…" to fit, as
    /// `Reson…` for `Resonance`. Left out when the whole label shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    pub centre: Point,
    /// True while it carries a signal above -80 dB (panels.md, Signal
    /// activity on ports).
    pub carrying: bool,
    /// The badge: assignments it drives, counting those that are off.
    pub badge: u32,
    /// Where the badge is drawn, or `None` when it shows none.
    pub badge_bounds: Option<Rect>,
}

/// A cable, by its two ends.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cable {
    pub from: CableEnd,
    pub to: CableEnd,
}

/// One end of a cable: an output for `from`, an input for `to`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CableEnd {
    pub module: u32,
    /// The port's index on its side of the tile, from the top.
    pub index: usize,
    /// The port's centre.
    pub point: Point,
}

/// One panel widget and its value.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Widget {
    /// The caption.
    pub label: String,
    /// The label as drawn, when the tile cuts it with "…" to fit, as
    /// `Reson…` for `Resonance`. Left out when the whole label shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    /// knob, fader, number, toggle, select, button, light, readout, meter,
    /// or scope.
    pub kind: &'static str,
    /// Where the widget is drawn. Left out while it is hidden.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Rect>,
    /// True while the module's mode does not use this control (ADR-0030).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// True for a control inside a sub-patch that is exposed on its surface
    /// (sub-patches.md, Exposing). Left out otherwise.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub exposed: bool,
    /// Control position, light brightness, or meter RMS level.
    pub position: f32,
    /// A meter's peak level. 0 for other widgets.
    pub peak: f32,
    /// RMS and peak for a stereo meter's right channel.
    pub right: Option<(f32, f32)>,
    /// True while a meter's clip light is on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub clip: bool,
    /// A meter's peak hold readout. Empty for other widgets.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hold: String,
    /// A metering fader's slot in words: "Signal −12.0 dB", "Not heard",
    /// or "Not patched" (module-faces.md, The Levels face). Left out for
    /// every other widget.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    /// Why a toggle takes no press while a cable decides over it, as "Set
    /// by the cable in Mute gate" (panel-widgets.md, A toggle a cable
    /// drives). Left out otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub driven: Option<String>,
    /// What a Key track switch follows while it is on, as "follows MIDI
    /// Note: Pitch" (filters.md, Key track). Left out otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    /// True for a control of a mixer strip with no cable in, drawn under
    /// the veil (module-faces.md, The Levels face). Left out otherwise.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
    /// A readout's status line, such as "No Send with this name" or
    /// "2 Receives". Empty, and left out, when there is none
    /// (panel-widgets.md, Readout).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub status: String,
    /// True when the status line is a problem, in the warning text style.
    /// Left out for a confirmation, such as "2 Receives".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub status_warning: bool,
    /// The value as text, for controls, a face's words, or a step grid's
    /// lanes, each with its name and summary.
    pub text: String,
    /// "above the range" or "below the range", while the value is past an
    /// end of the control's travel. Left out otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beyond: Option<&'static str>,
    pub modulation: Mark,
    /// A knob's live modulated value, as a position.
    pub live: Option<f32>,
    /// True while a shape preview draws its live shape, dashed. Left out
    /// otherwise (panel-widgets.md, Read-only shape preview).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub live_shape: bool,
    /// The second value of an XY pad or a range. `position`, `modulation`,
    /// and `live` above hold the first, and `text` says both.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second: Option<SecondShown>,
    /// A scope's trace: how many points it draws, and the lowest and
    /// highest, from -1 at the bottom of the frame to 1 at the top. Left
    /// out for other widgets, and for a scope with no trace yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace: Option<TraceShown>,
    /// While motion is reduced, the label on a display's still snapshot,
    /// `1 s ago`: on the scope, the level history, the XY Scope, the
    /// Spectrum widget, and Spectrum's face. Left out otherwise
    /// (module-faces.md, Reduced motion).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age: Option<String>,
    /// A face's handles: each one's target, the square that takes a press,
    /// in world units, in the face's handle order. A screen reader's slider
    /// for a handle's axis is there. A handle that does not show has no
    /// size, and no slider. Empty for other widgets.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub handles: Vec<Rect>,
    /// A face's readouts, each its label and its words, as the face shows
    /// them: a handle's slider takes its description from the one with its
    /// label, so a held time says where it is held. Empty for other
    /// widgets (module-faces.md, The taps face, The handles).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub readouts: Vec<(String, String)>,
    /// What each face handle's place means, in handle order: the words its
    /// slider's description adds after its value, empty where its value
    /// says it all. Empty for other widgets (module-faces.md, The taps
    /// face, The handles).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub handle_meanings: Vec<String>,
    /// A face's handles whose axis across sets nothing now, by index
    /// (module-faces.md, The split face).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub still_handles: Vec<usize>,
    /// For a control with nothing behind it, such as one bound to an empty
    /// slot, why it does nothing: `Filter has no part.`. Left out for every
    /// other widget (sub-patches.md, Empty slots).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inert: Option<String>,
    /// For a control on a designed sub-patch panel that the inner mode does
    /// not use, why: `Not used in Jump`. It still takes edits. Left out
    /// for every other widget (panels.md, Designed panels).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unused: Option<String>,
}

/// The second value of an XY pad or a range, for the snapshot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SecondShown {
    /// Position from 0 to 1.
    pub position: f32,
    /// The value as text, with its unit.
    pub text: String,
    pub modulation: Mark,
    /// The live modulated value, as a position.
    pub live: Option<f32>,
}

/// What a scope's trace shows, for the snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TraceShown {
    /// True when the scope draws the cross for an all-NaN window.
    pub invalid: bool,
    /// Points drawn. 0 further out, where only the level shows.
    pub points: usize,
    /// The lowest point, from -1 to 1.
    pub low: f32,
    /// The highest point, from -1 to 1.
    pub high: f32,
    /// The signal's level, from 0 to 1 (-60 dB to 0 dB). While the full
    /// trace is drawn only its points are compared, so this is the level
    /// last sent; it is exact at the Reduced step, where the level is all
    /// that is drawn (`docs/design/panels.md`, Drawing the scope trace).
    pub level: f32,
}

impl From<&kudelma_canvas::Trace> for TraceShown {
    fn from(trace: &kudelma_canvas::Trace) -> Self {
        let ys = trace.points.iter().map(|p| p[1]);
        let (low, high) = ys.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), y| (lo.min(y), hi.max(y)));
        let empty = trace.points.is_empty();
        Self {
            invalid: trace.invalid,
            points: trace.points.len(),
            low: if empty { 0.0 } else { low },
            high: if empty { 0.0 } else { high },
            level: trace.level,
        }
    }
}

/// What a control shows of its modulation assignments.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    None,
    Range { low: f32, high: f32 },
    Dot,
    Ring,
}

impl From<ModulationMark> for Mark {
    fn from(mark: ModulationMark) -> Self {
        match mark {
            ModulationMark::None => Self::None,
            ModulationMark::Range { low, high } => Self::Range { low, high },
            ModulationMark::Dot => Self::Dot,
            ModulationMark::Ring => Self::Ring,
        }
    }
}

/// Labels a tile cuts, by what they label.
struct Cut(Vec<(TextKind, String)>);

impl Cut {
    /// The label as drawn, if it is cut.
    fn get(&self, kind: &TextKind) -> Option<&String> {
        self.0.iter().find(|(k, _)| k == kind).map(|(_, shown)| shown)
    }
}

/// The port labels and captions a tile cuts with "…", as drawn: the
/// canvas's own text layout decides, so the snapshot cannot disagree with
/// the tile.
fn cut_labels(module: &ModuleView, active: Option<(usize, &str)>, learn: Option<&kudelma_canvas::LearnView>) -> Cut {
    let mut cut = Cut(Vec::new());
    let style = crate::canvas::canvas_style();
    kudelma_canvas::for_each_tile_text(module, style, |item| {
        if let Some(shown) = item.caption_replacement(module, style, active.as_slice(), learn) {
            cut.0.push((item.kind, shown.into_owned()));
            return;
        }
        let label = match item.kind {
            TextKind::Port(port) if port.output => module.outputs.get(port.index).map(|p| &p.label),
            TextKind::Port(port) => module.inputs.get(port.index).map(|p| &p.label),
            TextKind::Caption(index) => module.panel.widgets.get(index).map(|w| &w.label),
            TextKind::Title => Some(&module.title),
            TextKind::Label(index) => module.panel.labels.get(index).map(|l| &l.text),
            TextKind::FrameTitle(index) => module.panel.frames.get(index).map(|f| &f.title),
            TextKind::Badge
            | TextKind::Unknown
            | TextKind::Option(..)
            | TextKind::Value(..)
            | TextKind::Status(..)
            | TextKind::Line(..)
            | TextKind::LaneNumber(..)
            | TextKind::Joiner(..) => None,
        };
        // A widget whose picture or box says what it is draws no caption at
        // all, so none is cut.
        let drawn = !matches!(item.kind, TextKind::Caption(_)) || !item.content.is_empty();
        if drawn && label.is_some_and(|label| *label != item.content) {
            cut.0.push((item.kind, item.content.into_owned()));
        }
    });
    cut
}

fn kind_name(kind: &WidgetViewKind) -> &'static str {
    match kind {
        WidgetViewKind::Knob { .. } => "knob",
        WidgetViewKind::Fader { .. } => "fader",
        WidgetViewKind::XyPad { .. } => "xy_pad",
        WidgetViewKind::Range { .. } => "range",
        WidgetViewKind::Number { .. } => "number",
        WidgetViewKind::Toggle { .. } => "toggle",
        WidgetViewKind::Select { .. } => "select",
        WidgetViewKind::TwoWay { .. } => "two_way",
        WidgetViewKind::Light { .. } => "light",
        WidgetViewKind::Ring { .. } => "ring",
        WidgetViewKind::Readout { .. } => "readout",
        WidgetViewKind::Note { .. } => "note",
        WidgetViewKind::Meter { .. } | WidgetViewKind::PortMeter { .. } => "meter",
        WidgetViewKind::Scope { .. } => "scope",
        WidgetViewKind::LevelHistory => "level_history",
        WidgetViewKind::Spectrum => "spectrum",
        WidgetViewKind::XyScope { .. } => "xy_scope",
        WidgetViewKind::Shape { .. } => "shape",
        WidgetViewKind::Button => "button",
        WidgetViewKind::Keys => "keys",
        WidgetViewKind::Cases => "rule_squares",
        WidgetViewKind::Face(_) => "face",
        WidgetViewKind::Grid(_) => "step_grid",
        WidgetViewKind::Crossings(_) => "crossing_grid",
        WidgetViewKind::Curve(_) => "curve",
    }
}

impl App {
    /// The step grid `index` on tile `tile` as text: each lane's name and
    /// summary, out of the cells the canvas draws.
    fn grid_text(&self, tile: u32, index: usize, view: &kudelma_canvas::GridView) -> String {
        let shown = if view.larger {
            crate::canvas::View::Larger
        } else {
            crate::canvas::View::Canvas
        };
        let cells = self.grid_cells(shown, tile, index);
        crate::canvas::access::grid_text(view, &cells)
    }

    /// The curve `index` on tile `tile` as text: its words, worked out
    /// beside the data the canvas draws when that data changed.
    fn curve_text(&self, tile: u32, index: usize) -> String {
        let data = self.session.data_widgets.views().curve(tile, index);
        data.map(|data| data.words.clone()).unwrap_or_default()
    }

    /// True when the output feeding this input carries a signal: an input
    /// shows its source's activity.
    fn input_carrying(&self, module: u32, index: usize) -> bool {
        self.session.controller.graph().cables().any(|(from, to)| {
            to.module == kudelma_core::ModuleId(module) && to.port == index && self.session.carrying.contains(&from)
        })
    }

    /// Runs the idle engine for `frames` frames, then takes the live values,
    /// lights, meter levels, and scope traces it left, through the same
    /// messages the window uses. With no window to say what is on screen,
    /// every module and sub-patch counts as shown.
    ///
    /// The run plays block by block and reads the telemetry queues after
    /// every block, so it never fills them, and `telemetry_dropped` counts
    /// only real drops (`docs/design/control-channel.md`, Stats and cut
    /// labels in the snapshot). Before the last second, the lead-in, it
    /// keeps only the meter readings, for the clip lights and peak holds, so
    /// a clip in the lead-in lights its light; it throws the scope and pair
    /// chunks away. The meters show the end of the run, and the scopes and
    /// XY scopes its last second.
    pub(crate) fn run_engine(&mut self, frames: usize) {
        let mut run = self.start_run(frames);
        self.run_slice(&mut run, frames);
        self.finish_run(run);
    }

    /// Starts a run of `frames` frames: [`App::run_slice`] then plays it,
    /// whole or in slices, and [`App::finish_run`] shows where it ended.
    pub(crate) fn start_run(&mut self, frames: usize) -> EngineRun {
        self.session.seen.canvas.displays = self.display_tiles();
        // Meters and scopes need their probes before the engine runs.
        self.sync_probes();
        let rate = self.session.engine.monitor.sample_rate();
        EngineRun {
            left: frames,
            watch: self.session.engine.monitor.watched(),
            watcher: crate::monitor::Watcher::default(),
            rate,
            start: self.clock.now(),
            played: 0,
            read_every: ((crate::monitor::SCOPE_INTERVAL.as_secs_f64() * f64::from(rate)) as usize).max(1),
            since_read: 0,
            pending: Default::default(),
            readings: Vec::new(),
        }
    }

    /// Plays `frames` more frames of the run, or what is left of it. The
    /// watcher takes the last second of the whole run, however it is sliced,
    /// at the time the frames played set, and the meters the last 100 ms of
    /// the slice. Before the last second only clip peaks are noted, so a
    /// trace shows the last second, as a scope's trigger looks back that far.
    pub(crate) fn run_slice(&mut self, run: &mut EngineRun, frames: usize) {
        let block = self.session.controller.config().max_block;
        let mut remaining = frames.min(run.left);
        run.readings.clear();
        while remaining > 0 {
            // The traces start at the last second, so a block ends there.
            let before = run.left.saturating_sub(SCOPE_WINDOW);
            let n = remaining.min(block).min(if before > 0 { before } else { run.left });
            self.process(n);
            let (meters, chunks) = self.session.engine.monitor.take_telemetry();
            let pairs = self.session.engine.monitor.take_pairs();
            run.played += n;
            if remaining <= METER_WINDOW {
                run.readings.extend(meters.iter().copied());
            }
            if before == 0 {
                run.pending.0.extend(meters);
                run.pending.1.extend(chunks);
                run.pending.2.extend(pairs);
                run.since_read += n;
                if run.since_read >= run.read_every {
                    run.read();
                }
            } else {
                run.watcher.note_peaks(&run.watch, &meters);
            }
            remaining -= n;
            run.left -= n;
        }
    }

    /// Shows the levels, the live values, and the lights where the run
    /// stands.
    pub(crate) fn show_run(&mut self, run: &EngineRun) {
        self.show_levels(run);
        self.show_live();
    }

    /// The meters' levels, where the run stands.
    fn show_levels(&mut self, run: &EngineRun) {
        // One update, so the levels do not fall with the time the run took.
        let mut levels = Levels::default();
        levels.update(&run.readings, self.clock.now());
        self.apply(crate::Message::Meters(levels.all().collect()));
    }

    /// The live values and the lights, as the engine left them.
    fn show_live(&mut self) {
        self.apply(crate::Message::LiveFrame);
        if let Some(watch) = self.watched_lights() {
            self.apply(crate::Message::Lights(watch.read()));
        }
    }

    /// Shows where the run ended: the levels, the traces, the activity, the
    /// live values, and the lights.
    pub(crate) fn finish_run(&mut self, mut run: EngineRun) {
        self.show_levels(&run);
        // The last read takes what arrived since the one before, with the
        // clip peaks. Then every picture goes out, changed or not, so none
        // of an earlier run's stays on screen. The meters come from the end
        // of the run instead (show_levels).
        run.read();
        let mut update = run
            .watcher
            .take(&run.watch, &[], std::iter::empty(), run.rate, run.now());
        update.levels = Vec::new();
        run.watcher.show_all(&run.watch, run.rate, &mut update);
        self.apply(crate::Message::Telemetry(update));
        self.show_live();
    }

    /// The stats bar's audio numbers. `App::stats_bar` draws them and the
    /// snapshot holds them.
    pub(crate) fn stats_model(&self) -> Stats {
        let engine = self.session.controller.stats();
        let telemetry_dropped = engine.dropped_meters.load(std::sync::atomic::Ordering::Relaxed)
            + engine.dropped_scope.load(std::sync::atomic::Ordering::Relaxed)
            + engine.dropped_pairs.load(std::sync::atomic::Ordering::Relaxed);
        let (playing, load, max_load) = match self.session.engine.stream.stats() {
            Some(stats) => {
                let s = stats.snapshot();
                (true, s.last_load, self.session.engine.stream.load().1)
            }
            None => (false, 0.0, 0.0),
        };
        Stats {
            label: self.session.engine.stream.label().to_string(),
            playing,
            load,
            max_load,
            dropouts: self.alerts.dropout_count(),
            telemetry_dropped,
            input_alert: self.alerts.input_drift(),
            output_silenced: self.alerts.output_silenced(),
            output_clipped: self.alerts.output_clipped(),
        }
    }

    /// What the user sees now.
    pub(crate) fn ui_snapshot(&self) -> UiSnapshot {
        self.snapshot_models(self.right_tab == crate::matrix::Tab::Outline || self.a11y.is_active())
    }

    /// The spoken line a module's panel forms itself, if it has one
    /// (canvas-accessibility.md, rule 19), as the last refresh of the panel
    /// values stored it. A slot's tile says its part's line.
    fn spoken_line(&self, tile: kudelma_core::ModuleId) -> Option<String> {
        let module = self.session.hierarchy.part_of_slot(tile).unwrap_or(tile);
        self.session
            .values
            .spoken(module.0)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
    }

    /// The tile `m` as the window shows it.
    pub(crate) fn tile_shown(&self, m: &kudelma_canvas::ModuleView) -> Tile {
        let active = self.a11y.focus().filter(|(id, _)| *id == m.id).and_then(|(id, index)| {
            self.session
                .values
                .get(id, index)
                .map(|value| (index, value.text.as_str()))
        });
        let cut = cut_labels(m, active, self.session.learn.shown());
        Tile {
            id: m.id,
            title: m.title.clone(),
            icon: m.icon,
            family: m.icon.and_then(crate::scene::family_word),
            description: self
                .session
                .hierarchy
                .slot(kudelma_core::ModuleId(m.id))
                .map(|_| m.hover.description.clone()),
            spoken: self.spoken_line(kudelma_core::ModuleId(m.id)),
            about: (m.panel.widgets.is_empty() && self.session.hierarchy.slot(kudelma_core::ModuleId(m.id)).is_none())
                .then(|| m.hover.description.clone())
                .filter(|about| !about.is_empty()),
            voices: m.is_poly().then_some(m.voices),
            bounds: m.bounds().into(),
            inputs: m
                .inputs
                .iter()
                .enumerate()
                .map(|(index, p)| Input {
                    label: p.label.clone(),
                    shown: cut
                        .get(&TextKind::Port(PortRef {
                            module: m.id,
                            output: false,
                            index,
                        }))
                        .cloned(),
                    centre: m.input_position(index).into(),
                    follows_transport: p.follows_transport.map(|s| s.name()),
                    carrying: self.input_carrying(m.id, index),
                })
                .collect(),
            outputs: m
                .outputs
                .iter()
                .enumerate()
                .map(|(index, p)| Output {
                    label: p.label.clone(),
                    shown: cut
                        .get(&TextKind::Port(PortRef {
                            module: m.id,
                            output: true,
                            index,
                        }))
                        .cloned(),
                    centre: m.output_position(index).into(),
                    carrying: self.session.carrying.contains(&kudelma_core::OutputRef {
                        module: kudelma_core::ModuleId(m.id),
                        port: index,
                    }),
                    badge: p.badge,
                    badge_bounds: self.session.scene.badge_bounds(m.id, index).map(Rect::from),
                })
                .collect(),
            widgets: m
                .panel
                .widgets
                .iter()
                .enumerate()
                .map(|(index, w)| self.widget_shown(m, (index, w), cut.get(&TextKind::Caption(index)).cloned()))
                .collect(),
            labels: (m.panel.labels.iter().enumerate())
                .filter_map(|(index, label)| {
                    Some(LabelShown {
                        text: label.text.clone(),
                        bounds: m.label_bounds(index)?.into(),
                        before: label.before,
                        frames_before: label.frames_before,
                        frame: label.frame,
                    })
                })
                .collect(),
            frames: (m.panel.frames.iter().enumerate())
                .filter_map(|(index, frame)| {
                    Some(FrameShown {
                        title: frame.title.clone(),
                        bounds: m.frame_bounds(index)?.into(),
                        widgets: (frame.widgets.start, frame.widgets.end),
                    })
                })
                .collect(),
        }
    }

    /// One widget of tile `m` as it shows now. `shown` is its caption where
    /// the tile cuts it.
    fn widget_shown(
        &self,
        m: &kudelma_canvas::ModuleView,
        (index, w): (usize, &kudelma_canvas::WidgetView),
        shown: Option<String>,
    ) -> Widget {
        let value = self.session.values.get(m.id, index).cloned().unwrap_or_default();
        Widget {
            // A letter or a symbol draws no caption: its name
            // stands here, as it leads its hover text.
            label: if w.label.is_empty()
                && matches!(w.kind, WidgetViewKind::Number { .. } | WidgetViewKind::Toggle { .. })
            {
                w.hover_title().to_owned()
            } else {
                w.label.clone()
            },
            shown,
            kind: kind_name(&w.kind),
            bounds: m.widget_bounds(index).map(Rect::from),
            hidden: w.hidden,
            exposed: w.exposed,
            position: value.position,
            peak: value.peak,
            right: value.right,
            clip: value.clip,
            slot: value.slot_meter.map(slot_words),
            driven: value.driven,
            follows: self.follows_words(m.id, index, &w.kind),
            quiet: value.quiet,
            hold: value.hold,
            status: value.status,
            status_warning: value.status_warning,
            // A face's words are a live value of their own, a step
            // grid's are its lanes' summaries, and a curve's are its
            // points.
            text: match (self.session.values.face_text(m.id, index), &w.kind) {
                (Some(text), _) => text.to_string(),
                (None, WidgetViewKind::Grid(view)) => self.grid_text(m.id, index, view),
                (None, WidgetViewKind::Curve(_)) => self.curve_text(m.id, index),
                (None, _) => value.text,
            },
            beyond: value.beyond.map(kudelma_canvas::Beyond::words),
            modulation: value.modulation.into(),
            live: value.live,
            live_shape: !value.live_shape.is_empty(),
            second: value.second.map(|second| SecondShown {
                position: second.position,
                text: second.text,
                modulation: second.modulation.into(),
                live: second.live,
            }),
            trace: self.face_trace(m.id, index).map(TraceShown::from),
            age: (self.motion_reduced() && w.is_snapshot() && !w.hidden)
                .then(|| kudelma_canvas::Trace::SNAPSHOT_AGE.to_string()),
            handles: match (w.face(), m.widget_bounds(index), value.face.as_ref()) {
                (Some(face), Some(bounds), Some(shown)) => {
                    let layout = kudelma_canvas::FaceLayout::new(bounds, face);
                    shown
                        .handles
                        .iter()
                        .map(|place| match place.shown {
                            true => Rect::from(layout.handle_target(*place)),
                            false => Rect::default(),
                        })
                        .collect()
                }
                _ => Vec::new(),
            },
            readouts: value
                .face
                .as_ref()
                .map(|face| face.readouts.clone())
                .unwrap_or_default(),
            still_handles: value.face.as_ref().map(|face| face.still.clone()).unwrap_or_default(),
            handle_meanings: value
                .face
                .as_ref()
                .map(|face| face.handle_meanings.iter().map(|words| words.to_string()).collect())
                .unwrap_or_default(),
            inert: w.inert.then(|| w.hover.description.clone()),
            unused: w.unused.clone(),
        }
    }

    /// Reads the visible models, with outline rows on request.
    fn snapshot_models(&self, include_outline: bool) -> UiSnapshot {
        let tiles = self
            .session
            .scene
            .modules()
            .iter()
            .map(|m| self.tile_shown(m))
            .collect();
        // The canvas skips cables to modules or ports it does not have.
        let end = |module: u32, output: bool, index: usize| {
            let point = self.session.scene.port_position(PortRef { module, output, index })?;
            Some(CableEnd {
                module,
                index,
                point: point.into(),
            })
        };
        let cables = self
            .session
            .scene
            .cables()
            .iter()
            .filter_map(|c| {
                Some(Cable {
                    from: end(c.from.0, true, c.from.1)?,
                    to: end(c.to.0, false, c.to.1)?,
                })
            })
            .collect();
        UiSnapshot {
            title: self.title(),
            status: self.alerts.status().to_string(),
            status_severity: self.alerts.severity(),
            errors: self.alerts.kept().to_vec(),
            learning: self.session.learn.is_on(),
            toolbar: self.toolbar_model(),
            undo: self.session.edits.history.undo_step().map(|s| s.name().to_string()),
            redo: self.session.edits.history.redo_step().map(|s| s.name().to_string()),
            selection: self.session.selection.iter().copied().collect(),
            level: self.session.hierarchy.path_names(&self.session.level),
            port_hit_radius: PORT_HIT_RADIUS,
            tiles,
            cables,
            pane: self.pane_open.then(|| self.pane_shown()).flatten(),
            larger: self.larger_shown(),
            inspector: self.inspector_model(),
            help: self.overlays.help.as_ref().map(|help| help.model.clone()),
            recent: self.overlays.recent_rows().cloned(),
            browser: self.overlays.browser().map(|open| open.model().clone()),
            patches: self.overlays.patches().map(|open| open.model().clone()),
            question: self.overlays.question.as_ref().map(crate::question::Question::model),
            preferences: self.preferences_model(),
            licence: self
                .overlays
                .chooser
                .as_ref()
                .map(crate::licence_chooser::Chooser::model),
            matrix: self.session.matrix.model(
                self.session.controller.graph(),
                &self.session.hierarchy,
                &self.session.level,
                &self.session.selection,
                self.right_tab,
            ),
            outline: if include_outline {
                self.outline_rows().to_vec()
            } else {
                Vec::new()
            },
            stats: self.stats_model(),
            stats_items: self
                .bars_model()
                .items
                .iter()
                .map(|item| StatsItem {
                    name: item.name,
                    text: item.text.clone(),
                    severity: item.tone,
                    colour: item.tone.map(|tone| colour_text(crate::stats_bar::tone_colour(tone))),
                    bold: item.bold(),
                    word: item.severity_word(),
                    icon: item.icon(),
                })
                .collect(),
            status_look: {
                let severity = self.alerts.severity();
                StatusLook {
                    colour: colour_text(crate::stats_bar::tone_colour(severity)),
                    bold: crate::stats_bar::bold_word(
                        severity,
                        &crate::alerts::labelled(severity, self.alerts.status()),
                    ),
                    icon: if self.alerts.status().is_empty() {
                        None
                    } else {
                        crate::bars::severity_icon(severity)
                    },
                }
            },
            pointer: self.pointer_state(),
            typed_field: self.typed_field_state(),
        }
    }
}

/// The app as the window builds it, without audio or MIDI, with the
/// modules `--select` names selected and the engine run for `--frames`
/// frames. For `--dump-ui` and `--screenshot-window`.
pub fn headless(args: &Args) -> Result<App, String> {
    let config = kudelma_core::EngineConfig {
        output_safety: args.output_safety.unwrap_or_default(),
        ..kudelma_core::EngineConfig::with_sample_rate(48_000.0)
    };
    // A headless run reads no preferences, so it has no library folder:
    // linked sub-patches show their stored copies.
    let mut loaded = crate::Loaded::read_now(config, args.test_modules, args.source(), &kudelma_patch::NoLibrary)?;
    loaded.log();
    crate::audio_data::load_now(&mut loaded);
    let mut app = App::assemble(
        Err("headless".to_string()),
        48_000.0,
        loaded,
        1,
        args,
        crate::settings::Rig::empty(),
        false,
    );
    app.sidebar_open = args.sidebar;
    for &id in &args.select {
        // Any tile: a module, a sub-patch tile, or a port tile.
        let known = app
            .session
            .hierarchy
            .tile(app.session.controller.graph(), kudelma_core::ModuleId(id))
            .is_some();
        if !known {
            return Err(format!("no module {id} in the patch"));
        }
        app.session.selection.insert(id);
    }
    if let Some(target) = &args.view.focus {
        let control = crate::screenshot::find_control(&app.session.controller, &app.session.hierarchy, target)?;
        app.session.selection.insert(control.0);
        app.canvas_event(kudelma_canvas::CanvasEvent::FocusChanged(Some(control)));
    }
    app.sync_part_authors();
    if args.show_help {
        if app.session.selection.len() != 1 {
            return Err("--show-help needs exactly one selected module".to_string());
        }
        app.handle(crate::Message::ShowHelp);
    }
    if let Some(frames) = args.frames {
        if args.hold_note
            && let Some(midi) = &app.rig.midi.input
        {
            kudelma_host_desktop::send_midi(midi, kudelma_core::MidiEvent::note_on(0, 0, 57, 100));
        }
        app.play_module_view(args);
        app.run_engine(frames);
    }
    Ok(app)
}

/// `kudelma-app --dump-ui`: returns the snapshot of the [`headless`] app as
/// JSON.
pub fn run(args: &Args) -> Result<String, String> {
    serde_json::to_string_pretty(&headless(args)?.snapshot_models(true)).map_err(|e| e.to_string())
}

/// Writes a value in a snapshot as its text, for a type with no serde form
/// of its own, such as a UI ID.
pub(crate) fn display<S: serde::Serializer>(value: &impl std::fmt::Display, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(value)
}

#[cfg(test)]
mod tests;

/// A metering fader's slot in words, for its description (module-faces.md,
/// The Levels face): the level one decimal in dB, as a meter reads.
pub(crate) fn slot_words(meter: kudelma_canvas::SlotMeter) -> String {
    if !meter.patched {
        "Not patched".to_string()
    } else if !meter.heard {
        "Not heard".to_string()
    } else if meter.db.is_nan() || meter.db <= -60.0 {
        "Signal below \u{2212}60 dB".to_string()
    } else {
        let db = meter.db;
        let sign = if db < 0.0 { "\u{2212}" } else { "+" };
        format!("Signal {sign}{:.1} dB", db.abs())
    }
}
