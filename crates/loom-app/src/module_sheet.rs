//! `loom-app --module-sheet`: one labelled picture of a module's states, for
//! a person who checks how it looks (`docs/design/visual-system.md`, One
//! module at a time). Nothing compares these pictures.
//!
//! This file says what the sheet holds: the cells, the patch and the pose of
//! each, and where each one goes. It needs no GPU. [`draw`] draws them.

use crate::module_view::{self, MODULE, sources};
use crate::preferences::ReducedMotion;
use crate::{App, Loaded, Source, clock::Clock, motion, param, settings};
use loom_canvas::{
    Camera, CanvasDrawing, CanvasInput, CanvasModel, DEFAULT_ZOOM, FaceLayout, FrameCache, Moment, Opening, PortRef,
    READABLE_ZOOM, Still, TARGET,
};
use loom_core::{DbSpan, EngineConfig, ModuleDescriptor, ParamSpec, WidgetKind};
use loom_modules::lfo::LFO;
use loom_patch::{NoLibrary, Patch, PatchModulation, PatchModule};
use loom_style::measure::Vision;
use loom_ui_core::{Event, Point, PointerButton, PointerEvent, Rect, Size, TextMeasure, Vector};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod cases;
mod draw;

/// How far the dragged cell moves its handle from where it pressed, in
/// logical pixels: right and up, so a handle with two axes moves on both,
/// and partway, so it stays inside the face.
const DRAG: Vector = Vector::new(40.0, -20.0);

/// The rate the test run plays at.
const SAMPLE_RATE: f32 = 48_000.0;
/// How many frames the test run plays: 1.1 seconds, so an envelope is in the
/// middle of a note.
const RUN: usize = 52_800;
/// How many frames a cell with nothing to play runs: a quarter of a second.
/// With no run at all, nothing is measured, so a ring has no hand and a face
/// says no reading, which the running app never shows.
const STILL: usize = 12_000;
/// How deep each assignment of the Modulated cell goes.
const DEPTH: f32 = 0.25;
/// How far below the Reduced step's edge the Header and jacks cell is.
const HEADER_SHARE: f32 = 0.75;
/// How many even steps each parameter's text is tried at.
const TEXT_STEPS: u16 = 256;
/// The most cells in a row.
const COLUMNS: usize = 3;

/// The command-line options for the sheet.
///
/// No implicit group: `screenshot::Options` already uses the name.
#[derive(clap::Args, Debug, Clone, Default)]
#[group(skip)]
pub struct Options {
    /// For developers: with --module, draw a picture of the module's states
    /// and exit, without a window, audio, or MIDI. PATH is a PNG file, or a
    /// folder with --module all.
    #[arg(
        long,
        value_name = "PATH",
        requires = "module",
        group = "scaled",
        conflicts_with_all = ["dump_ui", "drive", "measuring", "control", "control_script", "record"]
    )]
    pub module_sheet: Option<PathBuf>,
}

/// Draws the sheets the command line asks for.
pub fn run(args: &crate::Args, path: &Path) -> Result<(), String> {
    let modules: Vec<&'static ModuleDescriptor> = match args.module_view.module.as_deref() {
        Some(module_view::ALL) => {
            if path.exists() && !path.is_dir() {
                return Err(format!("{} is a file: --module all needs a folder", path.display()));
            }
            std::fs::create_dir_all(path).map_err(|e| format!("cannot make {}: {e}", path.display()))?;
            crate::registry(args.test_modules).browsable().collect()
        }
        Some(id) => {
            if path.is_dir() {
                return Err(format!("{} is a folder: one module needs a PNG file", path.display()));
            }
            vec![module_view::find(id, args.test_modules)?]
        }
        None => return Err("--module-sheet needs --module".to_string()),
    };
    let mut pen = draw::Pen::new(args.view.scale)?;
    let all = args.module_view.module.as_deref() == Some(module_view::ALL);
    for module in modules {
        let file = if all {
            path.join(file_name(module))
        } else {
            path.to_path_buf()
        };
        let mut sheet = Sheet::new(module, RUN, &mut *pen.text())?;
        pen.draw(&mut sheet, &file)?;
        if all {
            println!("{}", file.display());
        }
    }
    Ok(())
}

/// The name of a module's sheet in a folder: its ID with no version.
fn file_name(module: &ModuleDescriptor) -> String {
    format!("{}.png", module.id)
}

/// What a cell's module shows besides its values: what holds the pointer or
/// the keys.
#[derive(Debug, Clone, Copy, Default)]
struct Pose {
    /// The module is selected.
    selected: bool,
    /// The tile itself has the focus ring.
    tile: bool,
    /// The port the keys are on.
    port: Option<PortRef>,
    /// The widget the keys are on.
    widget: Option<usize>,
    /// The handle the keys are on, inside a face.
    handle: Option<usize>,
    /// The cell the keys are on, inside a step grid, as (lane, step).
    cell: Option<(usize, usize)>,
    /// The widget the pointer rests on, with its hover text.
    hover: Option<usize>,
    /// The focused select list's list is open, as after Enter.
    open: bool,
    /// The face handle the pointer rests on, by widget and handle, with
    /// its hover text.
    hover_handle: Option<(usize, usize)>,
}

