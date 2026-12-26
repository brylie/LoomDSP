//! `kudelma-app`: the Kudelma desktop app.
//!
//! Phase 1 prototype: the patch canvas (ADR-0010), an inspector for the
//! selected module, live audio and MIDI, and a stats bar for measuring the
//! canvas against the performance gates in NFR-PERF-04.
//!
//! A library, so that tests under `tests/` can import `ui_test::Ui` with the
//! `test-ui` feature. The program in `src/bin/kudelma-app.rs` calls [`run`].

mod a11y;
mod alerts;
#[cfg(test)]
mod all_modules_tests;
mod app_lists;
mod audio_data;
mod audio_watch;
#[cfg(test)]
mod autosave_tests;
mod bars;
mod bench;
mod boot;
mod breadcrumb;
mod browser;
mod builtin;
mod cable_picker;
mod canvas;
mod canvas_events;
mod chord_lists;
mod chord_words;
mod chrome;
mod clip;
mod clipboard;
mod clipboard_write;
mod clock;
mod control;
mod controls;
mod crossings;
mod curve_edits;
mod data_widgets;
mod devices;
mod dialogs;
mod document;
mod documents;
mod drafts;
mod drawing;
#[cfg(test)]
mod driven_tests;
mod editing;
mod edits;
#[cfg(test)]
mod example_tests;
mod face_images;
mod faces;
mod file_commands;
mod files;
#[cfg(test)]
mod free_place_tests;
#[cfg(test)]
mod gallery_tests;
mod gestures;
mod grid_current;
mod grid_edits;
mod growth;
mod help;
mod history;
mod holds;
#[cfg(test)]
mod input_label_tests;
mod input_owner;
mod input_session;
mod input_watch;
mod inspector;
#[cfg(test)]
mod key_order_tests;
mod key_track;
mod larger;
mod layers;
mod layout;
mod learn;
mod levels;
mod library_group;
#[cfg(test)]
mod library_tests;
mod licence_chooser;
mod lights;
mod live;
mod matrix;
mod menus;
mod message_class;
mod modes;
mod modulation;
mod module_sheet;
mod module_view;
mod monitor;
mod motion;
mod offscreen;
mod opening;
mod outline;
mod overlays;
mod pane;
mod panel_actions;
mod panic;
mod param;
#[cfg(test)]
mod parity_tests;
mod patch_file;
mod patch_info;
mod patch_map;
mod patches;
mod places;
mod pointer;
#[cfg(test)]
mod polysynth_tests;
mod preferences;
mod probe_menu;
#[cfg(test)]
mod qa_tests;
mod question;
mod recent;
mod recovery;
mod runtime_app;
mod runtime_fields;
#[cfg(test)]
mod saved_name_tests;
mod saving;
#[cfg(test)]
mod scale_tests;
mod scene;
mod screenshot;
mod script_vars;
mod seeds;
#[cfg(test)]
mod seeds_tests;
mod seen;
#[cfg(test)]
mod select_list_tests;
mod services;
mod session;
mod settings;
mod shortcut;
mod sidebar;
mod slots;
mod snapshot;
mod spectrum;
pub mod start_failure;
mod stats_bar;
mod stream;
mod style;
mod subscriptions;
mod surface;
mod switch;
mod tabs;
mod taking;
mod targets;
mod telemetry;
mod terminal;
#[cfg(any(test, feature = "test-ui"))]
mod test_panels;
mod time_traces;
mod timers;
mod toolbar;
mod tuning_import;
#[cfg(test)]
mod two_way_tests;
mod ui_ids;
#[cfg(any(test, feature = "test-ui"))]
#[expect(dead_code, reason = "the crate's unit tests use the rest of this harness")]
pub mod ui_test;
mod undo;
mod view;
mod watcher;
mod watching;
mod wave_capture;
mod whole_audio;
mod window_now;
mod window_start;
mod xy;

use clap::Parser;
use kudelma_canvas::CanvasEvent;
use kudelma_core::{
    Controller, InputRef, MidiEvent, ModuleDescriptor, ModuleId, OutputRef, OutputSafety, ProbeId, display, param,
};
use kudelma_modules::transport;
use kudelma_patch::Patch;
use kudelma_ui_core::Point;
use kudelma_ui_core::Size;
use matrix::{Event as MatrixEvent, Tab as RightTab};
use overlays::Overlay;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// The modules a patch can use: the built-ins, and with `test_modules`
/// also the `test.` modules from `kudelma_modules::test_modules`, which have widgets
/// no built-in module has yet. The app's own tests always get them.
fn registry(test_modules: bool) -> Arc<kudelma_core::Registry> {
    if !(test_modules || cfg!(test)) {
        return kudelma_modules::registry();
    }
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).expect("built-in modules are valid and unique");
    kudelma_modules::test_modules::register(&mut registry).expect("test modules are valid and unique");
    Arc::new(registry)
}

#[derive(Parser, Debug, Clone)]
#[command(name = "kudelma-app", version, about = "Kudelma desktop app")]
struct Args {
    /// Patch file (.ron) to open.
    patch: Option<PathBuf>,
    /// Instead of a file, generate a test patch with about this many modules.
    #[arg(long, value_name = "N")]
    generate: Option<usize>,
    /// Do not open an audio device.
    #[arg(long)]
    no_audio: bool,
    /// Open no audio device, but play the engine from a timer at 48 kHz, so
    /// live values, lights, and meters move. Nothing is heard. For machines
    /// without audio and for scripts.
    #[arg(long, conflicts_with = "no_audio")]
    fake_audio: bool,
    /// Save what the engine plays to this WAV file (32-bit float, stereo),
    /// until the app quits. Opening a patch, New, and a device change keep
    /// recording into the same file; a device at another sample rate ends
    /// the recording. Standard WAV is limited to 4 GiB (about 3 hours at 48 kHz).
    #[arg(long, value_name = "WAV", conflicts_with = "no_audio")]
    record: Option<PathBuf>,
    /// Benchmark options.
    #[command(flatten)]
    bench: bench::Options,
    /// The control channel: --control, --control-script.
    #[command(flatten)]
    control: control::Options,
    /// Safety stage on the output for this run: low-latency, clean, or off
    /// (ADR-0019). Without it, the saved preference applies. Not saved.
    #[arg(long)]
    output_safety: Option<OutputSafety>,
    /// Devices and the preferences file: --preferences, --device,
    /// --sample-rate, --buffer, --midi, --no-midi.
    #[command(flatten)]
    devices: devices::Options,
    /// Saving a still image of the canvas instead of opening a window.
    #[command(flatten)]
    view: screenshot::Options,
    /// One module alone, for developers: --module, --drive.
    #[command(flatten)]
    module_view: module_view::Options,
    /// A picture of a module's states: --module-sheet.
    #[command(flatten)]
    module_sheet: module_sheet::Options,
    /// Print what the UI shows (tiles, inspector, status bar, undo steps,
    /// window title) as JSON and exit, without a window, audio, or MIDI.
    #[arg(long, conflicts_with = "screenshot", groups = ["inspect", "focusable_output"])]
    dump_ui: bool,
    /// With --dump-ui or --screenshot-window: select this module, so the
    /// inspector shows it. Repeat to select several.
    #[arg(long, value_name = "MODULE", requires = "inspect")]
    select: Vec<u32>,
    /// With --dump-ui or --screenshot-window: open the sidebar, so the
    /// window shows the inspector. The app starts with it closed
    /// (visual-system.md, The sidebar).
    #[arg(long, requires = "inspect")]
    sidebar: bool,
    /// With --dump-ui or --screenshot-window, open help for the selected tile.
    #[arg(long, requires_all = ["inspect", "select"])]
    show_help: bool,
    /// With --dump-ui or --screenshot-window: first run the engine for N
    /// frames at 48 kHz on silent input, so live values, lights, and meters
    /// show where the engine left them.
    #[arg(long, value_name = "N", requires = "inspect")]
    frames: Option<usize>,
    /// With --frames: hold a note (A3, as the Hold note button plays it)
    /// while the engine runs, so a voice patch sounds and its scopes show a
    /// wave.
    #[arg(long, requires = "frames")]
    hold_note: bool,
    /// Keep autosave recovery copies in this folder instead of the
    /// per-user one (docs/design/autosave.md). For tests and scripts.
    #[arg(long, value_name = "FOLDER", conflicts_with = "no_recovery")]
    recovery_dir: Option<PathBuf>,
    /// No autosave and no crash recovery for this run.
    #[arg(long)]
    no_recovery: bool,
    /// For developers: also load the `test.` modules, which have every
    /// panel widget, and list them in the module browser. A patch that
    /// uses them, such as examples/dev/test-widgets.ron, loads only with
    /// this flag.
    #[arg(long)]
    test_modules: bool,
    /// For developers: show the frame meter's Measure and Move camera
    /// switches in the status bar. They also show with --measure,
    /// --measure-idle, or --bench (docs/design/visual-system.md).
    #[arg(long)]
    dev: bool,
}

impl Args {
    /// Where the patch comes from.
    fn source(&self) -> Source<'_> {
        if self.module_view.module.is_some() {
            return Source::Module(&self.module_view);
        }
        match (&self.patch, self.generate) {
            (_, Some(modules)) => Source::Generated(layout::Generate {
                modules,
                moving: self.bench.moving,
            }),
            (Some(path), None) => Source::File(path),
            (None, None) => Source::Empty,
        }
    }

    /// Whether the control channel drives this run, so its client answers questions.
    fn is_driven(&self) -> bool {
        !self.control.listeners().is_empty()
    }

    /// Whether this run measures itself, so nobody answers.
    fn is_measured(&self) -> bool {
        self.bench.reporter().is_some()
    }

    /// Whether nobody watches this run: the control channel drives it, or it
    /// measures itself.
    fn is_unattended(&self) -> bool {
        self.is_driven() || self.is_measured()
    }

    /// Where this run keeps recovery copies, or `None` when it keeps none:
    /// with --no-recovery, in runs nobody watches, which must not stop at a
    /// dialog or use up a user's copy, and with --module, whose patch is no
    /// work to give back (`docs/design/autosave.md`).
    fn recovery_root(&self) -> Option<Result<PathBuf, String>> {
        if self.no_recovery || self.is_unattended() || self.module_view.module.is_some() {
            return None;
        }
        match &self.recovery_dir {
            Some(dir) => Some(Ok(dir.clone())),
            // Tests never touch the real folder.
            None if cfg!(test) => None,
            None => Some(recovery::default_root()),
        }
    }
}