/// One picture on the sheet.
#[derive(Debug, Clone)]
struct Cell {
    /// What it shows, in words.
    label: String,
    /// Which of the sheet's patches it shows.
    patch: usize,
    /// Its zoom.
    zoom: f32,
    /// Its pose.
    pose: Pose,
    /// The vision it is drawn in.
    vision: Vision,
    /// The canvas mid-drag that draws it, by its index in the sheet's
    /// drags: a handle pressed and moved, not let go.
    drag: Option<usize>,
    /// The face's size in grid units, as a designed panel gives it, in
    /// place of its own: a face near its smallest.
    face_units: Option<(u8, u8)>,
}

impl Cell {
    /// A cell with the plain pose, at 100%.
    fn new(label: impl Into<String>, patch: usize) -> Self {
        Self {
            label: label.into(),
            patch,
            zoom: 1.0,
            pose: Pose::default(),
            vision: Vision::Normal,
            drag: None,
            face_units: None,
        }
    }

    /// The cell at this zoom.
    fn at(mut self, zoom: f32) -> Self {
        self.zoom = zoom;
        self
    }

    /// The cell in this pose.
    fn posed(mut self, pose: Pose) -> Self {
        self.pose = pose;
        self
    }

    /// The cell with its face this many grid units wide and high.
    fn face_sized(mut self, units: (u8, u8)) -> Self {
        self.face_units = Some(units);
        self
    }
}

/// A parameter's value with the widest text.
#[derive(Debug, Clone, PartialEq)]
struct Widest {
    /// The parameter, by index.
    param: usize,
    /// The value.
    value: f32,
    /// Its text.
    words: String,
    /// How wide that text is, in logical pixels.
    width: f32,
}

/// A module's sheet: its cells, and the patches they show.
pub(crate) struct Sheet {
    /// The module.
    module: &'static ModuleDescriptor,
    /// The widest text of each parameter that is no mode and no held button.
    widest: Vec<Widest>,
    /// The patches, each in an app of its own.
    patches: Vec<App>,
    /// The cells, in order.
    cells: Vec<Cell>,
    /// The canvases of the dragged cells, each holding its drag.
    drags: Vec<CanvasInput>,
}

impl Sheet {
    /// The sheet of a module, with its driven patches run for `frames`
    /// frames, and text measured with `text`.
    pub(crate) fn new(
        module: &'static ModuleDescriptor,
        frames: usize,
        text: &mut dyn TextMeasure,
    ) -> Result<Self, String> {
        let modes = modes(module);
        let free = |index: &usize| !modes.contains(index) && !module.params[*index].is_transient();
        let mut sheet = Self {
            module,
            widest: (0..module.params.len())
                .filter(free)
                .map(|index| widest(module, index, text))
                .collect(),
            patches: Vec::new(),
            cells: Vec::new(),
            drags: Vec::new(),
        };
        let plain = sheet.add(module_view::hollow(module), frames)?;
        sheet.add_steps(plain);
        sheet.add_poses(plain, frames)?;
        sheet.add_values(frames)?;
        sheet.add_cases(frames)?;
        sheet.add_small_faces(plain);
        sheet.add_driven(frames)?;
        sheet.add_attributes(plain, frames)?;
        Ok(sheet)
    }

    /// Opens a patch, runs its engine for a moment, [`STILL`] or `frames` if
    /// that is less, and gives its index.
    fn add(&mut self, patch: Patch, frames: usize) -> Result<usize, String> {
        let mut app = open(patch, ReducedMotion::Off)?;
        app.run_engine(frames.min(STILL));
        self.patches.push(app);
        Ok(self.patches.len() - 1)
    }

    /// Opens a patch, plays it for `frames` frames, with the MIDI message the
    /// module reads, and gives its index.
    fn add_played(&mut self, patch: Patch, frames: usize) -> Result<usize, String> {
        let mut app = open(patch, ReducedMotion::Off)?;
        app.play_midi_to(self.module);
        app.run_engine(frames);
        self.patches.push(app);
        Ok(self.patches.len() - 1)
    }

    /// The close cell and the steps of the level of detail.
    fn add_steps(&mut self, plain: usize) {
        let mut close = Camera::default();
        if let Some(Opening::Fit { tile, least, most }) = module_view::fit(&self.patches[plain].session.scene) {
            close.fit_between(tile, crate::screenshot::CANVAS, least, most);
        }
        let close = close.zoom;
        let percent = |zoom: f32| format!("{:.0}%", zoom * 100.0);
        let header = READABLE_ZOOM * HEADER_SHARE;
        self.cells.extend([
            Cell::new(format!("Close, {}", percent(close)), plain).at(close),
            Cell::new("100%", plain),
            Cell::new(format!("Default zoom, {}", percent(DEFAULT_ZOOM)), plain).at(DEFAULT_ZOOM),
            Cell::new(format!("Reduced, {}", percent(READABLE_ZOOM)), plain).at(READABLE_ZOOM),
            Cell::new(format!("Header and jacks, {}", percent(header)), plain).at(header),
        ]);
    }

    /// The cells with the pointer or the keys on a part.
    fn add_poses(&mut self, plain: usize, frames: usize) -> Result<(), String> {
        let focused = Pose {
            selected: true,
            ..Pose::default()
        };
        let first = self.controls().next();
        if let Some(widget) = first {
            let label = format!("{} hover text", self.widget_name(widget));
            self.cells.push(Cell::new(label, plain).posed(Pose {
                hover: Some(widget),
                ..Pose::default()
            }));
        }
        // The first curve, with its words in its hover text, as its node
        // says them (panel-widgets.md, Curve, Screen reader).
        let curve = (self.module.panel.widgets.iter()).position(|w| matches!(w.kind, WidgetKind::Curve { .. }));
        if let Some(widget) = curve {
            let slot = self.module.panel.widgets[widget].bind();
            let label = (self.module.data.iter())
                .find(|spec| spec.name == slot)
                .map_or(slot, |spec| spec.label);
            self.cells
                .push(Cell::new(format!("{label} hover text"), plain).posed(Pose {
                    hover: Some(widget),
                    ..Pose::default()
                }));
        }
        // Where every control is a mode or a button, the first one, as it comes.
        let widest = self.widest_control(|_| true).map(|(widget, wide)| {
            let label = format!("{} focused, widest text {}", self.widget_name(widget), wide.words);
            (widget, label, vec![(wide.param, wide.value)])
        });
        let as_it_comes = || Some((first?, format!("{} focused", self.widget_name(first?)), Vec::new()));
        if let Some((widget, label, values)) = widest.or_else(as_it_comes) {
            let patch = self.add(with_values(self.module, &values), frames)?;
            self.cells.push(Cell::new(label, patch).posed(Pose {
                widget: Some(widget),
                ..focused
            }));
        }
        // Each handle shown, with the keys on it, and then pressed and
        // moved partway. A face with one handle has no inside: the face
        // itself has the keys.
        if let Some((widget, shown)) = self.face_handles() {
            let inside = shown.len() > 1;
            let named = |words: &str, handle: usize| {
                if inside {
                    format!("{words}: {}", self.handle_name(widget, handle))
                } else {
                    words.to_string()
                }
            };
            let labels: Vec<(usize, String, String)> = shown
                .iter()
                .map(|&h| (h, named("Face handle focused", h), named("Face handle dragged", h)))
                .collect();
            for (handle, label, _) in &labels {
                self.cells.push(Cell::new(label.clone(), plain).posed(Pose {
                    widget: Some(widget),
                    handle: inside.then_some(*handle),
                    ..focused
                }));
            }
            for (handle, _, label) in labels {
                let patch = self.add(module_view::hollow(self.module), frames)?;
                let cell = Cell::new(label, patch).posed(Pose {
                    widget: Some(widget),
                    handle: inside.then_some(handle),
                    ..focused
                });
                self.add_dragged(cell, widget, handle)?;
            }
        }
        // A step grid's cell with the keys on it, in view, so its focus ring
        // shows against the cells and the scrollbar.
        if let Some(grid) = self
            .module
            .panel
            .widgets
            .iter()
            .position(|w| matches!(w.kind, WidgetKind::Grid { .. }))
        {
            self.cells.push(Cell::new("Step grid cell focused", plain).posed(Pose {
                widget: Some(grid),
                cell: Some((0, 1)),
                ..focused
            }));
        }
        if let Some((port, name)) = self.first_port() {
            self.cells
                .push(Cell::new(format!("{name} port focused"), plain).posed(Pose {
                    port: Some(port),
                    ..focused
                }));
        }
        self.cells
            .push(Cell::new("Selected and focused", plain).posed(Pose { tile: true, ..focused }));
        Ok(())
    }

    /// The cells with other values, and the Modulated cell.
    fn add_values(&mut self, frames: usize) -> Result<(), String> {
        let module = self.module;
        let free = || self.widest.iter().map(|wide| wide.param);
        let least: Vec<_> = free().map(|index| (index, module.params[index].min)).collect();
        let most: Vec<_> = free().map(|index| (index, module.params[index].max)).collect();
        let widest: Vec<_> = self.widest.iter().map(|wide| (wide.param, wide.value)).collect();
        if !least.is_empty() {
            let patch = self.add(with_values(module, &least), frames)?;
            self.cells.push(Cell::new("Every control at minimum", patch));
            let patch = self.add(with_values(module, &most), frames)?;
            self.cells.push(Cell::new("Every control at maximum", patch));
        }
        for mode in modes(module) {
            let spec = &module.params[mode];
            for value in choices(spec) {
                let patch = self.add(with_values(module, &[(mode, value)]), frames)?;
                let default = if value == spec.default { " (default)" } else { "" };
                let label = format!("{}: {}{default}", spec.label, param::format(spec, value));
                self.cells.push(Cell::new(label, patch));
            }
        }
        // Without the keys on it, only such a control shows its text.
        let shown = self.widest_control(|kind| matches!(kind, WidgetKind::Number | WidgetKind::Select));
        if let Some((widget, wide)) = shown {
            let name = self.widget_name(widget);
            let label = format!("Every control at its widest text: {name} {}", wide.words);
            let patch = self.add(with_values(module, &widest), frames)?;
            self.cells.push(Cell::new(label, patch));
        }
        if let Some(patch) = modulated(module) {
            let patch = self.add_played(patch, frames)?;
            self.cells.push(Cell::new("Every control modulated", patch));
        }
        Ok(())
    }

    /// The driven cells, and the three visions of the first.
    fn add_driven(&mut self, frames: usize) -> Result<(), String> {
        let full = self.add_played(module_view::driven(self.module), frames)?;
        let driven = Cell::new("Driven", full);
        self.cells.push(driven.clone());
        if moves(self.module) {
            let mut app = open(module_view::driven(self.module), ReducedMotion::On)?;
            play_reduced(&mut app, self.module, frames, || ());
            self.patches.push(app);
            let patch = self.patches.len() - 1;
            self.cells.push(Cell::new("Driven, with reduced motion", patch));
        }
        for vision in [Vision::Protanopia, Vision::Deuteranopia, Vision::Tritanopia] {
            self.cells.push(Cell {
                label: format!("Driven, seen with {}", format!("{vision:?}").to_lowercase()),
                vision,
                ..driven.clone()
            });
        }
        Ok(())
    }