/// Runs the program with the command line it was started with.
pub fn run() -> Result<(), kudelma_ui::shell::Error> {
    let mut args = Args::parse();
    if let Err(e) = args.module_view.check(&args) {
        eprintln!("kudelma-app: {e}");
        std::process::exit(1);
    }
    if args.bench.bench_autosave_copy {
        if args.patch.is_none() && args.generate.is_none() {
            args.generate = Some(300);
        }
        match snapshot::headless(&args) {
            Ok(app) => bench::autosave_copy(&app),
            Err(e) => {
                eprintln!("kudelma-app: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if let Some(path) = &args.module_sheet.module_sheet {
        if let Err(e) = module_sheet::run(&args, path) {
            eprintln!("kudelma-app: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(path) = &args.view.screenshot {
        if let Err(e) = screenshot::run(&args, path) {
            eprintln!("kudelma-app: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(path) = &args.view.screenshot_window {
        if let Err(e) = screenshot::run_window(&args, path) {
            eprintln!("kudelma-app: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.dump_ui {
        match snapshot::run(&args) {
            Ok(json) => println!("{json}"),
            Err(e) => {
                eprintln!("kudelma-app: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let mut app = match App::start(args.clone()) {
        Ok(app) => app,
        Err(e) => {
            start_failure::report(&e);
            std::process::exit(1);
        }
    };
    app.remember_opened_at_start(&args);
    let result = kudelma_ui::shell::run(
        app,
        layers::AppLayers::new(),
        services::AppServices,
        window_start::options(args.bench.measure_tree),
    );
    // A control script that stopped early asks for its own status.
    match control::exit_status() {
        0 => result,
        status => std::process::exit(status),
    }
}

/// The window size the app opens with.
const WINDOW: Size = Size::new(1440.0, 900.0);
#[derive(Debug, Clone)]
enum Message {
    /// The player pressed × on a kept error.
    DismissError(alerts::Cause),
    Canvas(CanvasEvent),
    /// What the Panel pane's canvas reports (`pane.rs`).
    Pane(CanvasEvent),
    /// What the larger view's canvas reports (`larger.rs`).
    Larger(CanvasEvent),
    /// Close the larger view: Close, a press outside it, or Escape.
    CloseLarger,
    /// Open a curve's or a step grid's larger view from its menu: the tile
    /// and the widget's index.
    OpenLarger {
        tile: u32,
        widget: usize,
    },
    /// Tab from the larger view's Close: back to its widget.
    LargerWidget,
    /// Show another of the sets a grid in the larger view can show, from 0,
    /// as its list picks.
    LargerLane(usize),
    /// A drag of an inspector row's label: on Start, the row's Expose
    /// button for the enclosing surface; after it, none, since the drag
    /// holds the row (panels.md, Expose by drag, From the inspector). The
    /// pointer is `None` outside the window.
    RowDrag(Option<inspector::ExposureRow>, kudelma_ui::DragPhase, Option<Point>),
    /// View › Panel: opens the Panel pane, or closes it.
    TogglePane,
    /// The Sidebar button, View › Sidebar, and Cmd+I or Ctrl+I: opens the
    /// sidebar, or closes it.
    ToggleSidebar,
    /// Tab, or Shift+Tab (`back`), goes into the Panel pane.
    EnterPane {
        back: bool,
    },
    /// Escape goes from the Panel pane to the canvas.
    LeavePane,
    /// The Panel pane's More, and the menus of its meters.
    PaneMenu(pane::menu::Message),
    /// The Panel pane's Edit mode.
    PanelEdit(pane::edit::Message),
    /// The runtime has updated the window's scale.
    WindowRescaled,
    /// The system's motion setting changed, as the window's driver read it.
    SystemMotion,
    /// The system's contrast setting changed, as the window's driver read
    /// it: the canvas draws with each tile's outline, or without.
    SystemContrast,
    /// The toolbar's widest set was measured with the window's typesetter:
    /// the least width it needs (`App::widest_toolbar`).
    ToolbarMeasured(f32),
    /// The toolbar asks for the module browser at the centre of the canvas.
    OpenBrowser,
    /// Picks a port in the cable menu, or disconnects its chosen input.
    CablePort {
        start: Option<kudelma_canvas::PortRef>,
        port: Option<kudelma_canvas::PortRef>,
    },
    /// Open help for the browser highlight or selected tile.
    ShowHelp,
    /// Open the keyboard shortcuts page in the help overlay.
    ShowShortcuts,
    /// Open help for a specific tile.
    ShowModuleHelp(u32),
    /// Reset every clip light and peak hold on a module, from the inspector.
    ResetClip(u32),
    /// Reset a step grid's cell to its default, from the cell's menu: the
    /// tile, the grid's widget index, the lane, and the step. No step resets
    /// every step of a bars grid's slot.
    GridReset {
        tile: u32,
        widget: usize,
        lane: usize,
        step: Option<usize>,
    },
    /// Take step `step` out of a chord grid's lane, from its cell's menu's
    /// "Remove step": the tile, the grid's widget index, and the step.
    GridRemoveStep {
        tile: u32,
        widget: usize,
        step: usize,
    },
    /// Open the typed field on a step grid's value or both cell, from the
    /// cell's menu's "Set value…": the tile, the grid's widget index, the
    /// lane, and the step.
    GridSetValue {
        tile: u32,
        widget: usize,
        lane: usize,
        step: usize,
    },
    /// Mute or unmute a crossing, or reset it, from its cell's menu: the
    /// tile, the grid's widget index, the crossing counted row by row, and
    /// the item (panel-widgets.md, Crossing grid, Context menu).
    CrossingMenu {
        tile: u32,
        widget: usize,
        cell: usize,
        item: crossings::MenuPick,
    },
    /// Reset a Divide's two counts, from the inspector's Reset counts or a
    /// double-click on its face (module-faces.md, Divide near zero).
    ResetCounts(u32),
    /// Close module help.
    CloseHelp,
    /// Open the current help example as a patch.
    HelpExample,
    /// A link in bundled help was selected.
    HelpLink(String),
    /// Close the tile menu.
    CloseTileMenu,
    /// Show a level of the patch: the top, or the inside of a sub-patch
    /// (the breadcrumb bar).
    OpenLevel(kudelma_patch::ModulePath),
    /// Open the sub-patch tile with this id.
    OpenTile(u32),
    /// Make a sub-patch of the selection and this tile (the tile menu).
    MakeSubPatch(u32),
    /// Dissolve this sub-patch tile (the tile menu).
    DissolveSubPatch(u32),
    /// Save this sub-patch tile to the library (the tile menu).
    SaveToLibrary(u32),
    /// Save the selection and this tile to the library as a group, which
    /// the module browser pastes back loose (the tile menu; sub-patches.md,
    /// Saved groups).
    SaveSelectionToLibrary(u32),
    /// Make this linked sub-patch tile a plain copy (the tile menu).
    Unlink(u32),
    /// Make this module or sub-patch tile the part of a new slot for the
    /// role with this id (the tile menu; sub-patches.md, Slots).
    MakeSlot {
        /// The tile.
        module: u32,
        /// The role's id, such as `core.role.filter`.
        role: String,
    },
    /// Swap what this slot tile holds (the tile menu, the inspector).
    SwapSlot {
        /// The slot tile.
        slot: u32,
        /// The part to take.
        to: slots::SwapTarget,
    },
    /// Make this slot tile's part a plain module again (the tile menu).
    DissolveSlot(u32),
    /// A gesture on a sub-patch tile's mode rows in the inspector
    /// (sub-patches.md, The editor for modes).
    Mode(modes::Message),
    /// A message for the open module browser.
    Browser(browser::Message),
    /// A message for the open probe menu.
    ProbeMenu(probe_menu::Message),
    /// Add a scope or a meter fed by an output, placed beside `world`
    /// (`docs/design/panels.md`, Add scope and Add meter). The probe menu
    /// and the control channel send it.
    AddProbe {
        /// What to add.
        probe: probe_menu::Probe,
        /// The output that feeds it.
        output: kudelma_canvas::PortRef,
        /// Where the menu was opened, in world units.
        world: Point,
    },
    HoldNote,
    /// Silence everything and clear stuck notes (`docs/design/panic.md`).
    Panic,
    /// Look for MIDI inputs plugged in or out (`docs/design/device-changes.md`).
    MidiPoll,
    /// Look for audio device loss, silent stalls, and reconnects (`docs/design/device-changes.md`).
    AudioPoll,
    /// Audio input counters or stream health changed.
    InputAudio(input_watch::Event),
    /// A file command, or the window asking to close (`docs/design/files.md`).
    File(FileAction),
    Measure(bool),
    /// The --bench-seconds run is over.
    BenchDone,
    /// A command from the control channel.
    Control(control::Call),
    /// The window is open: start the watcher threads (`watching.rs`) and
    /// the timers (`timers.rs`). The bridge sends it once, as it starts.
    StartWatching,
    /// A watched engine drained the queue after staging a graph edit.
    RetryCommit(u64),
    /// A frame was drawn during a drag on a step grid: the newest pattern
    /// goes to the engine (`grid_edits.rs`).
    SendGrid,
    /// Follows a control command's UI messages in the queue: they have run,
    /// so its answer can be read (`control/run.rs`).
    ControlReply,
    /// A frame shown while control commands wait to be drawn, or sample
    /// it. An after-draw message, so it carries the time of the turn that
    /// asked for it, a frame before, not the `cx.now()` of the turn it
    /// arrives in: each step between them is still a frame, as `sample`
    /// counts, and a test sends them with its own clock (#328), which
    /// `cx.now()` would replace with the wall clock.
    ControlFrame(Instant),
    /// The window was searched for a `locate` command.
    Located {
        call: control::Call,
        target: String,
        /// Boxed, as it holds the places of every view of the patch.
        found: Box<control::Found>,
        then: control::AfterSearch,
    },
    /// The window was captured for a `screenshot` command: save it, all
    /// of it or the part inside `area`, and answer.
    Captured {
        call: control::Call,
        path: std::path::PathBuf,
        area: Option<kudelma_ui_core::Rect>,
        image: Result<kudelma_ui::effect::Image, kudelma_ui::effect::NoGpu>,
    },
    Animate(bool),
    /// A frame while `--measure` runs, a deadline at display rate
    /// (`timers.rs`). It carries the time it was due, not the turn's
    /// `cx.now()`, so a test can step the frame meter by its own clock.
    Frame(Instant),
    /// A slow tick while a recording runs, to notice a write error.
    Tick,
    /// The audio watcher saw a change to show, or stalled callbacks.
    Audio(audio_watch::Event),
    /// A frame while live modulated values are on screen.
    LiveFrame,
    /// New brightness for lights on screen, and, while motion is reduced,
    /// each face's range over the last second.
    Lights(lights::Sent),
    /// New levels for meter probes.
    Meters(Vec<(ProbeId, live::Level)>),
    /// What the telemetry thread found that changed on screen: meter levels
    /// and scope traces.
    Telemetry(monitor::Update),
    /// MIDI learn, and the rows of a parameter's MIDI mapping.
    Learn(learn::Message),
    /// A control in the inspector, or a command that sets a parameter.
    Inspector(inspector::Message),
    /// A change to a modulation assignment.
    Modulation(modulation::Message),
    /// Time to check whether a recovery copy is due.
    Autosave,
    /// Time to check whether a ghost mark has run out.
    MidiGhosts,
    /// Time to say the live choices of icons view's icons.
    ChoiceWords,
    /// A MIDI control change arrived.
    Midi,
    /// A key: the undo and redo shortcuts, and Escape in learn mode. Ignored
    /// while the module browser is open.
    Key(kudelma_ui_core::KeyEvent),
    /// Take back the last step (`docs/design/undo.md`).
    Undo,
    /// Replay the step undo took back.
    Redo,
    /// The part with focus, or none, as the runtime says (`runtime_app.rs`).
    /// Every answer is sent, changed or not, as the window's word on focus
    /// after a press: a press elsewhere ends a draft whose field never had
    /// focus, which a change alone would miss.
    FocusMoved(Option<kudelma_ui_core::UiId>),
    /// A runtime text field's paste could not read the clipboard: said in
    /// the status line, never shown as an empty clipboard (ui-layer.md,
    /// section 8, rule 2).
    FieldPasteRefused,
    /// The window's graphics stopped, could not restart, or are back
    /// (ui-layer.md, section 2, rule 12): said in the status line, kept
    /// until a new device draws.
    Graphics(kudelma_ui::Graphics),
    /// A runtime text field's copy or cut could not write the clipboard:
    /// said in the status line, and a cut kept its text.
    FieldCopyRefused,
    /// The clipboard answered a copy or cut of the patch's tiles: a cut
    /// deletes only now, and only if it took the text (`clipboard_write.rs`).
    ClipboardWritten {
        request: clipboard_write::WriteRequest,
        written: kudelma_ui::ClipboardWritten,
    },
    /// Moves the runtime's focus to a toolbar button, or with `None` out of
    /// the toolbar and back to the canvas: the toolbar's arrow keys and
    /// Escape (ui-layer.md, section 6, rule 7). Posted for a turn of its
    /// own, after every other message the same key sent.
    ToolbarFocus(Option<kudelma_ui_core::UiId>),
    /// Tab or Shift+Tab on an item of the probe menu or Recent: the menu
    /// closes, and the focus moves on from what opened it (the WAI-ARIA
    /// menu pattern; row 3b).
    MenuTab {
        back: bool,
    },
    /// A focus effect named this part of the canvas (a control, a piece of
    /// one, or a port): it is focused as a screen reader's Focus on its
    /// node focuses it (`canvas::CanvasElement::focus_inner`; ui-layer.md,
    /// section 9, rule 6).
    FocusCanvasPart(kudelma_ui_core::UiId),
    /// What kind of input just moved the focus or the selection: a key
    /// (or a screen reader), or the pointer. See `App::focus_by_key`.
    InputKind {
        /// True for a key or a screen reader, false for a pointer press.
        key: bool,
    },
    /// Up, Down, Home, or End in the cable picker's list, which takes
    /// them before its scroll: the highlight and the focus move to item
    /// `to` (row 3d).
    MenuMove {
        to: usize,
    },
    /// One step of the runtime's focus, after a menu closed and gave back
    /// the focus it opened over (row 3b).
    FocusStep {
        back: bool,
    },
    /// The window lost the keys: the canvas lets go of what it holds on
    /// its next sync (`canvas.rs`).
    WindowUnfocused,
    /// A press outside the canvas, outside the Panel pane, or outside both:
    /// each lets go of the keys on its next sync, so a digit never opens a
    /// field on a control the player has left (`canvas.rs`).
    PressedOutside {
        /// It landed outside the canvas.
        canvas: bool,
        /// It landed outside the Panel pane, while that is open.
        pane: bool,
    },
    /// A shortcut key nothing took while the focus was outside the canvas:
    /// the canvas hears it on its next sync, so Cmd+V pastes and Cmd+0 and
    /// Cmd+A work there (`canvas.rs`).
    CanvasKey(kudelma_ui_core::KeyEvent),
    /// Tab reached patch info's fields from one of the runtime's stops: the
    /// last field takes focus, or the first when not `backwards`
    /// (ui-layer.md, section 6, rule 3, from row 2).
    EnterFields {
        backwards: bool,
    },
    /// An inspector slider was let go.
    SliderReleased,
    /// A change in the session-only modulation matrix.
    Matrix(MatrixEvent),
    /// A message for the Preferences window (`docs/design/preferences.md`).
    Preferences(settings::Message),
    /// Focuses a row of the patch outline.
    OutlineRow(kudelma_ui_core::UiId),
    /// Takes one of the offered cable jumps.
    JumpChoice(usize),
    /// One of the tree keys on the Outline's list, which took it first
    /// (plan 3.2, row 4e): `command` while Command or Ctrl is held.
    OutlineKey {
        key: kudelma_ui_core::Key,
        command: bool,
    },
    /// A pointer press outside the cable jump list.
    DismissJump,
    /// An edit in patch info (`docs/design/patch-metadata.md`).
    PatchInfo(patch_info::Message),
    /// A message for the open licence chooser.
    Licence(licence_chooser::Message),
    /// A message for the open patches browser.
    Patches(patches::Message),
    /// Icons view's map, built as background work for request `request`
    /// (`canvas/icons.rs`).
    IconMap {
        request: u64,
        map: Box<kudelma_canvas::IconMap>,
    },
    /// An answer or a key for the open question (`docs/design/files.md`).
    Question(question::Message),
    /// File › Open recent.
    OpenRecent,
    /// A message for the toolbar's File and View menus.
    BarMenu(toolbar::menu::Message),
    /// A message for the open recent list.
    Recent(recent::Message),
    /// A file was dropped on the window. The window sends one per file.
    FileDropped(PathBuf),
    /// The moment for collecting a drop is over.
    DropsDone,
    /// A face's reading in the status line is due to go.
    ReadingDone,
    /// The clipboard was read for a paste at a world point, not yet snapped
    /// (`docs/design/clipboard.md`).
    /// `generation` is the engine's when the read began: a result that
    /// arrives after another patch opened is dropped.
    Pasted {
        world: Point,
        text: kudelma_ui::ClipboardText,
        generation: u64,
    },
    /// The accessibility tree for screen readers (`a11y.rs`).
    A11y(a11y::Event),
    /// A native dialog's answer, for what waits on it (`dialogs.rs`).
    Dialog(dialogs::DialogAnswer),
    /// Audio in data slots (`audio_data.rs`).
    AudioData(audio_data::Message),
    /// A tuning slot: import a Scala file, or clear it (`tuning_import.rs`).
    Tuning(tuning_import::Message),
    /// Ask the crash recovery question, once the window is open.
    AskRecovery,
    /// This check of whole audio files ended (`whole_audio.rs`).
    AudioChecked(u64),
    /// A look at audio files ended, and what it found.
    AudioLooked(u64, kudelma_host_desktop::audio_file::Looks),
    /// What waits for a check has waited long enough.
    AudioCheckLimit(u64),
    /// This round of work on the audio of a save ended (`saving.rs`).
    AudioMade(u64, saving::Made),
    /// Quit has waited long enough for work that it stopped.
    QuitLimit,
}

/// The Transport's tempo parameter.
pub(crate) const TRANSPORT_TEMPO: kudelma_core::ParamKey = param!(transport::TRANSPORT, "tempo");
/// The Transport's run parameter.
pub(crate) const TRANSPORT_RUN: kudelma_core::ParamKey = param!(transport::TRANSPORT, "run");
/// The Transport parameters that MIDI clock owns while the patch follows
/// it: the tempo, run, and reset (clock.md).
pub(crate) const MIDI_CLOCK_OWNS: [kudelma_core::ParamKey; 3] =
    [TRANSPORT_TEMPO, TRANSPORT_RUN, param!(transport::TRANSPORT, "reset")];

/// The Transport module and the index of its `run` parameter, if the patch
/// has one.
fn transport_run(controller: &Controller) -> Option<(ModuleId, usize)> {
    let id = controller.transport_module()?;
    let index = controller.param(id, TRANSPORT_RUN).ok()?;
    Some((id, index))
}

/// True when a cable drives the Transport's `run` input.
fn run_is_driven(controller: &Controller) -> bool {
    controller.transport_module().is_some_and(|module| {
        controller
            .graph()
            .cables()
            .any(|(_, to)| to == InputRef { module, port: 0 })
    })
}

/// Whether the engine's transport runs, as the Transport module last said
/// (its `running` display value). `None` without a Transport.
fn transport_running(controller: &Controller) -> Option<bool> {
    let id = controller.transport_module()?;
    let index = controller
        .display_slot(id, display!(transport::TRANSPORT, "running"))
        .ok()?;
    Some(controller.display(id, index)? >= 0.5)
}

impl Message {
    /// The view whose text field sent this message, for a message only a
    /// focused text field sends (its typing, or Enter in it): the main
    /// view's inspector and patch info (`InputOwner::Canvas`), Preferences,
    /// Your patches, the module browser, or the licence chooser. `None` for
    /// every other message.
    ///
    /// A text field keeps its focus when an overlay opens over it without a
    /// left press (a right-click that opens the probe menu, a screen
    /// reader's Click on Choose), and typing then reached it: Enter even
    /// committed a value into the patch under the probe menu (found
    /// 2026-11-20). [`App::apply_at`] drops such a message unless its view
    /// owns the input, so a covered field changes nothing. An open overlay
    /// also takes the focus, so this check is the second guard.
    ///
    /// Each view's own messages are matched in full, so a field message
    /// added there must choose a side.
    fn field_view(&self) -> Option<input_owner::InputOwner> {
        use input_owner::InputOwner;
        let from = |field: bool, view: InputOwner| field.then_some(view);
        match self {
            Self::Inspector(message) => {
                use inspector::Message as M;
                let field = match message {
                    M::ValueText { .. }
                    | M::ValueOpen { .. }
                    | M::ValueSubmit { .. }
                    | M::DepthOpen { .. }
                    | M::DepthText { .. }
                    | M::DepthSubmit { .. }
                    | M::UnknownLabelDraft { .. }
                    | M::UnknownLabelApply { .. }
                    | M::TextDraft { .. }
                    | M::TextApply { .. }
                    | M::SubPatchNameDraft { .. }
                    | M::SubPatchNameApply { .. } => true,
                    M::Param { .. }
                    | M::ParamValue { .. }
                    | M::ValueDraftClear
                    | M::Choice { .. }
                    | M::SetToNow { .. }
                    | M::Range { .. }
                    | M::FullRange { .. }
                    | M::Slid { .. }
                    | M::DepthSlid { .. }
                    | M::SpreadSlid { .. }
                    | M::SelectModule(_)
                    | M::DropRow(_)
                    | M::Expose { .. }
                    | M::ExposeDisplay { .. }
                    | M::Unexpose { .. }
                    | M::WidgetExposure { .. } => false,
                };
                from(field, InputOwner::Canvas)
            }
            Self::PatchInfo(message) => {
                use patch_info::Message as M;
                let field = match message {
                    // A key on a focused part of patch info, as a field's typing is.
                    M::Authors(_)
                    | M::PartAuthors(..)
                    | M::CreditText(..)
                    | M::CreditSubmit(_)
                    | M::TagDraft(_)
                    | M::TagSubmit
                    | M::FocusTag(_)
                    | M::Leave => true,
                    M::AddCredit | M::RemoveCredit(_) | M::RemoveTag(_) | M::ChooseLicence => false,
                };
                from(field, InputOwner::Canvas)
            }
            Self::Preferences(message) => {
                use settings::Message as M;
                let field = match message {
                    M::Author(_) | M::SaveAuthor => true,
                    M::ClockSource(_)
                    | M::SendClock(..)
                    | M::Open
                    | M::Close
                    | M::Refresh
                    | M::Safety(_)
                    | M::Activity(_)
                    | M::Map(_)
                    | M::ReducedMotion(_)
                    | M::Audio(_)
                    | M::Input(_)
                    | M::Midi(..)
                    | M::PanicLearn
                    | M::PanicClear
                    | M::ChooseLicence => false,
                };
                from(field, InputOwner::Preferences)
            }
            Self::Patches(message) => {
                use patches::Message as M;
                let field = match message {
                    M::Search(_) | M::Author(_) | M::Tag(_) | M::Submit => true,
                    M::Found { .. }
                    | M::Licence(..)
                    | M::Hover(_)
                    | M::Pick(_)
                    | M::Step(_)
                    | M::Close
                    | M::FocusTag(_) => false,
                };
                from(field, InputOwner::Patches)
            }
            Self::Browser(message) => {
                use browser::Message as M;
                let field = match message {
                    M::Query(_) | M::Submit => true,
                    M::Hover(_)
                    | M::Pick(_)
                    | M::Menu { .. }
                    | M::InsertLinked(_)
                    | M::Library(_)
                    | M::CloseMenu
                    | M::Key(_)
                    | M::Close => false,
                };
                from(field, InputOwner::Browser)
            }
            Self::Licence(message) => {
                use licence_chooser::Message as M;
                let field = match message {
                    M::OtherText(_) | M::Use => true,
                    M::Answer(_) | M::Commercial(_) | M::Clear | M::Cancel => false,
                };
                from(field, InputOwner::Chooser)
            }
            // No other message comes from a view's text field.
            _ => None,
        }
    }

    /// True for what still runs while a question is open: the question
    /// itself, and everything that keeps the music going and the screen
    /// honest. A hardware knob keeps working, and a stray click or key does
    /// not reach the patch (files.md, Asking before losing work).
    ///
    /// No wildcard, on purpose: a new message must choose a side.
    fn allowed_during_question(&self) -> bool {
        match self {
            // A screen reader action becomes ordinary messages, each checked on
            // its own, so a Click on one of the question's answers is heard and
            // one on anything below it waits, as a press would.
            Self::A11y(_) | Self::Question(_)
            | Self::Panic
            | Self::MidiPoll
            | Self::AudioPoll
            | Self::InputAudio(_)
            | Self::BenchDone
            | Self::Control(_)
            | Self::ControlReply
            | Self::StartWatching
            | Self::RetryCommit(_)
            // It sends what a drag already changed, and the drag's end
            // lands as the question opens.
            | Self::SendGrid
            | Self::WindowRescaled
            | Self::SystemMotion
            | Self::SystemContrast
            // Icons view's map: what the screen shows.
            | Self::IconMap { .. }
            | Self::ToolbarMeasured(_)
            // It only says a refused paste in the status line.
            | Self::FieldPasteRefused
            | Self::FieldCopyRefused
            // What the window's graphics did must be said whatever is open.
            | Self::Graphics(_)
            // A copy or cut asked for before the question: what it was
            // asked for is already decided, as a dialog's answer is, and a
            // refusal must never pass silently.
            | Self::ClipboardWritten { .. }
            | Self::ControlFrame(_)
            | Self::Located { .. }
            | Self::Captured { .. }
            | Self::Frame(_)
            | Self::Tick
            | Self::Audio(_)
            | Self::LiveFrame
            | Self::ChoiceWords
            | Self::Lights(_)
            | Self::Meters(_)
            | Self::Telemetry(_)
            | Self::Autosave
            | Self::Midi
            // Where focus went: the window has already moved it.
            | Self::FocusMoved(_)
            // A native dialog's answer: what it was asked for is already
            // decided, as a question's answer is.
            | Self::Dialog(_)
            // Audio that arrives was asked for already.
            | Self::AudioData(audio_data::Message::Arrived(_))
            | Self::AudioData(audio_data::Message::BuildDue)
            | Self::AskRecovery
            // What waits for a check was asked for already.
            | Self::AudioChecked(_)
            | Self::AudioLooked(..)
            | Self::AudioCheckLimit(_)
            // And so was a save, and a Quit.
            | Self::AudioMade(..)
            | Self::QuitLimit
            // These say they were ignored, so they must arrive.
            | Self::FileDropped(_)
            | Self::DropsDone
            | Self::ReadingDone => true,
            // The canvas ends what it was doing when it loses input. Those
            // must land, or a button stays held behind the question.
            // A row's drag ends as the question opens; its cancel is heard,
            // as a tile's is.
            Self::RowDrag(_, phase, _) => matches!(phase, kudelma_ui::DragPhase::Cancel { .. }),
            Self::Canvas(event) | Self::Pane(event) | Self::Larger(event) => matches!(
                event,
                CanvasEvent::ButtonReleased { .. }
                    | CanvasEvent::KeyUp { .. }
                    | CanvasEvent::GestureEnd
                    | CanvasEvent::GridRelease { .. }
                    | CanvasEvent::GridCancel { .. }
                    | CanvasEvent::EditGroupEnd
                    | CanvasEvent::AssignCancel
                    | CanvasEvent::ExposeCancel { .. }
            ),
            // A close asks over the browser, and Cancel returns to it: rows
            // read meanwhile must not go missing.
            Self::Patches(message) => matches!(message, patches::Message::Found { .. }),
            Self::Key(_)
            | Self::AudioData(audio_data::Message::Choose { .. })
            | Self::AudioData(audio_data::Message::Table { .. })
            | Self::AudioData(audio_data::Message::FrameLength { .. })
            | Self::Tuning(_)
            | Self::MidiGhosts
            | Self::OpenBrowser
            | Self::CablePort { .. }
            | Self::ShowHelp
            | Self::ShowShortcuts
            | Self::ShowModuleHelp(_)
            | Self::ResetClip(_)
            | Self::GridReset { .. }
            | Self::GridRemoveStep { .. }
            | Self::GridSetValue { .. }
            | Self::CrossingMenu { .. }
            | Self::ResetCounts(_)
            | Self::CloseHelp
            | Self::CloseLarger
            | Self::OpenLarger { .. }
            | Self::LargerWidget
            | Self::LargerLane(_)
            | Self::HelpExample
            | Self::HelpLink(_)
            | Self::CloseTileMenu
            | Self::OpenLevel(_)
            | Self::OpenTile(_)
            | Self::MakeSubPatch(_)
            | Self::DissolveSubPatch(_)
            | Self::SaveToLibrary(_)
            | Self::SaveSelectionToLibrary(_)
            | Self::Unlink(_)
            | Self::MakeSlot { .. }
            | Self::SwapSlot { .. }
            | Self::DissolveSlot(_)
            | Self::Mode(_)
            | Self::Browser(_)
            | Self::ProbeMenu(_)
            | Self::AddProbe { .. }
            | Self::HoldNote
            | Self::File(_)
            | Self::Measure(_)
            | Self::Animate(_)
            | Self::Learn(_)
            | Self::Inspector(_)
            | Self::Modulation(_)
            | Self::Undo
            | Self::Redo
            | Self::WindowUnfocused
            | Self::PressedOutside { .. }
            | Self::TogglePane
            | Self::ToggleSidebar
            | Self::EnterPane { .. }
            | Self::LeavePane
            | Self::PaneMenu(_)
            | Self::PanelEdit(_)
            | Self::CanvasKey(_)
            | Self::EnterFields { .. }
            | Self::ToolbarFocus(_)
            | Self::MenuTab { .. }
            | Self::MenuMove { .. }
            | Self::FocusStep { .. }
            | Self::FocusCanvasPart(_)
            | Self::InputKind { .. }
            | Self::SliderReleased
            | Self::Matrix(_)
            | Self::Preferences(_)
            | Self::OutlineRow(_)
            | Self::JumpChoice(_)
            | Self::OutlineKey { .. }
            | Self::DismissJump
            | Self::PatchInfo(_)
            | Self::Licence(_)
            | Self::OpenRecent
            | Self::BarMenu(_)
            | Self::Recent(_)
            | Self::DismissError(_) => false,
            // A refused read says so even under a question, since a read
            // that began before the question opened can end during it, and
            // a refusal must never pass silently; it changes no patch. A read
            // with text waits out the question, as other edits do.
            Self::Pasted { text, .. } => *text == kudelma_ui::ClipboardText::Refused,
        }
    }
}

/// What the player asks of the patch file. Each can ask about unsaved
/// changes first (`docs/design/files.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileAction {
    /// Start an empty patch.
    New,
    /// Pick a patch file and open it.
    Open,
    /// Save to the current file, or ask for one.
    Save,
    /// Ask for a file and save to it.
    SaveAs,
    /// Open your patches browser (`docs/design/patch-metadata.md`).
    Browse,
    /// Save the sub-patch whose inside the canvas shows to the library
    /// (`docs/design/sub-patches.md`, Library).
    SaveToLibrary,
    /// The window asked to close: quit, unless the player keeps the patch.
    Close,
}

struct App {
    /// The open patch. New and Open replace it whole.
    session: session::PatchSession,
    /// The recovery folder and the examples folder, for the whole run.
    run_files: document::RunFiles,
    /// The last copy's audio, which a paste gets back, also in another patch.
    copied: clipboard::Copied,
    /// The checks of whole audio files, and what waits for one.
    checks: whole_audio::Checks,
    /// The warnings of the start, for a patch that opens after its check: they are
    /// said beside it.
    start_notes: Option<(PathBuf, String)>,
    /// Saves that wait for their audio files (`saving.rs`).
    saves: saving::Saves,
    /// Which tab the right panel shows. It stays when the patch changes.
    right_tab: RightTab,
    /// The part with keyboard focus, as `FocusMoved` last said. While a text
    /// field has it, the canvas leaves the keys to it. A copy for what reads
    /// focus outside `update` (the view, the input rows, the accessibility
    /// tree); `update` checks it equals `cx.focused()`. A part inside the
    /// canvas is kept as the canvas itself (`canvas::focus_stop`).
    focus: Option<kudelma_ui_core::UiId>,
    /// How many updates have run: the canvas syncs with the app after each
    /// (`canvas.rs`).
    pub(crate) updates: u64,
    /// How many times the window lost the keys: the canvas lets go of what
    /// it holds on its next sync (`canvas.rs`).
    pub(crate) unfocused: u64,
    /// How many presses landed outside each view of the patch: it lets go
    /// of the keys on its next sync (`canvas.rs`).
    pub(crate) pressed_outside: canvas::PressedOutside,
    /// True while the Panel pane is open. It outlives the patch.
    pub(crate) pane_open: bool,
    /// True while the sidebar, the right column, is open
    /// (`sidebar.rs`). It outlives the patch.
    pub(crate) sidebar_open: bool,
    /// The kind of input that last moved the focus or the selection: true
    /// for a key the canvas took, Tab onto a tile, or a screen reader's
    /// Focus or Click, and false after any pointer press in the window. A
    /// selected tile shows the focus ring only while it is true, as
    /// `:focus-visible` works (visual-system.md, Selection and focus, When
    /// each shows).
    pub(crate) focus_by_key: bool,
    /// A key took the focus off a stop outside the canvas, leaving nothing
    /// focused: Escape out of the outline or an inspector field. The canvas
    /// takes the keys a turn later, and that focus came by the keys too.
    pub(crate) focus_left_by_key: bool,
    /// The shortcut keys the canvas hears on its next sync (`canvas.rs`).
    pub(crate) canvas_keys: crate::canvas::CanvasKeys,
    /// Every message `update` got, for the `Ui` harness, whose tests read
    /// what ran. `None` in the app, so nothing is copied.
    #[cfg(any(test, feature = "test-ui"))]
    pub(crate) message_log: Option<Vec<Message>>,
    /// A test's switch: the timers run once the window opens, but no
    /// watcher thread starts, so the test hands in every reading itself,
    /// at the harness's time, and nothing arrives on a thread's own clock.
    #[cfg(test)]
    pub(crate) no_watcher_threads: bool,
    /// The `kudelma-ui` panels a test adds to the window.
    #[cfg(any(test, feature = "test-ui"))]
    pub(crate) test_panels: Option<crate::test_panels::TestPanels>,
    /// Counts the engines built. Background watchers restart when it changes.
    generation: u64,
    /// The `test.` modules are loaded (`--test-modules`).
    test_modules: bool,
    /// Set when the app should exit after this update.
    quit: bool,
    /// What belongs to the machine: preferences, devices, MIDI inputs.
    rig: settings::Rig,
    /// The status line, the stats bar's warnings, and problems reported once.
    alerts: alerts::Alerts,
    /// Every registered module, for the browser.
    modules: Vec<&'static ModuleDescriptor>,
    /// The library folder's items, read once when a session starts, when
    /// the browser reads the folder, after Save to library, and when the
    /// folder preference changes, so a slot's Swap list never reads the
    /// disk while the screen draws (sub-patches.md, Slots).
    library: Vec<browser::LibraryItem>,
    /// What is open over the canvas.
    overlays: overlays::Overlays,
    /// Files of a drop being collected, for a moment after the first.
    drops: Vec<PathBuf>,
    /// Counts openings of the patches browser, so files read for an
    /// earlier one are dropped.
    patches_open: u64,
    /// Changed by the toolbar button; the canvas then opens the browser at
    /// its centre.
    browser_key: u64,
    frame_key: u64,
    meter: bench::FrameMeter,
    /// The stdout report, when started with --bench, --measure, or
    /// --measure-idle.
    reporter: Option<bench::Reporter>,
    /// The control channel's listeners. While there are any, errors go to
    /// the status bar and the reply, not to a dialog.
    control: Vec<control::Listener>,
    /// Commands waiting for the window to draw their change.
    control_pending: Vec<control::Pending>,
    /// The control channel's pointer and its events on their way to the
    /// view (`pointer.rs`).
    pointer: pointer::Pointer,
    measuring: bool,
    animating: bool,
    /// The status bar shows the developer tools: `--dev`, or a measuring
    /// flag (visual-system.md, Status bar).
    dev_tools: bool,
    /// How the canvas starts, for a still image of the window
    /// (`--screenshot-window`). `None` in the app.
    still: Option<kudelma_canvas::Still>,
    /// Whether motion was reduced at the last update, so a change of the
    /// resolved setting refreshes what follows it once.
    motion_seen: Option<bool>,
    /// The view a framing uses in place of fitting the patch: a measured
    /// run's zoom and centre (`--measure`, with `--zoom` and `--center`), or
    /// the module view's tile (`--module`), which a new patch clears. `None`
    /// in the app.
    opening: Option<kudelma_canvas::Opening>,
    /// A shortcut on the patch waiting for the check that no text field
    /// has focus (`shortcut.rs`).
    pending_shortcut: Option<shortcut::Shortcut>,
    /// The accessibility tree's node IDs and whether a screen reader
    /// listens. It belongs to the window, so it stays when the patch changes.
    a11y: a11y::Access,
    /// The effects this update returns, from code deep in a call chain
    /// (`App::effect`). Empty between updates.
    effects: kudelma_ui::Effects<Message>,
    /// Messages for the next turn, each its own update, in order
    /// (`App::post`). Returned at the end of `update` as one next-turn
    /// effect (`Effects::next_turn`).
    posted: Vec<Message>,
    /// Where the app reads the time: the system clock, or the test
    /// harness's stepped clock (`clock.rs`, #868).
    clock: clock::Clock,
    /// What the window showed when the current update began
    /// (`window_now.rs`).
    pub(crate) window_now: window_now::WindowNow,
    /// Control commands whose UI messages are on their way (`control/run.rs`).
    control_replies: control::Replies,
    /// True once the window is open and watchers and timers may run
    /// (`watching.rs`, `timers.rs`).
    watching: bool,
    /// When each timer is next due (`timers.rs`).
    timers: timers::Timers,
    /// True while a `ControlFrame` waits for a frame to be shown, so a
    /// waiting command asks for one at a time.
    control_frame_asked: bool,
    /// The window's scale factor as last read from an update's context, for
    /// drawn display sizes and accessibility bounds in physical pixels.
    window_scale: f32,
    /// The least width the toolbar's widest set needs, measured once with
    /// the window's typesetter on the first layout (`ToolbarMeasured`).
    /// The window's minimum width is the larger of it and the token floor.
    toolbar_width: Option<f32>,
    /// The watcher threads that outlive a patch (`watching.rs`).
    watchers: watching::AppWatchers,
    /// What waits for a native dialog's answer (`dialogs.rs`). It belongs
    /// to the window: a dialog's answer can open another patch.
    waiting: Option<dialogs::Pending>,
    /// A crash copy found at start, until the window is open to offer it.
    recovery_offer: Option<dialogs::RecoveryOffer>,
}

/// Where a patch comes from.
enum Source<'a> {
    Empty,
    Generated(layout::Generate),
    File(&'a Path),
    /// A recovery copy (`docs/design/autosave.md`).
    Recovered(Box<Patch>),
    /// One module alone (`--module`).
    Module(&'a module_view::Options),
}

/// An engine and the patch loaded into it, before audio is attached.
struct Loaded {
    controller: Controller,
    /// The sub-patch hierarchy read with the patch (ADR-0039).
    hierarchy: kudelma_patch::Hierarchy,
    engine: kudelma_core::Engine,
    midi: kudelma_core::MidiSender,
    telemetry: kudelma_core::Telemetry,
    positions: BTreeMap<u32, (f32, f32)>,
    /// Original and displayed placeholder positions for lossless saving.
    unknown_positions: session::UnknownPositions,
    /// Tile dimensions carried with the patch between sessions.
    sizes: BTreeMap<u32, (u8, u8)>,
    /// The patch's name and metadata (patch-metadata.md).
    info: kudelma_patch::Metadata,
    /// True for a new, empty patch, which takes the user's defaults.
    fresh: bool,
    file: Option<PathBuf>,
    stamp: Option<recovery::Stamp>,
    /// What loaded differently from the file, such as a saved control
    /// range that was not kept (control-ranges.md, rule 7).
    notes: Vec<kudelma_patch::LoadWarning>,
    /// The audio files the patch file names.
    audio_store: kudelma_host_desktop::audio_folder::AudioStore,
}

impl App {
    /// Each tile's layout as the file writes it, by flat id.
    pub(crate) fn layout_fn(&self) -> impl Fn(u32) -> kudelma_patch::Layout + '_ {
        let session = &self.session;
        move |id: u32| {
            let shown = session.positions.get(&id);
            let position = match session.unknown_positions.get(&id) {
                // A placeholder nobody moved keeps the position from its
                // file, exactly (unknown-modules.md, rule 1).
                Some((original, initial)) if shown == Some(initial) => *original,
                _ => shown.map(|&(x, y)| (x.round(), y.round())),
            };
            kudelma_patch::Layout {
                position,
                size: session.sizes.get(&id).copied(),
            }
        }
    }

    /// The patch as it would be saved now.
    fn current_patch(&self) -> Patch {
        let session = &self.session;
        // Through the hierarchy, so the sub-patches are written as the file
        // holds them (ADR-0039, invariant 5).
        let mut patch = session
            .hierarchy
            .unflatten(session.controller.graph(), self.layout_fn());
        patch.metadata = session.document.info().clone();
        patch
    }

    /// Writes or deletes the recovery copy when one is due
    /// (`docs/design/autosave.md`). Runs on a timer and after save, open,
    /// and new.
    fn autosave(&mut self, now: Instant) {
        if !self.run_files.autosave_on() {
            return;
        }
        let current = self.current_patch();
        let session = &mut self.session;
        let history = &mut session.edits.history;
        let store = &session.audio.store;
        let reports = self
            .run_files
            .autosave(&mut session.document, now, current, history, store);
        for report in reports {
            self.autosave_report(report);
        }
    }

    /// Tells the player what autosave reported. A failure stays on screen as
    /// a warning until autosave works again: the safety net is gone, but
    /// nothing else is wrong, so it never interrupts playing.
    pub(crate) fn autosave_report(&mut self, report: recovery::Report) {
        match report {
            recovery::Report::Failed(line) => self.alerts.warn_kept(alerts::Cause::Autosave, line),
            recovery::Report::Works => {
                self.alerts.clear(alerts::Cause::Autosave);
                self.alerts.say(recovery::AUTOSAVE_WORKS);
            }
            // After what a Save said at the same moment: that may be a warning.
            recovery::Report::Note(line) => self.alerts.warn_after(&line),
        }
    }

    fn title(&self) -> String {
        files::titled(&self.patch_name(), self.unsaved())
    }

    /// Applies the edits queued for the idle engine, and frees what it
    /// hands back, after every update. Without it, nothing would drain the
    /// command queue when no device plays, and edits would fail once it is
    /// full (#220). It renders no audio, so lights and meters stay still.
    fn drain_idle_engine(&mut self) {
        if let Some(engine) = self.session.engine.stream.idle_mut() {
            engine.apply_pending();
        }
        // What the engine handed back is freed here, after any message,
        // rather than on a timer that would wake an idle app (#90).
        self.session.controller.collect_garbage();
    }

    /// Follows a change of the resolved motion, from the system or from
    /// Preferences, or the first update with a system already set to
    /// reduce: it reaches the faces, the beat phase's probe, and both
    /// watcher threads at once. Each update calls it first, and a choice in
    /// Preferences calls it at once, so the beat probe needs no other
    /// message to arrive.
    pub(crate) fn follow_motion(&mut self) {
        let reduced = self.motion_reduced();
        if self.motion_seen != Some(reduced) {
            self.motion_seen = Some(reduced);
            // Reduced motion draws snapshots through the traces, so the
            // faces' newest pictures go.
            if reduced {
                self.session.face_traces = kudelma_canvas::ScopeTraces::new();
            }
            // The beat phase's probe exists only while motion is reduced and
            // a ring the transport drives is shown: sync it only when that
            // changes, so a commit comes only with a new probe.
            let wanted = reduced && self.a_driven_ring_is_shown();
            let has = self
                .session
                .engine
                .live
                .other_probe(kudelma_core::ProbeTarget::BeatPhase)
                .is_some();
            if wanted != has {
                self.sync_probes();
            }
            self.refresh_values();
        }
    }

    /// Runs the engine for `frames` frames on silent buffers, as an audio
    /// device would. For tests and `--frames`: the window never runs the
    /// idle engine. Runs in chunks, so a long run needs no long buffers;
    /// the engine gives the same output at any block size.
    fn process(&mut self, frames: usize) {
        const CHUNK: usize = 4096;
        let engine = self
            .session
            .engine
            .stream
            .idle_mut()
            .expect("an audio device plays the engine");
        let (mut left, mut right) = (vec![0.0; CHUNK], vec![0.0; CHUNK]);
        for (_, n) in kudelma_core::offline::blocks(frames, CHUNK) {
            engine.process(&mut left[..n], &mut right[..n]);
        }
        // What a tick would do after the engine ran.
        self.finish_due_fades();
    }

    /// Rebuilds the scene after the graph changed.
    fn refresh(&mut self) {
        self.refresh_scene();
        self.refresh_patch_map();
    }

    /// Rebuilds the scene and live values without rebuilding the navigation structure.
    fn refresh_scene(&mut self) {
        // A module added straight to the controller is a top-level module
        // the hierarchy must know (ADR-0039, invariant 1).
        self.session.hierarchy.adopt(self.session.controller.graph());
        self.session.hierarchy.refresh_surfaces(self.session.controller.graph());
        layout::auto_layout_levels(
            &self.session.controller,
            &self.session.hierarchy,
            &self.session.sizes,
            &mut self.session.positions,
        );
        self.session.scene = scene::build_with_clock(
            &self.session.controller,
            &self.session.hierarchy,
            &self.session.level,
            &self.session.positions,
            &self.session.sizes,
            self.rig.midi.following_clock.as_deref(),
        );
        self.session.mode_key = scene::mode_key(&self.session.controller);
        self.refresh_icons();
        self.refresh_pane();
        self.release_lost_holds();
        self.refresh_values();
        self.refresh_learn();
        self.session.matrix.reconcile(self.session.controller.graph());
    }

    /// Rebuilds the control, light, and meter values. Only changed values
    /// change what the canvas uploads.
    pub(crate) fn refresh_values(&mut self) {
        self.swap_icons();
        // A mode change shows or hides controls, which changes the panel
        // (ADR-0030). Rare: a mode click, never a knob turn.
        let mode_key = scene::mode_key(&self.session.controller);
        if mode_key != self.session.mode_key {
            self.session.scene = scene::build_with_clock(
                &self.session.controller,
                &self.session.hierarchy,
                &self.session.level,
                &self.session.positions,
                &self.session.sizes,
                self.rig.midi.following_clock.as_deref(),
            );
            self.session.mode_key = mode_key;
            // The other end of a cable names the port as its tile does.
            self.refresh_patch_map();
            self.refresh_pane();
        }
        let mut shown: scene::ShownValues = self
            .session
            .lights
            .iter()
            // A step grid's readings are its lanes' playing steps, and a
            // curve's its live position, which the overlay draws
            // (`data_widgets::fill_playing`, `fill_positions`). A light is
            // keyed by its owner, so the owner's panel says what it is.
            .filter(|((module, widget, read), _)| {
                let grid = self
                    .session
                    .controller
                    .graph()
                    .node(ModuleId(*module))
                    .and_then(|node| node.descriptor.panel.widgets.get(*widget))
                    .is_some_and(|w| !w.reads_display());
                *read == 0 && *widget != lights::TEXTS && !grid
            })
            .map(|(&(module, widget, _), &level)| ((module, widget), (level, 0.0, None)))
            .collect();
        let tiles = self.display_tiles();
        for (widget, target) in scene::meter_targets(&self.session.controller, &self.session.hierarchy, &tiles) {
            let level = self
                .session
                .engine
                .live
                .meter_probe(target)
                .and_then(|probe| self.session.meter_levels.get(&probe))
                .copied()
                .unwrap_or_default();
            shown.insert(widget, (level.rms, level.peak, level.right));
        }
        let dragging = self.session.gestures.depth_target();
        // The faces' ranges show only while motion is reduced; full motion
        // forgets them, so turning it on again starts a fresh second.
        let reduced = self.motion_reduced();
        if !reduced {
            self.session.face_ranges.clear();
            self.session.band_rings.clear();
            self.session.note_steps.clear();
            self.session.ring_steps = crate::faces::phase_ring::RingSteps::default();
        }
        self.drop_stale_count_resets();
        let mut readings = self.face_readings();
        readings.fired_runners = self.note_runner_fires(&readings.reads, reduced, self.clock.now());
        readings.slices = self.step_slices(self.clock.now());
        readings.stems = self.step_stems(self.clock.now());
        // The taps faces take an edit of the tempo at once and a ramp at
        // most every 100 ms, or 250 ms with motion reduced.
        let every = if reduced {
            crate::motion::STEP
        } else {
            crate::faces::FaceTempo::EVERY
        };
        let tempos = (
            scene::edited_tempo(&self.session.controller),
            scene::tempo_now(&self.session.controller),
        );
        readings.tempo = Some(self.session.face_tempo.step(tempos, self.clock.now(), every));
        readings.ramped_from = self.session.face_tempo.ramped_from();
        // With reduced motion a number line's dots step every 250 ms: the
        // samples are taken at the boundaries and held between. The counts
        // stay current, so a reset shows at once.
        if reduced {
            let now = self.clock.now();
            let boundary = self.session.line_step.open(now, crate::motion::STEP);
            // The rings step from the readings as they are now.
            readings.held_rings = self.step_rings(&readings, boundary, now);
            readings.held_notes = self.step_notes();
            if boundary {
                self.session.line_lasts = readings.lasts.clone();
            }
            readings.lasts = self.session.line_lasts.clone();
        }
        // A refresh may be the first call past a boundary, and it draws
        // every dot, so it takes the step for all of them.
        let mut source =
            self.session
                .held_positions
                .source(&self.session.controller, reduced, self.generation, self.clock.now());
        scene::update_panel_values_dragging(
            &mut self.session.values,
            &self.session.controller,
            &self.session.hierarchy,
            &shown,
            &scene::text_values(&self.session.lights),
            &self.session.clip_holds,
            dragging,
            reduced.then_some(&self.session.face_ranges),
            &readings,
            &mut source,
        );
        scene::set_ghosts(
            &mut self.session.values,
            &self.session.controller,
            &self.session.hierarchy,
            self.session.learn.ghosts().shown(),
        );
        self.fill_slot_meters();
        self.fill_crossing_meters();
        self.fill_keys();
        self.session.data_widgets.refresh(
            &self.session.controller,
            &self.session.hierarchy,
            self.session.grid.newest_any(),
            &self.session.lights,
        );
        self.refresh_sounding();
        self.refresh_live_curves();
        self.follow_larger_list();
        self.session.data_widgets.fill_pickers(
            &mut self.session.values,
            &self.session.controller,
            &self.session.hierarchy,
        );
        crate::data_widgets::fill_playing(
            &mut self.session.values,
            &self.session.controller,
            &self.session.hierarchy,
            &self.session.lights,
        );
        crate::data_widgets::fill_positions(
            &mut self.session.values,
            &self.session.controller,
            &self.session.hierarchy,
            &self.session.lights,
        );
        self.fill_chord_lists();
        self.refresh_measured_texts();
        // A scope's window or trigger may have changed.
        self.publish_watch();
    }

    /// Takes the latest dropout count for the stats bar warning. Runs on
    /// every tick and, in Measure mode, on every frame.
    fn update_dropouts(&mut self, now: Instant) {
        if let Some(stats) = self.session.engine.stream.stats() {
            let s = stats.snapshot();
            self.alerts.note_dropouts(s.overruns + s.stream_errors, now);
        }
        // A recording that stopped early (a full disk) is reported once.
        if let Some(error) = self
            .rig
            .output
            .recorder
            .as_ref()
            .and_then(kudelma_host_desktop::Recorder::error)
            && self.alerts.recording_stopped()
        {
            self.alerts
                .error(alerts::Cause::Other, format!("The recording stopped: {error}"));
            eprintln!("kudelma-app: {}", self.alerts.status());
        }
    }

    /// Every tile that can own a display: the modules, then the sub-patches.
    pub(crate) fn display_tiles(&self) -> Vec<u32> {
        let modules = self.session.controller.graph().nodes().map(|(id, _)| id.0);
        let instances = surface::instances(&self.session.hierarchy);
        modules.chain(instances.into_iter().map(|id| id.0)).collect()
    }

    /// The tiles that own the displays on screen: each tile a view
    /// reports, with a slot's current part for the slot (`part_tile`). It is
    /// worked out where it is used, because a swap changes a slot's part and
    /// the canvas, whose tiles stay the same, reports nothing.
    pub(crate) fn visible_owners(&self) -> Vec<u32> {
        let hierarchy = &self.session.hierarchy;
        let tiles = self.session.seen.displays();
        tiles.iter().map(|&tile| surface::part_tile(hierarchy, tile)).collect()
    }

    /// Puts each metering fader's level, after its gain, in its slot
    /// (module-faces.md, Levels). A strip that is not heard shows a dark
    /// slot, and one with no cable shows none.
    fn fill_slot_meters(&mut self) {
        let tiles = self.visible_owners();
        // A tile with a solo on says which, so a reader knows why the
        // others went quiet.
        for &tile in &tiles {
            let Some(node) = self.session.controller.graph().node(kudelma_core::ModuleId(tile)) else {
                continue;
            };
            if let Some(soloed) = kudelma_modules::mix::strip_map(node.descriptor).map(|map| map.soloed(&node.params)) {
                let line = scene::soloed_line(&soloed);
                self.session.values.set_spoken(tile, line);
            }
        }
        let mut strips = Vec::new();
        for slot in scene::slot_sources(&self.session.controller, &tiles) {
            strips.push((slot.widget, slot.source.is_none()));
            let level = slot
                .source
                .and_then(|output| self.session.engine.live.probe(output))
                .and_then(|probe| self.session.meter_levels.get(&probe))
                .copied()
                .unwrap_or_default();
            // A stereo source shows its louder side.
            let (rms, peak) = level.right.map_or((level.rms, level.peak), |(rms, peak)| {
                (level.rms.max(rms), level.peak.max(peak))
            });
            let Some(spec) = slot.level else {
                continue;
            };
            let (rms, _, db) = scene::slot_place(rms, slot.gain, spec);
            let (peak, over, _) = scene::slot_place(peak, slot.gain, spec);
            let meter = kudelma_canvas::SlotMeter {
                rms,
                peak,
                db,
                over,
                patched: slot.source.is_some(),
                heard: slot.heard,
            };
            let (tile, widget) = slot.widget;
            if let Some(value) = self.session.values.get(tile, widget)
                && value.slot_meter != Some(meter)
            {
                let next = kudelma_canvas::WidgetValue {
                    slot_meter: Some(meter),
                    ..value.clone()
                };
                self.session.values.set_live(tile, widget, next);
            }
        }
        // An unpatched strip keeps its controls, quietly: every control in
        // its column is under the veil (module-faces.md, The Levels face).
        for ((tile, widget), quiet) in strips {
            for index in scene::strip_column(&self.session.controller, tile, widget) {
                if let Some(value) = self.session.values.get(tile, index)
                    && value.quiet != quiet
                {
                    let next = kudelma_canvas::WidgetValue { quiet, ..value.clone() };
                    self.session.values.set(tile, index, next);
                }
            }
        }
    }

    /// The outputs of the meters and level histories on screen: each needs a
    /// meter probe.
    fn metered_outputs(&self) -> BTreeSet<OutputRef> {
        scene::meter_targets(
            &self.session.controller,
            &self.session.hierarchy,
            &self.visible_owners(),
        )
        .into_iter()
        .filter_map(|(_, target)| target.output())
        .chain(
            scene::history_outputs(&self.session.controller, &self.visible_owners())
                .into_iter()
                .map(|history| history.output),
        )
        .chain(scene::line_outputs(&self.session.controller, &self.visible_owners()))
        .chain(
            scene::slot_sources(&self.session.controller, &self.visible_owners())
                .into_iter()
                .filter_map(|slot| slot.source),
        )
        .chain(self.crossing_sources())
        .collect()
    }

    /// Brings the meter and scope probes in line with the graph and the
    /// displays on screen, and tells the telemetry thread what to read.
    /// Call it before a commit.
    fn sync_live(&mut self) {
        let graph = self.session.controller.graph();
        // A surface's widgets move as items come and go, so a clip light
        // follows its meter before the ones that are gone are forgotten, each
        // reading its light, and each trace its scope.
        let displays = surface::surface_displays(graph, &self.session.hierarchy);
        if let Some(moved) = self.session.clip_holds.follow(displays) {
            self.session.traces.follow(&moved);
            let moved = |(tile, widget, read): lights::Light| {
                let (tile, widget) = moved((tile, widget))?;
                Some((tile, widget, read))
            };
            self.session.lights = std::mem::take(&mut self.session.lights)
                .into_iter()
                .filter_map(|(light, value)| Some((moved(light)?, value)))
                .collect();
            self.session.shown_triggers = std::mem::take(&mut self.session.shown_triggers)
                .into_iter()
                .filter_map(moved)
                .collect();
        }
        self.session
            .clip_holds
            .retain(|module| graph.node(ModuleId(module)).is_some());
        self.darken_new_triggers();
        let wanted = self.metered_outputs();
        self.session.engine.live.sync(&mut self.session.controller, &wanted);
        self.sync_voice_watch();
        // What no output carries: an audio output module's level, while its
        // meter is on screen, and the transport's phases.
        let mut others: BTreeSet<_> = scene::meter_targets(
            &self.session.controller,
            &self.session.hierarchy,
            &self.visible_owners(),
        )
        .into_iter()
        .map(|(_, target)| target)
        .filter(|target| target.output().is_none())
        .collect();
        if scene::rings_read_the_bar(&self.session.controller, &self.visible_owners()) {
            others.insert(kudelma_core::ProbeTarget::BarPhase);
        }
        // The beat phase steps the rings the transport drives, only while
        // motion is reduced (module-faces.md, Reduced motion).
        if self.motion_reduced() && self.a_driven_ring_is_shown() {
            others.insert(kudelma_core::ProbeTarget::BeatPhase);
        }
        self.session
            .engine
            .live
            .sync_others(&mut self.session.controller, &others);
        let scopes: BTreeSet<OutputRef> = scene::scope_outputs(
            &self.session.controller,
            &self.session.hierarchy,
            &self.visible_owners(),
        )
        .into_iter()
        .map(|scope| scope.output)
        .chain(
            scene::spectrum_outputs(&self.session.controller, &self.visible_owners())
                .into_iter()
                .map(|spectrum| spectrum.output),
        )
        .chain(self.time_trace_outputs())
        .collect();
        self.session
            .engine
            .live
            .sync_scopes(&mut self.session.controller, &scopes);
        let waves = wave_capture::wave_sources(&self.session.controller, &self.visible_owners());
        self.keep_wave_captures(&waves);
        let pairs: Vec<_> = scene::xy_outputs(&self.session.controller, &self.visible_owners())
            .into_iter()
            .map(|scope| scope.source)
            .chain(waves.iter().map(|wave| wave.source))
            .collect();
        self.session
            .engine
            .live
            .sync_pairs(&mut self.session.controller, &pairs);
        self.publish_watch();
    }

    /// Tells the telemetry thread which meters and scopes are drawn, how
    /// each scope triggers, and the size it is drawn at. Runs after probes
    /// or scope parameters change, after a camera change, a new window
    /// scale, and a scene change such as a tile resize (through
    /// `refresh_values`). An equal list wakes nothing.
    fn publish_watch(&mut self) {
        let meters = self
            .metered_outputs()
            .into_iter()
            .filter_map(|output| self.session.engine.live.probe(output))
            .chain(self.session.engine.live.other_probes())
            .collect();
        let rate = self.session.engine.monitor.sample_rate();
        let mut scopes = std::collections::HashMap::<ProbeId, monitor::ScopeWant>::new();
        for scope in scene::scope_outputs(
            &self.session.controller,
            &self.session.hierarchy,
            &self.visible_owners(),
        ) {
            let Some(probe) = self.session.engine.live.scope_probe(scope.output) else {
                continue;
            };
            let drawn = self.scope_drawn_size(scope.widget);
            scopes
                .entry(probe)
                // Two scopes on one probe share a want: each side the
                // larger, so neither lags by more than half a pixel.
                .and_modify(|want| want.drawn = want.drawn.zip(drawn).map(|(a, b)| a.max(b)))
                .or_insert(monitor::ScopeWant {
                    window: (scope.window * rate).round().max(1.0) as usize,
                    trigger: scope.trigger,
                    slope: scope.slope,
                    drawn,
                });
        }
        let histories = self.trace_wants(
            scene::history_outputs(&self.session.controller, &self.visible_owners())
                .into_iter()
                .filter_map(|history| {
                    Some((
                        self.session.engine.live.probe(history.output)?,
                        history.widget,
                        history.window,
                    ))
                }),
        );
        let spectra = self.trace_wants(
            scene::spectrum_outputs(&self.session.controller, &self.visible_owners())
                .into_iter()
                .filter_map(|spectrum| {
                    let settings = monitor::SpectrumWant {
                        tilt: spectrum.tilt,
                        hold: spectrum.hold,
                    };
                    Some((
                        self.session.engine.live.scope_probe(spectrum.output)?,
                        spectrum.widget,
                        settings,
                    ))
                }),
        );
        let xy = self.trace_wants(
            scene::xy_outputs(&self.session.controller, &self.visible_owners())
                .into_iter()
                .filter_map(|scope| {
                    let settings = monitor::XyWant {
                        frames: (scope.time * rate).round().max(1.0) as usize,
                        range: scope.range,
                        centre: scope.centre,
                        dots: scope.dots,
                        rotate: scope.rotate,
                        path: scope.path,
                        arms: scope.arms,
                        points: scope.points,
                    };
                    Some((self.session.engine.live.xy_probe(scope.source)?, scope.widget, settings))
                }),
        );
        let waves = wave_capture::wave_sources(&self.session.controller, &self.visible_owners())
            .into_iter()
            .filter_map(|wave| self.session.engine.live.xy_probe(wave.source))
            .collect();
        let activity = self.session.engine.live.activity_probes().collect();
        self.session
            .carrying
            .retain(|output| self.session.engine.live.probe(*output).is_some());
        let lasts = scene::line_outputs(&self.session.controller, &self.visible_owners())
            .into_iter()
            .filter_map(|output| self.session.engine.live.probe(output))
            .chain(self.session.engine.live.other_probes())
            .collect();
        let list = monitor::WatchList {
            meters,
            lasts,
            activity,
            scopes,
            histories,
            spectra,
            xy,
            waves,
            time_traces: self.time_trace_wants(),
            images: self.image_wants(),
            peak_resets: self.peak_resets(),
            full_traces: self.session.seen.full_traces(),
            reduced_motion: self.motion_reduced(),
        };
        // An equal list changes nothing, so the thread is not woken.
        self.session.engine.monitor.watch(list);
        // A display that left the screen, or lost its probe, keeps no trace.
        let shown: BTreeSet<(u32, usize)> = scene::scope_outputs(
            &self.session.controller,
            &self.session.hierarchy,
            &self.visible_owners(),
        )
        .into_iter()
        .filter(|scope| self.session.engine.live.scope_probe(scope.output).is_some())
        .map(|scope| scope.widget)
        .chain(
            scene::history_outputs(&self.session.controller, &self.visible_owners())
                .into_iter()
                .filter(|history| self.session.engine.live.probe(history.output).is_some())
                .map(|history| history.widget),
        )
        .chain(
            scene::spectrum_outputs(&self.session.controller, &self.visible_owners())
                .into_iter()
                .filter(|spectrum| self.session.engine.live.scope_probe(spectrum.output).is_some())
                .map(|spectrum| spectrum.widget),
        )
        .chain(
            scene::xy_outputs(&self.session.controller, &self.visible_owners())
                .into_iter()
                .filter(|scope| self.session.engine.live.xy_probe(scope.source).is_some())
                .map(|scope| scope.widget),
        )
        .chain(self.time_trace_widgets())
        .collect();
        let hierarchy = &self.session.hierarchy;
        self.session
            .traces
            .retain(|tile, widget| shown.contains(&(surface::part_tile(hierarchy, tile), widget)));
    }

    /// A scope widget's size as drawn, in physical pixels: its bounds on the
    /// tile, times the camera's zoom, times the window's scale
    /// (`docs/design/panels.md`, Drawing the scope trace, The drawn size).
    /// `None` before the canvas has reported a camera for this level, or for
    /// a widget not drawn.
    fn scope_drawn_size(&self, (module, widget): (u32, usize)) -> Option<monitor::DrawnSize> {
        let (tile, zoom) = self.drawn_tile(module)?;
        let bounds = tile.widget_bounds(widget)?;
        let scale = zoom * self.window_scale;
        Some(monitor::DrawnSize::new(bounds.width * scale, bounds.height * scale))
    }

    /// The tile that draws the displays `module` owns, with the zoom its
    /// view draws it at. `None` before the canvas has reported a camera for
    /// this level, or for a tile that no view shows.
    fn drawn_tile(&self, module: u32) -> Option<(&kudelma_canvas::ModuleView, f32)> {
        let tile = surface::drawn_tile(&self.session.hierarchy, module);
        let canvas = self.session.cameras.get(&self.session.level)?.zoom;
        let zoom = match self.view_of_tile(tile) {
            canvas::View::Canvas => canvas,
            canvas::View::Pane => self.pane_zoom(),
            canvas::View::Larger => self.session.larger.zoom,
        };
        Some((self.shown_tile(tile)?, zoom))
    }

    /// Builds wants for displays whose wake rule uses the data area inside
    /// the frame. A shared probe uses the largest size on each axis.
    fn trace_wants<T>(
        &self,
        displays: impl Iterator<Item = (ProbeId, (u32, usize), T)>,
    ) -> std::collections::HashMap<ProbeId, monitor::TraceWant<T>> {
        let mut wants = std::collections::HashMap::<_, monitor::TraceWant<T>>::new();
        for (probe, (module, index), settings) in displays {
            let drawn = self.trace_area_size((module, index));
            let drawn = wants.get(&probe).map_or(drawn, |previous| {
                previous.drawn.zip(drawn).map(|(previous, drawn)| previous.max(drawn))
            });
            wants.insert(probe, monitor::TraceWant { settings, drawn });
        }
        wants
    }

    /// Watches the voice values of each module whose contour face is on
    /// screen, and stops watching the rest, so the engine's cost follows
    /// what is shown (telemetry.md, Voice values, rule 2). Like a probe, a
    /// change lands at the next commit.
    fn sync_voice_watch(&mut self) {
        let graph = self.session.controller.graph();
        let wanted: BTreeSet<ModuleId> = self
            .visible_owners()
            .into_iter()
            .map(ModuleId)
            .filter(|&id| {
                graph.node(id).is_some_and(|node| {
                    let d = node.descriptor;
                    d.panel
                        .widgets
                        .iter()
                        .filter_map(|w| w.face_spec())
                        .any(|face| crate::faces::contour::voice_reads(face, d).is_some())
                })
            })
            .collect();
        let watched: BTreeSet<ModuleId> = self.session.controller.watched_voices().collect();
        for &id in watched.difference(&wanted) {
            let _ = self.session.controller.watch_voices(id, false);
        }
        for &id in wanted.difference(&watched) {
            let _ = self.session.controller.watch_voices(id, true);
        }
    }

    /// Adds probes for meters that came on screen and removes those that
    /// left. Only probes change, so the scene is not rebuilt.
    fn sync_probes(&mut self) {
        self.sync_live();
        // Probe IDs are never reused, so a level of a removed probe is dead.
        let live: std::collections::HashSet<ProbeId> = self.session.engine.live.probes().collect();
        self.session.meter_levels.retain(|probe, _| live.contains(probe));
        self.commit_maintenance();
    }

    /// What every commit says of the patch's feedback loops.
    pub(crate) fn loops_text(&self) -> String {
        let report = self.session.controller.last_report();
        let inserted = report.inserted_delays().count();
        // A loop through the follow edge has no cable on the canvas between
        // the Scale and Tuning module and its follower (scale-and-tuning.md).
        let through_scale = report.loops.iter().filter(|group| group.through_follow).count();
        match report.loops.len() {
            0 => "no feedback loops".to_string(),
            n => format!(
                "{n} feedback {}, {inserted} automatic 1-sample {} (dashed){}",
                if n == 1 { "loop" } else { "loops" },
                if inserted == 1 { "delay" } else { "delays" },
                if through_scale == 0 {
                    String::new()
                } else {
                    format!(
                        ", {through_scale} {} through the patch scale",
                        if through_scale == 1 { "loop" } else { "loops" }
                    )
                },
            ),
        }
    }

    /// The status bar's warning when the patch has more than one Scale and
    /// Tuning module. It names the one that is used, the lowest ID, by its
    /// tile's caption, since a player cannot see module IDs
    /// (scale-and-tuning.md).
    pub(crate) fn unused_scales_text(&self) -> Option<String> {
        let unused = self.session.controller.last_report().unused_scales.len();
        if unused == 0 {
            return None;
        }
        let graph = self.session.controller.graph();
        let used = graph.scale_module()?;
        let names = modulation::Names::new(graph, &self.session.hierarchy);
        Some(format!(
            "This patch has {} Scale and Tuning modules. Only {} is used.",
            unused + 1,
            names.module(used)
        ))
    }

    fn report(&mut self) {
        let loops = self.loops_text();
        self.alerts.say(loops);
        if let Some(warning) = self.unused_scales_text() {
            self.alerts.append_warning(&format!("; {warning}"));
        }
        let report = self.session.controller.last_report();
        // Warn only on entry into the overflow state, including after a
        // patch has returned below the table limit.
        if self.alerts.live_values_full(report.without_live_value > 0) {
            self.alerts.append_warning(&format!(
                "; {} modulated {} show no live value (table full)",
                report.without_live_value,
                if report.without_live_value == 1 {
                    "knob"
                } else {
                    "knobs"
                }
            ));
        }
    }

    /// The one entry point for every message. It owns the work that crosses
    /// workflows, in this order:
    ///
    /// 1. Counts the frame and its cause, for `--measure-idle`.
    /// 2. Sends a safety mode change the engine's full queue refused.
    /// 3. Tells autosave to look again, unless the message keeps the patch.
    /// 4. Hands the message to its workflow: the browser, the control
    ///    channel, the matrix (`matrix_message`, `matrix_key_message`), a
    ///    clipboard command, or [`handle`](Self::handle) for the rest,
    ///    which sends file commands to `file_action`.
    /// 5. Runs the idle engine, and retries a commit that waited for room.
    /// 6. Quits cleanly when asked, or focuses the browser when it opens.
    ///
    /// A window event never comes here: the runtime routes it first, and
    /// each message it becomes is its own update (section 6, rule 6).
    ///
    /// One message, from the runtime (`runtime_app.rs`), and its effects
    /// (ui-layer.md, section 2). Messages the app posts for the next turn
    /// (`App::post`) are returned as one next-turn effect, in order, once it
    /// has run; the runtime queues them itself.
    pub(crate) fn update(
        &mut self,
        message: Message,
        cx: &kudelma_ui::Context<'_, Message>,
    ) -> kudelma_ui::Effects<Message> {
        // The copy of focus follows the runtime's; `FocusMoved` is how it
        // catches up, so it may arrive with the two apart. So may
        // `PressedOutside` and `InputKind`, sent beside a press whose
        // focus report comes a turn later; they only count or set a flag,
        // and read no focus.
        if !matches!(
            message,
            Message::FocusMoved(_) | Message::PressedOutside { .. } | Message::InputKind { .. }
        ) {
            debug_assert_eq!(
                self.focus,
                cx.focused().map(crate::canvas::focus_stop),
                "the app's copy of focus drifted"
            );
        }
        self.read_window(cx);
        self.follow_motion();
        // Where the canvas is and its open value field, for a screen
        // reader's action that places something, as a tile's menu, and for
        // where the tree says the canvas's focus is (`a11y.rs`).
        self.a11y.canvas = crate::canvas::live_view(crate::canvas::View::Canvas, cx);
        self.a11y.larger = crate::canvas::live_view(crate::canvas::View::Larger, cx);
        self.a11y.typed = crate::canvas::live_typed(self, cx);
        self.a11y.list = crate::canvas::live_list(self, cx).map(|list| list.control);
        // What reads the runtime's layout (where a part is for `locate`, the
        // nodes for the tree) waits for the draw that lays out a view a
        // live value just rebuilt, so it never reads a layout half made.
        // A `locate` that the canvas or the window's named parts answer
        // needs nothing of ours, so it is answered at once; only one whose
        // answer would come from the runtime's layout waits.
        let waits = match &message {
            Message::Located { target, found, .. } => crate::control::waits_for_ours(self, target, found),
            _ => false,
        };
        if waits && !cx.laid_out() {
            return kudelma_ui::Effects::after_draw(message);
        }
        let mut message = message;
        // A pointer command aimed at one of the runtime's own elements is
        // aimed at its place, which only the context knows; it waits for the
        // draw that lays a rebuilt view out (section 10, rule 6).
        // It waits by the rule `locate` waits by, before asking for a place,
        // since text a rebuilt view shows has no place yet.
        if let Message::Control(call) = &mut message {
            let stale = !cx.laid_out();
            if stale
                && call
                    .command
                    .pointer_targets()
                    .iter()
                    .any(|target| crate::control::may_be_ours(target))
            {
                return kudelma_ui::Effects::after_draw(message);
            }
            call.command
                .place_targets(|target| crate::control::ours_for_pointer(target, cx));
        }
        // A target `locate` looks for may be one of the runtime's own
        // elements, which only the context can place (section 10, rule 6).
        if let Message::Located { target, found, .. } = &mut message {
            found.find_ours(target, cx);
        }
        let now = cx.now();
        // The canvas syncs with the app after each update (`canvas.rs`).
        self.updates += 1;
        self.timers.set_frame(cx.window().frame);
        // Display sizes and accessibility bounds share the runtime's scale.
        if cx.window().scale != self.window_scale {
            self.window_scale = cx.window().scale;
            self.publish_watch();
        }
        if let Some(timer) = timers::Timer::of(&message) {
            self.timers.taken(timer, now);
        }
        if matches!(message, Message::ControlFrame(_)) {
            self.control_frame_asked = false;
        }
        let asked = self.overlays.questions_asked();
        // An output dragged out of the canvas lights the inspector row under
        // the pointer, as a hover there did: the canvas holds the pointer's
        // capture through the drag, so no other element hovers (ui-layer.md,
        // section 9, rule 1), and the row is found in the runtime's layout.
        let drag_row = match &message {
            Message::Canvas(CanvasEvent::AssignDrag { at: Some(at), .. }) => Some(self.inspector_drop_row_at(*at, cx)),
            _ => None,
        };
        self.apply_at(message, now);
        self.follow_selection();
        self.mark_the_panel();
        if let Some(row) = drag_row {
            let allowed = !self.session.learn.is_on();
            self.session.gestures.hover_row(row, allowed);
        }
        // A question that opened takes the focus to its safe answer, with a
        // ring (ui-layer.md, section 6, rule 4; plan 3.2, row 3b), and so
        // does one that replaced another in this update.
        if self.overlays.questions_asked() != asked
            && let Some(question) = &self.overlays.question
        {
            let answer = question.highlighted_id();
            self.effect(kudelma_ui::Effects::focus(answer));
        }
        self.sync_part_authors();
        // The timers, the watchers, and the frames a command waits for
        // follow what this update changed.
        self.sync_timers(now);
        self.sync_watchers(&cx.waker());
        if self.control_waiting() && !self.control_frame_asked {
            self.control_frame_asked = true;
            self.effect(kudelma_ui::Effects::after_draw(Message::ControlFrame(now)));
        }
        // As one batch for the next turn, which the runtime queues itself,
        // so no other thread's message lands between a command's steps and
        // its reply, or a step and its release.
        let posted = std::mem::take(&mut self.posted);
        self.effect(kudelma_ui::Effects::next_turn(posted));
        std::mem::take(&mut self.effects)
    }

    /// Queues `message` for the next turn, as its own update, after the
    /// messages posted before it (ui-layer.md, section 2, rule 5), through
    /// the next-turn effect `update` returns. For what
    /// the player does through another part: an open menu's Enter, a
    /// screen reader's action, a control command.
    pub(crate) fn post(&mut self, message: Message) {
        self.posted.push(message);
    }

    /// Applies one message. Its effects collect in `self.effects`.
    fn apply(&mut self, message: Message) {
        self.apply_at(message, self.clock.now());
    }

    /// Applies one message at the time given by the runtime.
    fn apply_at(&mut self, message: Message, now: Instant) {
        self.alerts.unasked = message.is_background() || self.window_now.repeat;
        self.apply_message(message, now);
        self.say_growth();
        self.alerts.unasked = false;
    }

    /// [`App::apply_at`], between marking where the message came from.
    fn apply_message(&mut self, message: Message, now: Instant) {
        // First, before anything can return: a watcher's message is taken.
        // A reading queued from an engine that a new patch, New, or a device
        // change replaced is for another patch: a meter's peak would latch
        // a clip on the new one. The ledger knows which engine sent it
        // (panels.md, Clip on a meter).
        if !self.watched_message_taken(&message) {
            return;
        }
        let cause = message.class().frame;
        kudelma_canvas::stats::request_frame(cause);
        if self.overlays.question.is_some() && !message.allowed_during_question() {
            return;
        }
        // A covered text field changes nothing (`Message::field_view`).
        if message.field_view().is_some_and(|view| view != self.overlays.owner()) {
            return;
        }
        // A field can go with the view, so any input while one has focus asks
        // again. Live readings and frames do not change what the view holds.
        // The accessibility layer's own messages change no view either. If
        // they asked, the answer would ask for a rebuild, and the rebuild's
        // answer would ask again, for as long as a field has focus.
        // A mode change the engine's full queue refused goes again now.
        self.send_pending_safety();
        if !message.keeps_patch() {
            // It may have changed the patch: autosave looks again.
            self.session.document.may_have_changed();
        }
        let was_open = self.overlays.browser().is_some();
        let was_help_open = self.overlays.help.is_some();
        let was_chooser_open = self.overlays.chooser.is_some();
        let was_preferences_open = self.overlays.preferences().is_some();
        let before_help = self.input_owner();
        match message {
            Message::Browser(message) => self.browser_message(message),
            Message::Patches(message) => self.patches_message(message),
            Message::IconMap { request, map } => self.icon_map_built(request, *map),
            Message::Question(message) => {
                self.question_message(message);
            }
            Message::File(FileAction::Browse) => self.open_patches(),
            Message::Key(event) if self.navigation_key(&event, now) => {}
            Message::OutlineKey { key, command } => self.outline_panel_key_pressed(key, command, now),
            // An open menu has its own keys (`menus.rs`): Enter sends what its item sends.
            Message::Key(event)
                if menus::is_menu_key(&event)
                    && matches!(
                        self.input_owner(),
                        input_owner::InputOwner::ProbeMenu | input_owner::InputOwner::TileMenu
                    ) =>
            {
                self.menu_key(&event)
            }
            Message::Key(kudelma_ui_core::KeyEvent::Pressed { key, modifiers, .. })
                if modifiers.shortcut()
                    && modifiers.shift
                    && matches!(key, kudelma_ui_core::Key::Character(c) if c.eq_ignore_ascii_case(&'o'))
                    && self.no_overlay() =>
            {
                self.open_patches()
            }
            Message::Key(kudelma_ui_core::KeyEvent::Pressed {
                key: kudelma_ui_core::Key::Tab,
                modifiers,
                ..
            }) if !modifiers.shortcut() && !modifiers.control && !modifiers.alt && !self.tab_fields().is_empty() => {
                // The field with the keys, as the runtime has it in this
                // turn (window_now.rs).
                let from = self.focused_field_now().cloned();
                self.tab_between_fields(from.as_ref(), modifiers.shift);
            }
            Message::EnterFields { backwards } => self.enter_fields(backwards),
            Message::MenuTab { back } => {
                if let Some(menu) = self.runtime_menu() {
                    self.close_menu(menu.kind);
                    // After the frame that shows the menu closed: by then
                    // the runtime has given back the focus the menu opened
                    // over, and told the app (`FocusMoved`), so the step
                    // goes on from there.
                    self.effect(kudelma_ui::Effects::after_draw(Message::FocusStep { back }));
                }
            }
            Message::FocusStep { back } => self.step_from_menu(back),
            Message::FocusCanvasPart(id) => self.focus_canvas_part(&id),
            Message::InputKind { key } => {
                self.focus_by_key = key;
                // A pointer press decides from now on, so a stop a key left
                // earlier no longer counts.
                if !key {
                    self.focus_left_by_key = false;
                }
            }
            Message::MenuMove { to } => self.menu_move(to),
            Message::ToolbarFocus(stop) => self.toolbar_focus(stop),
            Message::Canvas(CanvasEvent::Paste { world }) => {
                let generation = self.generation;
                self.effect(kudelma_ui::Effects::clipboard_read(move |text| Message::Pasted {
                    world,
                    text,
                    generation,
                }));
            }
            // The library folder is read for the browser's list as it opens.
            Message::Canvas(event @ CanvasEvent::OpenBrowser { .. }) => {
                self.canvas_event(event);
                self.read_library_for_browser();
            }
            Message::Control(call) => self.control(call),
            Message::ControlReply => self.control_reply(),
            Message::StartWatching => self.watching = true,
            Message::RetryCommit(generation) => {
                if generation == self.generation {
                    self.retry_waiting_sends();
                }
            }
            Message::SendGrid => self.send_grid(),
            Message::Matrix(event) => self.matrix_message(event),
            Message::ControlFrame(now) => self.control_frame(now),
            Message::FieldPasteRefused => {
                self.alerts.warn(crate::clipboard::COULD_NOT_READ.to_string());
            }
            Message::Graphics(graphics) => self.graphics(graphics),
            Message::FieldCopyRefused => {
                self.alerts.warn(crate::clipboard_write::COULD_NOT_WRITE.to_string());
            }
            Message::ClipboardWritten { request, written } => self.clipboard_written(request, written),
            Message::WindowUnfocused => {
                self.unfocused += 1;
                // Its key comes up elsewhere.
                self.end_held_arrow();
            }
            Message::PressedOutside { canvas, pane } => {
                self.pressed_outside.canvas += u64::from(canvas);
                self.pressed_outside.pane += u64::from(pane);
            }
            Message::CanvasKey(key) => self.canvas_keys.push(key),
            Message::FocusMoved(focus) => {
                // Focus the keys bring to the canvas from another stop shows
                // the tile's ring: Escape out of the outline or an inspector
                // field, Enter on an outline row (visual-system.md, When each
                // shows). Such a key often drops the focus first, and the
                // canvas takes it a turn later, so a stop left by a key
                // counts. Focus the canvas takes from nothing otherwise
                // follows a shortcut's selection, such as paste or undo
                // after a press, which moves no focus: the press decides.
                let canvas = crate::canvas::canvas_id();
                let from_a_stop = self.focus.as_ref().is_some_and(|old| *old != canvas);
                if focus.as_ref() == Some(&canvas)
                    && self.window_now.by_key
                    && (from_a_stop || (self.focus.is_none() && self.focus_left_by_key))
                {
                    self.focus_by_key = true;
                }
                self.focus_left_by_key = focus.is_none() && from_a_stop && self.window_now.by_key;
                // A press in the pane leaves the canvas as it was, for
                // Escape to go back to. Keys note it as they go.
                let pane = canvas::View::Pane;
                let to_the_pane = self.focus.as_ref() == Some(&canvas) && focus == Some(pane.id());
                if to_the_pane && !self.window_now.by_key && self.a11y.focus_in(pane).is_none() {
                    let control = self.a11y.focus_in(canvas::View::Canvas);
                    self.session.outline.leave_canvas(control);
                }
                // The line says what the command of a menu did, as the menu
                // gives the keys back.
                let menu = pane::menu::menu_id();
                let from_a_menu = self.focus.as_ref().is_some_and(|old| old.is_under(&menu));
                self.focus_moved(focus);
                if !self.view_has_focus(pane) {
                    self.end_held_arrow();
                }
                if !from_a_menu {
                    self.hint_at_the_pane();
                }
            }
            Message::Inspector(message) => self.inspector_message(message),
            Message::Located {
                call,
                target,
                found,
                then,
            } => self.located(call, &target, &found, then),
            Message::Captured {
                call,
                path,
                area,
                image,
            } => {
                self.captured(&call, &path, area, image);
            }
            Message::A11y(event) => self.a11y_event(event),
            Message::Dialog(answer) => {
                self.dialog_answered(answer);
            }
            Message::AskRecovery => {
                self.ask_recovery();
            }
            Message::AudioData(message) => self.audio_data_message(message),
            Message::Tuning(message) => self.tuning_message(message),
            Message::AudioChecked(id) => self.audio_checked(id),
            Message::AudioLooked(id, found) => self.audio_looked(id, found),
            Message::AudioCheckLimit(id) => self.audio_check_limit(id),
            Message::AudioMade(id, made) => self.audio_made(id, &made),
            // `quit_waits` looks at the time.
            Message::QuitLimit => {}
            message if self.clipboard_key(&message).is_some() => {
                self.pending_shortcut = self.clipboard_key(&message).and_then(shortcut::Shortcut::clipboard);
            }
            message => {
                self.handle(message);
            }
        }
        // A range editor can disappear before the window's focus answer:
        // that is leaving the pair, which commits it (Brylie, 2026-11-25).
        if !cause.is_live()
            && self.midi_range_fields().is_none()
            && let Some(param) = self.session.learn.range_draft_param()
        {
            self.leave_midi_range(param);
        }
        // A shortcut on the patch runs in its key's own turn unless a text
        // field has the keys, so Cmd+Z or Cmd+D right after a click into a
        // field leaves the patch alone (ui-layer.md, section 6, rule 6,
        // step 6; window_now.rs, shortcut.rs).
        if let Some(shortcut) = self.pending_shortcut.take()
            && self.focused_field_now().is_none()
        {
            self.run_shortcut(shortcut);
        }
        self.drain_idle_engine();
        // An idle engine drains commands here, so no watcher is needed.
        while self.session.engine.stream.idle_mut().is_some() && self.room_may_be_free() {
            self.retry_waiting_sends();
            self.drain_idle_engine();
        }
        self.pump_saves();
        self.pump_checks();
        self.pump_audio();
        while self.session.engine.stream.idle_mut().is_some() && self.audio_can_retry() {
            self.pump_audio();
            self.drain_idle_engine();
        }
        if self.quit && !self.quit_waits() {
            // Stop audio now, with a fade so it does not click, so a
            // recording is closed before the process ends, and leave no
            // control socket behind.
            self.stop_audio();
            control::close(&self.control);
            // A clean exit: the recovery folder goes (autosave.md, Clean exit).
            self.run_files.finish();
            self.effect(kudelma_ui::Effects::quit());
        } else if !was_help_open && self.overlays.help.is_some() {
            if matches!(
                before_help,
                input_owner::InputOwner::Browser
                    | input_owner::InputOwner::Patches
                    | input_owner::InputOwner::Chooser
                    | input_owner::InputOwner::Preferences
            ) {
                self.overlays.help_focus = self.focus.clone();
                if self.overlays.help_focus.is_some() {
                    self.effect(kudelma_ui::Effects::unfocus());
                }
            }
            // Then the focus goes to Close, with a ring only when help was
            // opened from the keyboard (help-pages.md; section 6, rule 4).
            // After the unfocus, which would drop it.
            self.effect(kudelma_ui::Effects::focus_as_input(help::Help::first_stop()));
        } else if was_help_open && self.overlays.help.is_none() {
            let owner = self.input_owner();
            let field = self
                .overlays
                .help_focus
                .take()
                .filter(|field| match owner {
                    input_owner::InputOwner::Browser => *field == browser::search_id(),
                    input_owner::InputOwner::Patches => patches::text_fields().contains(field),
                    input_owner::InputOwner::Chooser => self.chooser_stops().contains(field),
                    // Help over Preferences gives the focus back to the
                    // part that had it, if it is still a stop there.
                    input_owner::InputOwner::Preferences => self.preferences_stops().contains(field),
                    _ => false,
                })
                .or_else(|| (owner == input_owner::InputOwner::Browser).then(browser::search_id))
                .or_else(|| self.overlays.chooser.as_ref().map(licence_chooser::Chooser::first_stop))
                .or_else(|| (owner == input_owner::InputOwner::Preferences).then(settings::panel::close_id));
            if let Some(field) = field {
                self.effect(kudelma_ui::Effects::focus(field));
            } else if self
                .focus
                .as_ref()
                .is_some_and(|part| part.is_under(&overlays::access::help_id()))
            {
                self.effect(kudelma_ui::Effects::unfocus());
            }
        } else if !was_chooser_open && self.overlays.chooser.is_some() {
            self.chooser_opened();
        } else if was_chooser_open && self.overlays.chooser.is_none() {
            self.chooser_closed();
        } else if !was_preferences_open && self.overlays.preferences().is_some() {
            // Preferences opens with the focus on Close, with a ring only
            // when it was opened from the keyboard (preferences.md, Keys and
            // focus; section 6, rule 4). Closing it gives back what had the
            // focus, as the runtime does when the input layer drops.
            self.effect(kudelma_ui::Effects::focus_as_input(settings::panel::close_id()));
        } else if !was_open && self.overlays.browser().is_some() {
            self.effect(kudelma_ui::Effects::focus(browser::search_id()));
        }
    }

    /// Opens your patches browser over the library folder, which is read
    /// on a thread (patch-metadata.md, Your patches browser).
    fn open_patches(&mut self) {
        // The folder is made on first use, so a new player's library
        // starts empty rather than missing.
        let Some(folder) = self.library_folder() else {
            if self.rig.store.saved().library_folder().is_none() {
                self.alerts
                    .warn("No library folder: set `library` in the preferences file.".to_string());
            }
            return;
        };
        self.patches_open += 1;
        let (browser, read) = patches::PatchBrowser::open(self.patches_open, folder);
        self.overlays.open(Overlay::Patches(browser));
        self.effect(read);
        let [search, _] = patches::text_fields();
        self.effect(kudelma_ui::Effects::focus(search));
    }

    /// Handles a patches browser message: keep it open, close it, or open
    /// a patch, asking about unsaved changes first.
    fn patches_message(&mut self, message: patches::Message) {
        let Some(open) = self.overlays.patches_mut() else {
            return;
        };
        let (outcome, effects) = open.update(message);
        self.effect(effects);
        match outcome {
            patches::Outcome::Stay => {}
            patches::Outcome::Close => self.overlays.close_patches(),
            patches::Outcome::Open(path) => {
                self.overlays.close_patches();
                self.open_path(&path);
            }
        }
    }

    /// Handles a browser message: keep it open, close it, or add a module.
    fn browser_message(&mut self, message: browser::Message) {
        // The folder's items serve the slots' Swap lists too.
        if let browser::Message::Library(items) = &message {
            self.library = items.clone();
        }
        let Some(open) = self.overlays.browser_mut() else {
            return;
        };
        let (outcome, effects) = open.update(message);
        self.effect(effects);
        match outcome {
            browser::Outcome::Stay => {}
            browser::Outcome::Close => self.overlays.close_browser(),
            browser::Outcome::Add(descriptor, placement) => {
                self.overlays.close_browser();
                self.add_module(descriptor, placement);
            }
            browser::Outcome::Insert {
                item,
                linked,
                placement,
            } => {
                self.overlays.close_browser();
                self.insert_library_item(&item, linked, placement);
            }
            browser::Outcome::AddSlot(role, placement) => {
                self.overlays.close_browser();
                self.add_empty_slot(role, placement);
            }
            browser::Outcome::InsertBuiltin(builtin, placement) => {
                self.overlays.close_browser();
                self.insert_builtin(builtin, placement);
            }
        }
    }

    /// Starts reading the library folder for the open browser's list of
    /// sub-patches (sub-patches.md, Library). With no folder, the list
    /// holds modules only.
    fn read_library_for_browser(&mut self) {
        if self.overlays.browser().is_none() {
            return;
        }
        if let Some(folder) = self.rig.store.saved().library_folder() {
            self.effect(browser::read_library(folder));
        }
    }

    /// Adds a module with its top-left corner at a world point and selects
    /// it, as one undo step.
    fn add_module(
        &mut self,
        descriptor: &'static ModuleDescriptor,
        placement: impl Into<kudelma_canvas::BrowserPlacement>,
    ) {
        let placement = placement.into();
        self.close_slider_gesture();
        if let Some(why) = self.refuses(descriptor) {
            self.alerts.warn(why.to_string());
            return;
        }
        // Its built-in wavetables, counted before it is added
        // (wavetables.md, rule 28).
        if let Some(why) = self.module_past(descriptor) {
            self.alerts.warn(format!("Cannot add {}: {why}", descriptor.name));
            return;
        }
        // Inside a sub-patch, a Sub-patch Input or Output is a port of it.
        if self.add_port_tile(&descriptor.kind(), placement) {
            return;
        }
        self.edit(|app| match app.session.new_module(descriptor) {
            Ok(id) => {
                // A second copy of a seeded module starts on a seed of its own.
                seeds::fresh_seeds(&mut app.session.controller, &[id]);
                chord_lists::first_chord(&mut app.session.controller, id);
                app.commit_added_tile(id, placement);
            }
            Err(e) => app.alerts.warn(format!("Could not add {}: {e}", descriptor.name)),
        });
    }

    /// Adds a scope or a meter fed by `output`, beside `world`, and selects
    /// it. The module and its cable are one undo step.
    fn add_probe(&mut self, probe: probe_menu::Probe, output: kudelma_canvas::PortRef, world: Point) {
        let Some(descriptor) = self.modules.iter().copied().find(|d| d.id == probe.id()) else {
            self.alerts
                .warn(format!("Cannot {}: no module `{}`", probe.verb(), probe.id()));
            return;
        };
        let corner = probe_menu::beside(world);
        let source = OutputRef {
            module: ModuleId(output.module),
            port: output.index,
        };
        // The output may be gone: the control channel can remove its module
        // while the menu is open.
        let exists = self
            .session
            .controller
            .graph()
            .node(source.module)
            .is_some_and(|node| source.port < node.descriptor.outputs.len());
        if !exists {
            self.alerts.warn(format!("Cannot {}: the output is gone", probe.verb()));
            return;
        }
        self.close_slider_gesture();
        self.session.step_name = Some(probe.verb().to_string());
        self.edit(|app| {
            let id = match app.session.new_module(descriptor) {
                Ok(id) => id,
                Err(e) => {
                    app.alerts.warn(format!("Cannot {}: {e}", probe.verb()));
                    return;
                }
            };
            if let Err(e) = app.session.controller.connect(source, InputRef { module: id, port: 0 }) {
                // A probe that is not connected shows nothing: take it back,
                // so the edit makes no step.
                let _ = app.session.controller.remove_module(id);
                app.commit();
                app.alerts.warn(format!("Cannot {}: {e}", probe.verb()));
                return;
            }
            app.session.positions.insert(id.0, (corner.x, corner.y));
            app.session.selection = BTreeSet::from([id.0]);
            app.commit();
            app.move_to_free_place(&[id.0], None);
        });
        // `record` clears it, but an edit inside a gesture does not record.
        self.session.step_name = None;
    }

    /// The messages with no handler of their own. Called from `apply`,
    /// which has done the shared work first.
    fn handle(&mut self, message: Message) {
        match message {
            // `apply` gives these to their own handlers.
            Message::Dialog(_)
            | Message::AudioData(_)
            | Message::Tuning(_)
            | Message::AudioChecked(_)
            | Message::AudioLooked(..)
            | Message::AudioCheckLimit(_)
            | Message::AudioMade(..)
            | Message::QuitLimit
            | Message::AskRecovery
            | Message::Browser(_)
            | Message::Control(_)
            | Message::ControlReply
            | Message::StartWatching
            | Message::RetryCommit(_)
            | Message::SendGrid
            | Message::ControlFrame(_)
            | Message::FieldPasteRefused
            | Message::FieldCopyRefused
            | Message::Graphics(_)
            | Message::ClipboardWritten { .. }
            | Message::WindowUnfocused
            | Message::PressedOutside { .. }
            | Message::CanvasKey(_)
            | Message::EnterFields { .. }
            | Message::OutlineKey { .. }
            | Message::ToolbarFocus(_)
            | Message::MenuTab { .. }
            | Message::FocusCanvasPart(_)
            | Message::InputKind { .. }
            | Message::MenuMove { .. }
            | Message::FocusStep { .. }
            | Message::FocusMoved(_)
            | Message::Inspector(_)
            | Message::Located { .. }
            | Message::Captured { .. }
            | Message::Matrix(_) => {}
            Message::A11y(_) => {}
            Message::ShowHelp => {
                if self.overlays.help.is_none() {
                    let page = if let Some(browser) = self.overlays.browser() {
                        browser.highlighted().map(help::Help::new)
                    } else if self.session.selection.len() == 1 {
                        self.session.selection.first().and_then(|&id| self.tile_help(id))
                    } else {
                        None
                    };
                    // With nothing to describe, F1 shows the shortcuts.
                    self.overlays.help = Some(page.unwrap_or_else(help::Help::shortcuts));
                }
            }
            Message::ShowShortcuts => {
                if self.overlays.preferences().is_none() {
                    self.overlays.help = Some(help::Help::shortcuts());
                }
            }
            Message::ResetClip(id) => {
                let id = surface::part_tile(&self.session.hierarchy, id);
                let meters = scene::meter_targets(&self.session.controller, &self.session.hierarchy, &[id]);
                for (meter, _) in meters {
                    self.reset_clip(meter, true);
                }
            }
            Message::GridReset {
                tile,
                widget,
                lane,
                step,
            } => {
                self.overlays.close_tile_menu();
                // A menu item is a new action: it ends a step an inspector
                // slider left open, so the reset is a step of its own.
                self.close_slider_gesture();
                // The menu resets the part of the step its grid shows.
                let shows = self.session.data_widgets.shown(tile, widget);
                let edit = step.map_or(kudelma_canvas::GridEdit::ResetAll { lane }, |step| {
                    kudelma_canvas::GridEdit::Reset { lane, step }
                });
                self.grid_edit(tile, widget, &edit, false, shows);
            }
            Message::GridRemoveStep { tile, widget, step } => self.remove_chord_step(tile, widget, step),
            Message::GridSetValue {
                tile,
                widget,
                lane,
                step,
            } => {
                self.overlays.close_tile_menu();
                // A menu item is a new action, as the reset above: the
                // value typed is a step of its own.
                self.close_slider_gesture();
                self.type_on_cell((tile, widget), (lane, step));
            }
            Message::CrossingMenu {
                tile,
                widget,
                cell,
                item,
            } => self.crossing_menu(tile, widget, cell, item),
            Message::ResetCounts(id) => self.reset_counts(id),
            Message::OpenLevel(level) => self.show_level(&level),
            Message::OpenTile(id) => {
                self.overlays.close_tile_menu();
                self.open_tile(id);
            }
            Message::MakeSubPatch(id) => {
                self.overlays.close_tile_menu();
                self.session.selection.insert(id);
                self.make_subpatch();
            }
            Message::DissolveSubPatch(id) => {
                self.overlays.close_tile_menu();
                self.session.selection = BTreeSet::from([id]);
                self.dissolve_subpatch();
            }
            Message::SaveToLibrary(id) => {
                self.overlays.close_tile_menu();
                self.save_to_library(ModuleId(id));
            }
            Message::SaveSelectionToLibrary(id) => {
                self.overlays.close_tile_menu();
                self.save_from_menu(id);
            }
            Message::Unlink(id) => {
                self.overlays.close_tile_menu();
                self.unlink(id);
            }
            Message::MakeSlot { module, role } => {
                self.overlays.close_tile_menu();
                self.make_slot(module, &role);
            }
            Message::SwapSlot { slot, to } => {
                self.overlays.close_tile_menu();
                self.swap_slot(slot, to);
            }
            Message::DissolveSlot(id) => {
                self.overlays.close_tile_menu();
                self.dissolve_slot(id);
            }
            Message::Mode(message) => self.mode_message(message),
            Message::ShowModuleHelp(id) => {
                self.overlays.close_tile_menu();
                self.overlays.help = self.tile_help(id);
            }
            Message::CloseHelp => self.overlays.help = None,
            Message::HelpExample => {
                let example = self.overlays.help.as_ref().and_then(|help| help.model.example.clone());
                if let Some(example) = example {
                    match Patch::from_ron(&example) {
                        Ok(patch) => {
                            self.begin_open(whole_audio::Opens::Example(Box::new(patch)), true);
                        }
                        Err(error) => self.alerts.warn(format!("Could not open example: {error}")),
                    }
                }
            }
            Message::HelpLink(link) => {
                let descriptor = link
                    .strip_suffix(".md")
                    .and_then(|id| self.modules.iter().find(|d| d.id == id))
                    .copied();
                if let Some(descriptor) = descriptor {
                    self.overlays.help = Some(help::Help::new(descriptor));
                    self.help_to_top();
                } else if let Some(role) = link
                    .strip_suffix(".md")
                    .and_then(|id| self.session.controller.registry().role(id))
                {
                    self.overlays.help = Some(help::Help::role(role, self.session.controller.registry()));
                    self.help_to_top();
                } else {
                    self.alerts.warn(format!("Linked document is not bundled: {link}"));
                }
            }
            Message::CloseTileMenu => self.overlays.close_tile_menu(),
            Message::CablePort { start, port } => self.pick_cable_port(start, port),
            Message::Key(event) if self.input_owner() != input_owner::InputOwner::Canvas => self.overlay_key(&event),
            Message::Preferences(message) => self.preferences(message),
            Message::OutlineRow(id) => self.outline_select(&id),
            Message::JumpChoice(index) => self.choose_jump(index),
            Message::DismissJump => self.session.outline.close_jump(),
            Message::PatchInfo(message) => self.patch_info_message(message),
            Message::Licence(message) => self.licence_message(message),
            Message::Patches(_) | Message::Question(_) | Message::IconMap { .. } => {}
            // From the runtime this comes as `recent::Message::Open`, which
            // knows the key from the pointer (`runtime_app.rs`); from a
            // script or a test it opens as the pointer would.
            Message::OpenRecent => self.recent_message(crate::recent::Message::Open { by_keys: false }),
            Message::BarMenu(message) => self.bar_menu_message(message),
            Message::Recent(message) => self.recent_message(message),
            Message::FileDropped(path) => self.file_dropped(path),
            Message::DropsDone => self.drops_done(),
            Message::ReadingDone => {
                let now = self.clock.now();
                self.alerts.expire_reading(now);
            }
            Message::ProbeMenu(message) => {
                if let (Some(menu), probe_menu::Message::Pick(probe)) = (self.overlays.take_probe_menu(), message) {
                    self.add_probe(probe, menu.output, menu.world);
                }
            }
            Message::AddProbe { probe, output, world } => self.add_probe(probe, output, world),
            Message::Canvas(event) => self.canvas_event(event),
            Message::Pane(event) => self.pane_event(event),
            Message::Larger(event) => self.larger_event(event),
            Message::CloseLarger => self.close_larger(),
            Message::OpenLarger { tile, widget } => {
                self.overlays.close_tile_menu();
                self.open_larger(self.view_of_tile(tile), tile, widget);
            }
            Message::LargerWidget => self.focus_larger_widget(),
            Message::LargerLane(lane) => self.pick_larger_lane(lane),
            Message::RowDrag(row, phase, at) => self.row_drag(row, phase, at),
            Message::TogglePane => self.toggle_pane(),
            Message::ToggleSidebar => self.toggle_sidebar(),
            Message::EnterPane { back } => {
                self.enter_pane(back);
            }
            Message::LeavePane => self.leave_pane(),
            Message::PaneMenu(message) => self.pane_menu_message(message),
            Message::PanelEdit(message) => self.edit_message(message),
            Message::SliderReleased => self.close_slider_gesture(),
            Message::Undo => self.undo(),
            Message::Redo => self.redo(),
            Message::OpenBrowser => self.browser_key += 1,
            Message::Panic => self.panic(),
            Message::WindowRescaled => {}
            // The faces' bands and the watchers follow the new setting at
            // once (preferences.md, Reduced motion).
            Message::SystemMotion => self.refresh_values(),
            // The update read the new setting; the canvas's draw key holds
            // its style, so the next frame draws with it.
            Message::SystemContrast => {}
            Message::ToolbarMeasured(width) => self.toolbar_width = Some(width),
            Message::DismissError(cause) => self.alerts.dismiss(cause),
            Message::MidiPoll => self.poll_midi(),
            Message::HoldNote => {
                if let Some(midi) = &self.session.engine.midi {
                    self.session.engine.holding.toggle();
                    kudelma_host_desktop::send_midi(
                        midi,
                        if self.session.engine.holding {
                            MidiEvent::note_on(0, 0, 57, 100)
                        } else {
                            MidiEvent::note_off(0, 0, 57)
                        },
                    );
                }
            }
            Message::File(action) => self.file_action(action),
            Message::Measure(on) => {
                self.measuring = on;
                self.meter = bench::FrameMeter::default();
                if !on {
                    self.animating = false;
                }
            }
            Message::Animate(on) => {
                self.animating = on;
                if on {
                    self.measuring = true;
                }
                self.meter = bench::FrameMeter::default();
            }
            Message::BenchDone => self.quit = true,
            Message::Frame(now) => {
                self.meter.record(now);
                self.update_live_values(now);
                self.session.controller.collect_garbage();
                self.update_dropouts(now);
            }
            Message::LiveFrame => {
                self.update_live_values(self.clock.now());
                if !self.rig.input.feedback_warned() && self.rig.input.port().is_some() {
                    self.sync_audio_input();
                }
            }
            Message::Autosave => self.autosave(Instant::now()),
            Message::Tick => {
                self.session.controller.collect_garbage();
                self.update_dropouts(Instant::now());
                // A swap's crossfade is finished once every fade reports
                // done (sub-patches.md, How a swap crossfades).
                self.finish_due_fades();
            }
            Message::AudioPoll => self.poll_audio(),
            Message::InputAudio(event) => {
                self.alerts
                    .set_input_drift(event.show.then_some((event.underruns, event.overruns)));
                if event.failed || event.ready {
                    self.sync_audio_input();
                }
            }
            Message::Audio(audio_watch::Event::Stats {
                dropouts,
                at,
                peak,
                max,
                silenced,
                clipped,
            }) => {
                self.session.engine.stream.set_load(peak, max);
                self.alerts.note_dropouts(dropouts, at);
                self.alerts.set_output_warnings(silenced, clipped);
            }
            Message::Audio(audio_watch::Event::Stalled { callbacks, advanced }) => {
                // Time the stall from when the watcher last saw a callback,
                // as a poll on this thread would have.
                self.session.engine.stream.watcher_saw(callbacks, advanced);
                self.poll_audio();
            }
            Message::Meters(levels) => {
                // A reading may arrive after its probe was removed.
                let live: std::collections::HashSet<ProbeId> = self.session.engine.live.probes().collect();
                self.session
                    .meter_levels
                    .extend(levels.into_iter().filter(|(probe, _)| live.contains(probe)));
                self.refresh_values();
            }
            Message::Telemetry(update) => self.take_telemetry(update),
            Message::Lights(readings) => {
                self.take_lights(readings);
                self.sync_audio_input();
                self.refresh_values();
            }
            Message::Learn(message) => self.learn_message(message),
            Message::Modulation(message) => self.modulation_message(message),
            Message::ChoiceWords => self.say_live_choices(),
            Message::MidiGhosts => {
                if self.refresh_ghosts() {
                    self.refresh_values();
                }
            }
            Message::Midi => {
                self.midi_arrived();
                self.sync_audio_input();
            }
            Message::Pasted {
                world,
                text,
                generation,
            } => {
                // The paste was for a patch that is no longer open.
                if generation == self.generation {
                    self.paste(world, text);
                }
            }
            Message::Key(kudelma_ui_core::KeyEvent::Pressed {
                key: kudelma_ui_core::Key::Escape,
                ..
            }) if self.session.learn.is_on() => self.stop_learning(),
            // Escape with nothing else using it goes up one level
            // (sub-patches.md, Make, open, and dissolve): the canvas took it
            // first for a drag, pinned lines, control focus, or a selection.
            Message::Key(kudelma_ui_core::KeyEvent::Pressed {
                key: kudelma_ui_core::Key::Escape,
                ..
            }) if self.no_overlay() && !self.session.level.is_root() => self.go_up(),
            // The last thing that an Escape does (module-data.md, Escape). A held key
            // does not get here, so one long press does not go up and then cancel.
            Message::Key(kudelma_ui_core::KeyEvent::Pressed {
                key: kudelma_ui_core::Key::Escape,
                modifiers,
                repeat: false,
                ..
            }) if modifiers.none() && self.no_overlay() && !self.has_draft() => self.cancel_waiting(),
            Message::Key(kudelma_ui_core::KeyEvent::Pressed { key, modifiers, .. }) if modifiers.shortcut() => {
                use kudelma_ui_core::Key;
                // Ctrl+Z or Cmd+Z undoes; adding Shift redoes. Ctrl+Y also
                // redoes, except on macOS.
                let letter = match key {
                    Key::Character(c) => Some(c.to_ascii_lowercase()),
                    _ => None,
                };
                match (key, letter) {
                    // Undo, redo, and the shortcuts on the selection wait for
                    // a focus check: a text field being edited keeps them
                    // (undo.md, Gestures; shortcut.rs).
                    (_, Some('z')) if modifiers.shift => self.pending_shortcut = Some(shortcut::Shortcut::Redo),
                    (_, Some('z')) => self.pending_shortcut = Some(shortcut::Shortcut::Undo),
                    (_, Some('n')) => self.file_action(FileAction::New),
                    (_, Some('o')) => self.file_action(FileAction::Open),
                    (_, Some('s')) if modifiers.shift => self.file_action(FileAction::SaveAs),
                    (_, Some('s')) => self.file_action(FileAction::Save),
                    (_, Some('y')) if !cfg!(target_os = "macos") => {
                        self.pending_shortcut = Some(shortcut::Shortcut::Redo)
                    }
                    // Cmd+, or Ctrl+, with no Shift: on a French layout,
                    // Shift with the comma key types `?`, which is the help
                    // key (ui-layer.md, section 6, rule 13).
                    (_, Some(',')) if !modifiers.shift => self.toggle_preferences(),
                    // Cmd+I or Ctrl+I opens or closes the sidebar: a
                    // letter, so no fn key is needed (visual-system.md,
                    // The sidebar).
                    (_, Some('i')) if !modifiers.shift => self.toggle_sidebar(),
                    // Ctrl+G makes a sub-patch; with Shift it dissolves one.
                    (_, Some('g')) if modifiers.shift => {
                        self.pending_shortcut = Some(shortcut::Shortcut::DissolveSubpatch)
                    }
                    (_, Some('g')) => self.pending_shortcut = Some(shortcut::Shortcut::MakeSubpatch),
                    // Ctrl+Enter or Cmd+Enter opens the selected sub-patch.
                    (Key::Enter, _) => self.pending_shortcut = Some(shortcut::Shortcut::OpenSelected),
                    _ => {}
                }
            }
            Message::Key(kudelma_ui_core::KeyEvent::Pressed {
                key,
                modifiers,
                repeat: false,
                ..
            }) if modifiers.none()
                && self.part_focus().is_none()
                && matches!(key, kudelma_ui_core::Key::Character(c) if c.eq_ignore_ascii_case(&'m')) =>
            {
                self.choose_map(None);
            }
            Message::Key(_) => {}
        }
    }

    /// Space: flips the Transport's Run toggle, as a click on it does
    /// (clock.md, Controls live on the Transport module). While a cable
    /// drives `run`, the input decides, so Space changes nothing. Without a
    /// Transport, it starts or stops the engine's transport directly.
    fn toggle_run(&mut self) {
        if self.rig.midi.following_clock.is_some() {
            return;
        }
        let Some((transport, index)) = transport_run(&self.session.controller) else {
            let running = !self.session.controller.transport().running;
            if let Err(e) = self.session.controller.set_running(running) {
                self.alerts.warn(e.to_string());
            }
            return;
        };
        if run_is_driven(&self.session.controller) {
            self.alerts
                .warn("Run follows the cable on the Transport's run input".to_string());
            return;
        }
        let on = self
            .session
            .controller
            .graph()
            .node(transport)
            .is_some_and(|n| n.params[index] >= 0.5);
        self.set_param(transport.0, index, if on { 0.0 } else { 1.0 });
    }

    /// Before a commit: when the cable on the Transport's `run` input is
    /// gone, the transport stays as the input left it, and the Run toggle
    /// takes that state, so it shows the truth and works again.
    fn keep_run_state(&mut self) {
        let driven = run_is_driven(&self.session.controller);
        if self.rig.midi.following_clock.is_none()
            && self.session.run_driven
            && !driven
            && let Some((transport, index)) = transport_run(&self.session.controller)
            && let Some(running) = transport_running(&self.session.controller)
        {
            let value = if running { 1.0 } else { 0.0 };
            if self
                .session
                .controller
                .graph()
                .node(transport)
                .is_some_and(|n| n.params[index] != value)
            {
                self.set_param(transport.0, index, value);
            }
        }
        self.session.run_driven = driven;
    }
}

/// Inspector help text, shown with nothing selected. It lists every canvas
/// gesture and shortcut (#16), so keep it in step with `PatchCanvas::handle`
/// and the key handling in `kudelma-canvas/src/widget/input.rs` and `panel_input.rs`.
pub(crate) const HELP: &str = "Double-click or right-click empty canvas to open the module browser there.\n\
Drag from a port to patch a cable. Drag a connected input to move or remove its cable.\n\
Drag tiles to move them. They land on the nearest free place, never on another tile, and Escape puts them back. Shift-click or drag a box to select several. Cmd/Ctrl+A selects all.\n\
Delete or Backspace removes the selection.\n\
Drag a knob up or down; Shift for fine steps; double-click resets it.\n\
Tab and Shift-Tab select modules in reading order. Enter focuses the selected module's first control.\n\
With a control focused, Tab moves between controls and arrow keys change values. Enter or a digit starts typing a value on a knob, fader, or number. Space or Enter opens a list, and acts on a toggle or button.\n\
On a curve, Enter goes in to its points. Left and Right choose a point or a line, and Enter grabs it. On a point, C turns it smooth or into a corner, and Delete removes it.\n\
Escape clears control focus, then the selection. With a module selected and no control focused, arrow keys move it, past any tile in the way.\n\
While a patch or a library item is being checked, Escape cancels the check. An open menu, a field, or a selection takes Escape first.\n\
Right-drag or two-finger scroll to pan. Wheel or Cmd/Ctrl-scroll to zoom.\n\
F1, or Cmd/Ctrl+/, opens help for the selected module, or this page.\n\
Shift+F10, the menu key, or Alt+Enter (Option+Return) opens the selected module's menu.\n\
Ctrl+Tab and Ctrl+Shift+Tab, or F6 and Shift+F6, move between the canvas, the Panel pane (while it is open), the sidebar (while it is open), and the toolbar.\n\
Cmd/Ctrl+I opens or closes the sidebar.\n\
M cycles the patch map. O opens the Outline. The bracket keys follow a cable, and Cmd/Ctrl+[ goes back.\n\
Right-click an output or a cable to add a scope or a meter fed by it.\n\
Click a modulation badge to pin its lines; click again or press Escape to hide them.\n\
Cmd/Ctrl+C copies, X cuts, V pastes at the pointer, and D duplicates the selection.\n\
Cmd/Ctrl+Z undoes, and Cmd/Ctrl+Shift+Z redoes.\n\
Cmd/Ctrl+G makes a sub-patch of the selection; Cmd/Ctrl+Shift+G dissolves the selected one.\n\
Double-click a sub-patch's header, or press Cmd/Ctrl+Enter with it selected, to open it. Escape with nothing selected goes back up; so does a name in the breadcrumb bar.\n\
MIDI learn: click a control, then move a knob on your controller. Escape ends it.";

#[cfg(test)]
mod tests;