    /// For each step grid with an attribute picker: a driven cell for each
    /// attribute view past Value, its steps holding attributes, and the
    /// picker with its list open (panel-widgets.md, Step grid, Step
    /// attributes).
    fn add_attributes(&mut self, plain: usize, frames: usize) -> Result<(), String> {
        let module = self.module;
        for (picker, widget) in module.panel.widgets.iter().enumerate() {
            let Some(slot) = widget.shows_grid().and_then(|name| module.data_index(name)) else {
                continue;
            };
            let (caption, _) = crate::data_widgets::picker_words();
            for attribute in loom_canvas::GridAttribute::ALL.into_iter().skip(1) {
                let mut app = open(module_view::driven(module), ReducedMotion::Off)?;
                mark_attributes(&mut app, slot);
                app.pick_app_list(MODULE, picker, attribute.index(), 0);
                app.play_midi_to(module);
                app.run_engine(frames);
                self.patches.push(app);
                let label = format!("Driven, showing {}", attribute.name());
                self.cells.push(Cell::new(label, self.patches.len() - 1));
            }
            self.cells
                .push(Cell::new(format!("{caption} list open"), plain).posed(Pose {
                    selected: true,
                    widget: Some(picker),
                    open: true,
                    ..Pose::default()
                }));
        }
        Ok(())
    }

    /// The controls that show at default values, as widget indices.
    fn controls(&self) -> impl Iterator<Item = usize> + '_ {
        let module = self.module;
        let values = module.default_params();
        module
            .panel
            .widgets
            .iter()
            .enumerate()
            .filter(move |(_, widget)| {
                widget.is_control()
                    && module
                        .param_index(widget.bind())
                        .is_some_and(|i| module.is_shown(i, &values))
            })
            .map(|(index, _)| index)
    }

    /// A widget's name: its parameter's label.
    fn widget_name(&self, widget: usize) -> &'static str {
        self.module
            .param_index(self.module.panel.widgets[widget].bind())
            .map_or("Control", |index| self.module.params[index].label)
    }

    /// The control of these kinds whose text can be the widest, and that
    /// text. A mode or a held button keeps its value, so it has none.
    fn widest_control(&self, kinds: impl Fn(&WidgetKind) -> bool) -> Option<(usize, &Widest)> {
        let mut best: Option<(usize, &Widest)> = None;
        for widget in self.controls() {
            let spec = &self.module.panel.widgets[widget];
            let param = self.module.param_index(spec.bind());
            let wide = self.widest.iter().find(|wide| Some(wide.param) == param);
            if let Some(wide) = wide
                && kinds(&spec.kind)
                && best.is_none_or(|(_, most)| wide.width > most.width)
            {
                best = Some((widget, wide));
            }
        }
        best
    }

    /// The first face with a handle, and the handles it shows at default
    /// values, in handle order.
    fn face_handles(&self) -> Option<(usize, Vec<usize>)> {
        let values = self.module.default_params();
        self.module.panel.widgets.iter().enumerate().find_map(|(widget, spec)| {
            let handles = spec.face_spec()?.handles;
            let shown: Vec<usize> = (0..handles.len())
                .filter(|&h| {
                    self.module
                        .param_index(handles[h].along)
                        .is_some_and(|i| self.module.is_shown(i, &values))
                })
                .collect();
            (!shown.is_empty()).then_some((widget, shown))
        })
    }

    /// A handle's name: the label of the parameter it moves along.
    fn handle_name(&self, widget: usize, handle: usize) -> &'static str {
        let face = self.module.panel.widgets[widget].face_spec();
        face.and_then(|face| face.handles.get(handle))
            .and_then(|h| self.module.param_index(h.along))
            .map_or("Handle", |index| self.module.params[index].label)
    }

    /// The face handle that moves the parameter `name`, along or across,
    /// as its face's widget and its index.
    fn handle_of(&self, name: &str) -> Option<(usize, usize)> {
        self.module.panel.widgets.iter().enumerate().find_map(|(widget, spec)| {
            let handles = spec.face_spec()?.handles;
            let handle = handles.iter().position(|h| h.along == name || h.across == Some(name))?;
            Some((widget, handle))
        })
    }

    /// The first port: an input, or else an output, and its label.
    fn first_port(&self) -> Option<(PortRef, &'static str)> {
        let port = |output| PortRef {
            module: MODULE,
            output,
            index: 0,
        };
        let input = self.module.inputs.first().map(|spec| (port(false), spec.label));
        input.or_else(|| self.module.outputs.first().map(|spec| (port(true), spec.label)))
    }

    /// The size of a cell, in whole logical pixels: the tile at its zoom,
    /// and the room its rings and jacks need. A cell with hover text is wide
    /// enough for the widest one, so the text is not squeezed.
    fn size(&self, cell: &Cell) -> Size {
        let tile = self.tile(cell);
        let room = 2.0 * room(cell.zoom);
        let hover = &crate::canvas::canvas_style().canvas.hover;
        let least = if cell.pose.hover.is_some() {
            hover.max_width + 2.0 * hover.gap
        } else {
            0.0
        };
        Size::new(
            (tile.width * cell.zoom + room).max(least).ceil(),
            (tile.height * cell.zoom + room).ceil(),
        )
    }

    /// The module's tile in a cell, in world coordinates.
    fn tile(&self, cell: &Cell) -> Rect {
        self.patches[cell.patch]
            .session
            .scene
            .module(MODULE)
            .expect("the sheet's patches hold the module")
            .bounds()
    }

    /// What the canvas draws in a cell, for a screen of this scale.
    fn drawing(&mut self, cell: &Cell, scale: f32) -> CanvasDrawing {
        self.pose(cell, scale, |input, model, bounds| {
            input.drawing(model, bounds, &FrameCache::default())
        })
    }

    /// Poses a cell, and gives the canvas, its model, and its place to
    /// `then`. No cell shows the patch map, which would show the sources.
    fn pose<T>(&mut self, cell: &Cell, scale: f32, then: impl FnOnce(&CanvasInput, &CanvasModel<'_>, Rect) -> T) -> T {
        let (still, bounds) = self.still(cell);
        let app = &mut self.patches[cell.patch];
        // A face of another size: the cell draws a scene of the module
        // alone, its face given that size, and puts the patch's back.
        let sized = cell.face_units.and_then(|units| {
            let mut module = app.session.scene.module(MODULE)?.clone();
            let face = module.panel.widgets.iter_mut().find(|w| w.face().is_some())?;
            face.given_size = Some(units);
            Some(loom_canvas::Scene::new(vec![module], Vec::new()))
        });
        let kept = sized.map(|scene| std::mem::replace(&mut app.session.scene, scene));
        let posed = Self::posed_with(app, cell, (still, bounds), scale, &self.drags, then);
        if let Some(scene) = kept {
            self.patches[cell.patch].session.scene = scene;
        }
        posed
    }

    /// As [`Self::pose`], on the app as it is now.
    fn posed_with<T>(
        app: &mut App,
        cell: &Cell,
        (still, bounds): (Still, Rect),
        scale: f32,
        drags: &[CanvasInput],
        then: impl FnOnce(&CanvasInput, &CanvasModel<'_>, Rect) -> T,
    ) -> T {
        app.window_scale = scale;
        let model = app
            .canvas_model()
            .overview(None)
            .focused_tile(cell.pose.tile.then_some(MODULE))
            .focused_port(cell.pose.port)
            .still(still);
        match cell.drag {
            Some(drag) => then(&drags[drag], &model, bounds),
            None => {
                let input = CanvasInput::still(&model, still, app.clock.now());
                then(&input, &model, bounds)
            }
        }
    }

    /// How a cell starts, and its place: its camera, and what has the keys
    /// and the pointer. It selects the module when the pose says so.
    fn still(&mut self, cell: &Cell) -> (Still, Rect) {
        let tile = self.tile(cell);
        let bounds = Rect::new(Point::ORIGIN, self.size(cell));
        let pose = cell.pose;
        let app = &mut self.patches[cell.patch];
        app.session.selection = pose.selected.then_some(MODULE).into_iter().collect();
        // The tile is in the middle of its cell.
        let side = |cell: f32, tile: f32, zoom: f32| (cell / zoom - tile) / 2.0;
        let still = Still {
            camera: Camera {
                origin: Point::new(
                    tile.x - side(bounds.width, tile.width, cell.zoom),
                    tile.y - side(bounds.height, tile.height, cell.zoom),
                ),
                zoom: cell.zoom,
            },
            focus: pose.widget.map(|widget| (MODULE, widget)),
            handle: pose.handle,
            cell: pose.cell,
            pointer: pose
                .hover
                .and_then(|widget| app.session.scene.module(MODULE)?.widget_bounds(widget))
                .map(|bounds| bounds.center())
                .or_else(|| {
                    pose.hover_handle
                        .and_then(|(widget, handle)| handle_point(app, widget, handle))
                }),
            hover_text: pose.hover.is_some() || pose.hover_handle.is_some(),
            open: pose.open,
            ..Still::default()
        };
        (still, bounds)
    }

    /// Adds a cell whose canvas has pressed a face handle and moved it by
    /// [`DRAG`] without letting go, through the canvas's own input, as a
    /// player's pointer does. What the drag sets reaches the cell's patch,
    /// so the handle and its twin show where the drag took them.
    fn add_dragged(&mut self, mut cell: Cell, widget: usize, handle: usize) -> Result<(), String> {
        let (still, bounds) = self.still(&cell);
        let app = &mut self.patches[cell.patch];
        let at = handle_point(app, widget, handle)
            .map(|world| still.camera.to_screen(world))
            .ok_or_else(|| format!("{}: handle {handle} is not on the face", self.module.id))?;
        let now = app.clock.now();
        let moment = |pointer| Moment {
            pointer: Some(pointer),
            bounds,
            now,
        };
        let (input, events) = {
            let model = app.canvas_model().overview(None).still(still);
            let mut input = CanvasInput::still(&model, still, now);
            let mut events = Vec::new();
            for (event, pointer) in [
                (PointerEvent::Moved, at),
                (PointerEvent::Pressed(PointerButton::Left), at),
                (PointerEvent::Moved, at + DRAG),
            ] {
                events.extend(input.handle(&model, &Event::Pointer(event), moment(pointer)).events);
            }
            (input, events)
        };
        for event in events {
            app.canvas_event(event);
        }
        self.drags.push(input);
        cell.drag = Some(self.drags.len() - 1);
        self.cells.push(cell);
        Ok(())
    }

    /// A taps face near its smallest, as a designed panel can give it: the
    /// grid's sizes on each side of where its readouts go, 120 × 64 px for
    /// one row and one row's height more for each row past it
    /// (module-faces.md, The taps face, Readouts). The grid has no 56 or
    /// 64 px, so these are 120 × 60, the smallest a taps face can be on
    /// a panel, and the smallest with its readouts: 120 × 75 for one row,
    /// and 120 × 90 for the Delay's two.
    fn add_small_faces(&mut self, plain: usize) {
        let taps = self
            .module
            .panel
            .widgets
            .iter()
            .filter_map(|widget| widget.face_spec())
            .any(|face| face.kind == loom_core::FaceKind::Taps);
        if !taps {
            return;
        }
        let columns = (loom_style::DARK.faces.min.taps[0] / loom_canvas::GRID).ceil() as u8;
        let readout_rows = self
            .module
            .face()
            .map_or(1, |(_, face)| crate::faces::readout_rows(self.module, face, columns));
        let tall = loom_style::DARK.faces.min.taps_readouts[1]
            + f32::from(readout_rows.saturating_sub(1)) * loom_style::DARK.faces.readout_row;
        let with = (tall / loom_canvas::GRID).ceil() as u8;
        for (rows, words) in [(4, "no readouts"), (with, "its readouts")] {
            let size = (
                f32::from(columns) * loom_canvas::GRID,
                f32::from(rows) * loom_canvas::GRID,
            );
            let label = format!("Face {:.0} × {:.0} px: {words}", size.0, size.1);
            self.cells.push(Cell::new(label, plain).face_sized((columns, rows)));
        }
    }

    /// The module's own cases ([`cases`]), each in a patch of its own.
    fn add_cases(&mut self, frames: usize) -> Result<(), String> {
        for case in cases::of(self.module.id) {
            let patch = with_case(self.module, case)?;
            let patch = if case.assigned.is_some() {
                self.add_played(patch, frames)?
            } else {
                self.add(patch, frames)?
            };
            let handle = |name: Option<&str>| match name {
                Some(name) => self
                    .handle_of(name)
                    .map(Some)
                    .ok_or_else(|| format!("{}: case \"{}\": no handle moves {name}", self.module.id, case.label)),
                None => Ok(None),
            };
            let focus = handle(case.focus)?;
            let hover = handle(case.hover)?;
            // As on the focused cells: a face of one handle has no inside.
            let inside = |widget: usize| {
                self.module.panel.widgets[widget]
                    .face_spec()
                    .is_some_and(|face| face.handles.len() > 1)
            };
            let cell = Cell::new(case.label, patch).posed(Pose {
                selected: focus.is_some(),
                widget: focus.map(|(widget, _)| widget),
                handle: focus.and_then(|(widget, handle)| inside(widget).then_some(handle)),
                hover_handle: hover,
                ..Pose::default()
            });
            self.cells.push(match case.zoom {
                Some(zoom) => cell.at(zoom),
                None => cell,
            });
        }
        Ok(())
    }

    /// The header's lines: the ID and version, the scale and the commit when
    /// it is known, and what a screen reader says of the face at default
    /// values.
    fn header(&self, scale: f32, commit: Option<&str>) -> Vec<String> {
        let mut lines = vec![
            format!("{}: {}", self.module.name, self.module.kind()),
            match commit {
                Some(commit) => format!("Scale {scale}, commit {commit}"),
                None => format!("Scale {scale}"),
            },
        ];
        let face = self.module.panel.widgets.iter().position(|w| w.face_spec().is_some());
        let spoken = face.and_then(|widget| self.patches.first()?.session.values.face_text(MODULE, widget));
        lines.push(format!("Spoken: {}", spoken.unwrap_or("none")));
        lines
    }
}

/// The room round a tile for its rings and jacks at a zoom, in logical
/// pixels.
fn room(zoom: f32) -> f32 {
    TARGET * zoom.max(1.0)
}

/// Opens a patch as `--dump-ui` does, with this motion whatever the system
/// says.
fn open(patch: Patch, motion: ReducedMotion) -> Result<App, String> {
    let config = EngineConfig::with_sample_rate(SAMPLE_RATE);
    // The caller has checked that the module may be drawn, so the test
    // modules can load.
    let loaded = Loaded::read_now(config, true, Source::Recovered(Box::new(patch)), &NoLibrary)?;
    loaded.log();
    let mut rig = settings::Rig::empty();
    let mut preferences = rig.store.saved().clone();
    preferences.reduced_motion = motion;
    // The store has no file, so it only keeps the choice for this run.
    let _ = rig.store.save(preferences);
    let args = <crate::Args as clap::Parser>::parse_from(["loom-app"]);
    Ok(App::assemble(
        Err("headless".to_string()),
        SAMPLE_RATE,
        loaded,
        1,
        &args,
        rig,
        false,
    ))
}

/// Plays a patch's engine in slices of one reduced-motion step, on a clock
/// that moves by each slice. So the marks that step every 250 ms show the
/// same values however long the computer takes. Calls `after` after each
/// slice.
fn play_reduced(app: &mut App, module: &ModuleDescriptor, frames: usize, mut after: impl FnMut()) {
    app.clock = Clock::stepped(Instant::now());
    app.follow_motion();
    app.play_midi_to(module);
    let step = (motion::STEP.as_secs_f32() * SAMPLE_RATE) as usize;
    let mut run = app.start_run(frames);
    let mut left = frames;
    while left > 0 {
        let slice = left.min(step);
        app.run_slice(&mut run, slice);
        after();
        app.clock.advance(Duration::from_secs_f32(slice as f32 / SAMPLE_RATE));
        left -= slice;
        if left > 0 {
            app.show_run(&run);
        }
    }
    app.finish_run(run);
}

/// Gives the first 8 steps of every lane but a chord lane of the pattern
/// in `slot` of the app's module a mix of attributes: every other gate on,
/// chances of 1, 0.5, 0.25, and 0.75, repeats of 1 to 4, and an accent on
/// every third step. So each attribute view shows on and off gates, set
/// and default.
fn mark_attributes(app: &mut App, slot: usize) {
    use loom_core::{ModuleId, Pattern, SlotData, Step};
    let module = ModuleId(MODULE);
    // A slot at its empty default starts from an empty pattern.
    let pattern = match app
        .session
        .controller
        .graph()
        .node(module)
        .and_then(|node| node.data(slot))
    {
        Some(SlotData::Pattern(pattern)) => (**pattern).clone(),
        None | Some(SlotData::Empty) => Pattern::empty(),
        Some(_) => return,
    };
    let descriptor = app.session.controller.graph().node(module).map(|node| node.descriptor);
    let Some(slot_spec) = descriptor.and_then(|d| d.data.get(slot)) else {
        return;
    };
    let loom_core::DataKind::Pattern(spec) = slot_spec.kind else {
        return;
    };
    let chances = [1.0, 0.5, 0.25, 0.75];
    let mut marked = pattern;
    for (lane, kind) in spec.lanes.iter().enumerate() {
        if *kind == loom_core::LaneKind::Chords {
            continue;
        }
        let steps: Vec<(usize, Step)> = (0..8)
            .map(|at| {
                let step = Step {
                    on: at % 2 == 0,
                    value: 0.25 + 0.15 * (at % 4) as f32,
                    chance: chances[at % 4],
                    repeat: 1 + (at % 4) as u8,
                    accent: at % 3 == 0,
                };
                (at, step)
            })
            .collect();
        if let Some(next) = marked.with_steps(lane, &steps) {
            marked = next;
        }
    }
    // A lane keeps only what its kind holds: a value lane has no gate.
    let Some(fitted) = SlotData::Pattern(std::sync::Arc::new(marked)).fitted(slot_spec) else {
        return;
    };
    if app
        .session
        .controller
        .set_data_all(vec![(module, slot, fitted.value)])
        .is_ok()
    {
        app.refresh_values();
    }
}

/// The module with these parameter values, and no cables.
fn with_values(module: &'static ModuleDescriptor, values: &[(usize, f32)]) -> Patch {
    let mut patch = module_view::hollow(module);
    for &(index, value) in values {
        let name = module.params[index].name.to_owned();
        patch.modules[0].params.insert(name, value);
    }
    patch
}

/// The module with a case's values, tempo, and assignment.
fn with_case(module: &'static ModuleDescriptor, case: &cases::Case) -> Result<Patch, String> {
    let unknown = |what: &str| format!("{}: case \"{}\": {what}", module.id, case.label);
    let mut values = Vec::new();
    for &(name, set) in case.values {
        let index = module
            .param_index(name)
            .ok_or_else(|| unknown(&format!("no parameter {name}")))?;
        let spec = &module.params[index];
        let value = match set {
            cases::Set::Number(value) if (spec.min..=spec.max).contains(&value) => value,
            cases::Set::Number(value) => return Err(unknown(&format!("{name} {value} is out of range"))),
            cases::Set::Choice(word) => choices(spec)
                .find(|&value| param::format(spec, value) == word)
                .ok_or_else(|| unknown(&format!("{name} has no choice {word}")))?,
        };
        values.push((index, value));
    }
    let mut patch = with_values(module, &values);
    if let Some(tempo) = case.tempo {
        let transport = patch
            .modules
            .iter_mut()
            .find(|m| m.kind == loom_modules::transport::TRANSPORT.kind())
            .ok_or_else(|| unknown("no Transport to set the tempo on"))?;
        transport.params.insert("tempo".to_owned(), tempo);
    }
    if let Some(target) = case.assigned {
        module
            .param_index(target)
            .ok_or_else(|| unknown(&format!("no parameter {target}")))?;
        with_lfo(&mut patch, [target]);
    }
    if let Some((input, value)) = case.held {
        module
            .inputs
            .iter()
            .find(|port| port.name == input)
            .ok_or_else(|| unknown(&format!("no input {input}")))?;
        module_view::sources::hold(&mut patch, input, value);
    }
    Ok(patch)
}

/// Where a face's handle is, in world coordinates, as it is drawn at the
/// Full step; `None` when the widget is no face or the handle is not on it.
fn handle_point(app: &App, widget: usize, handle: usize) -> Option<Point> {
    let module = app.session.scene.module(MODULE)?;
    let face = module.panel.widgets.get(widget)?.face()?;
    let bounds = module.widget_bounds(widget)?;
    let place = *app
        .session
        .values
        .get(MODULE, widget)?
        .face
        .as_ref()?
        .handles
        .get(handle)?;
    Some(FaceLayout::new(bounds, face).handle_centre(place))
}

/// The module with an LFO on every parameter whose control takes modulation
/// ([`loom_core::control_takes_modulation`]). `None` when no control does.
fn modulated(module: &'static ModuleDescriptor) -> Option<Patch> {
    let targets: BTreeSet<&'static str> = module
        .params
        .iter()
        .filter(|spec| {
            module
                .panel
                .widgets
                .iter()
                .any(|widget| widget.binds(spec.name) && loom_core::control_takes_modulation(&widget.kind, spec))
        })
        .map(|spec| spec.name)
        .collect();
    if targets.is_empty() {
        return None;
    }
    let mut patch = module_view::hollow(module);
    with_lfo(&mut patch, targets);
    Some(patch)
}

/// Adds an LFO far from the module, assigned to each of these parameters
/// of it at depth [`DEPTH`].
fn with_lfo<'a>(patch: &mut Patch, targets: impl IntoIterator<Item = &'a str>) {
    let source = sources::FIRST;
    let mut lfo = PatchModule::new(source, LFO.kind());
    lfo.position = Some((-sources::FAR, sources::APART));
    patch.modules.push(lfo);
    patch
        .modulation
        .extend(targets.into_iter().map(|target| PatchModulation {
            source: (source, "out".to_owned()),
            target: (MODULE, target.to_owned()),
            depth: DEPTH,
            polarity: None,
            enabled: true,
        }));
}

/// The parameters that decide which controls, choices, or graph show, or
/// which span a value reads in.
fn modes(module: &ModuleDescriptor) -> Vec<usize> {
    let of_params = module.params.iter().flat_map(|spec| {
        [
            spec.options.shown_when.map(|when| when.param),
            spec.options.count_choices.map(|count| count.param),
            spec.options.shapes_graph.then_some(spec.name),
            match spec.options.db_span {
                Some(DbSpan::PerChoice { param, .. }) => Some(param),
                _ => None,
            },
        ]
    });
    let of_widgets = module.panel.widgets.iter().flat_map(|widget| {
        [
            widget.shown_when.map(|when| when.param),
            widget.face_spec().and_then(|face| face.mode),
        ]
    });
    let found: BTreeSet<usize> = of_params
        .chain(of_widgets)
        .flatten()
        .filter_map(|name| module.param_index(name))
        .collect();
    found.into_iter().collect()
}

/// Every value of a mode, which is a whole number.
fn choices(spec: &ParamSpec) -> impl Iterator<Item = f32> + use<> {
    (spec.min.round() as i32..=spec.max.round() as i32).map(|value| value as f32)
}

/// True for a module whose picture can differ with reduced motion: it has a
/// face, a light, a meter, or another live display. A shape, a step grid,
/// and an attribute picker draw what the parameters, data, and view hold,
/// which no motion setting changes.
fn moves(module: &ModuleDescriptor) -> bool {
    module
        .panel
        .widgets
        .iter()
        .any(|widget| widget.reads_display() && !matches!(widget.kind, WidgetKind::Shape { .. }))
}

/// A parameter's value with the widest text. Each different text is measured
/// once.
fn widest(module: &ModuleDescriptor, param: usize, text: &mut dyn TextMeasure) -> Widest {
    let spec = &module.params[param];
    let steps = (0..=TEXT_STEPS).map(|step| spec.denormalize(f32::from(step) / f32::from(TEXT_STEPS)));
    let values: Vec<f32> = if spec.options.choices.is_empty() {
        steps.chain([spec.min, spec.max]).collect()
    } else {
        choices(spec).collect()
    };
    let mut seen = BTreeSet::new();
    let mut best = Widest {
        param,
        value: spec.default,
        words: String::new(),
        width: 0.0,
    };
    // A value that reads in dB by a choice is measured in every choice's span.
    let texts = values.into_iter().flat_map(|value| {
        spec.each_db_span().map(move |spec| {
            let value = spec.clamp(value);
            // The text follows the range the control takes for the value.
            let ranged = spec
                .load_range(None, value)
                .map_or(spec, |(range, _)| spec.in_range(range));
            (value, param::format(&ranged, value))
        })
    });
    for (value, words) in texts {
        if seen.contains(&words) {
            continue;
        }
        let width = text.measure(&words, crate::style::CONTROL_TEXT, None).width;
        if width > best.width {
            best = Widest {
                value,
                words: words.clone(),
                width,
                ..best
            };
        }
        seen.insert(words);
    }
    best
}

/// Where each cell goes, in logical pixels, and the size of the whole sheet:
/// below the header, the close cell alone, then rows of at most three, lined
/// up at the top. Each cell's size takes its label in.
fn place(header: Size, cells: &[Size], gap: f32) -> (Vec<Point>, Size) {
    let mut places = Vec::with_capacity(cells.len());
    let mut whole = Size::new(header.width + 2.0 * gap, header.height + 2.0 * gap);
    // Beside the close cell, small cells would leave a tall hole under them.
    let (close, others) = cells.split_at(cells.len().min(1));
    for row in close.chunks(COLUMNS).chain(others.chunks(COLUMNS)) {
        let mut x = gap;
        for size in row {
            places.push(Point::new(x, whole.height));
            x += size.width + gap;
        }
        whole.width = whole.width.max(x);
        whole.height += row.iter().map(|size| size.height).fold(0.0, f32::max) + gap;
    }
    (places, whole)
}

#[cfg(test)]
mod tests;
