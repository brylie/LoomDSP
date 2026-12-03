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
    Camera, CanvasDrawing, CanvasInput, CanvasModel, DEFAULT_ZOOM, FrameCache, Opening, PortRef, READABLE_ZOOM, Still,
    TARGET,
};
use loom_core::{EngineConfig, ModuleDescriptor, ParamSpec, WidgetKind};
use loom_modules::lfo::LFO;
use loom_patch::{NoLibrary, Patch, PatchModulation, PatchModule};
use loom_style::measure::Vision;
use loom_ui_core::{Point, Rect, Size, TextMeasure};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod draw;

/// The rate the test run plays at.
const SAMPLE_RATE: f32 = 48_000.0;
/// How many frames the test run plays: 1.1 seconds, so an envelope is in the
/// middle of a note.
const RUN: usize = 52_800;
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
    /// to this PNG file and exit, without a window, audio, or MIDI. With
    /// --module all, draw every module into this folder.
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
        let mut sheet = Sheet::new(module, RUN, &mut loom_ui::paint::Typesetter::new())?;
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
    /// The widget the pointer rests on, with its hover text.
    hover: Option<usize>,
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
}

/// A module's sheet: its cells, and the patches they show.
pub(crate) struct Sheet {
    /// The module.
    module: &'static ModuleDescriptor,
    /// The patches, each in an app of its own.
    patches: Vec<App>,
    /// The cells, in order.
    cells: Vec<Cell>,
}

impl Sheet {
    /// The sheet of a module, with its driven patches run for `frames`
    /// frames, and text measured with `text`.
    pub(crate) fn new(
        module: &'static ModuleDescriptor,
        frames: usize,
        text: &mut dyn TextMeasure,
    ) -> Result<Self, String> {
        let mut sheet = Self {
            module,
            patches: Vec::new(),
            cells: Vec::new(),
        };
        let plain = sheet.add(module_view::hollow(module))?;
        sheet.add_steps(plain);
        sheet.add_poses(plain, text)?;
        sheet.add_values(frames, text)?;
        sheet.add_driven(frames)?;
        Ok(sheet)
    }

    /// Opens a patch, and gives its index.
    fn add(&mut self, patch: Patch) -> Result<usize, String> {
        self.patches.push(open(patch, ReducedMotion::Off)?);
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
    fn add_poses(&mut self, plain: usize, text: &mut dyn TextMeasure) -> Result<(), String> {
        let focused = Pose {
            selected: true,
            ..Pose::default()
        };
        let first = self.controls().next();
        if let Some(widget) = first {
            let label = format!("{} hovered", self.widget_name(widget));
            self.cells.push(Cell::new(label, plain).posed(Pose {
                hover: Some(widget),
                ..Pose::default()
            }));
        }
        if let Some((widget, index, value)) = self.widest_control(text) {
            let patch = self.add(with_values(self.module, &[(index, value)]))?;
            let label = format!("{} focused, at its widest text", self.widget_name(widget));
            self.cells.push(Cell::new(label, patch).posed(Pose {
                widget: Some(widget),
                ..focused
            }));
        }
        if let Some((widget, handle)) = self.face_handle() {
            self.cells.push(Cell::new("Face handle focused", plain).posed(Pose {
                widget: Some(widget),
                handle,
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
    fn add_values(&mut self, frames: usize, text: &mut dyn TextMeasure) -> Result<(), String> {
        let module = self.module;
        let modes = modes(module);
        let free = || {
            module
                .params
                .iter()
                .enumerate()
                .filter(|(index, spec)| !modes.contains(index) && !spec.is_transient())
        };
        let least: Vec<_> = free().map(|(index, spec)| (index, spec.min)).collect();
        let most: Vec<_> = free().map(|(index, spec)| (index, spec.max)).collect();
        let widest: Vec<_> = free().map(|(index, spec)| (index, widest(spec, text).0)).collect();
        if !least.is_empty() {
            let patch = self.add(with_values(module, &least))?;
            self.cells.push(Cell::new("Every control at minimum", patch));
            let patch = self.add(with_values(module, &most))?;
            self.cells.push(Cell::new("Every control at maximum", patch));
        }
        for &mode in &modes {
            let spec = &module.params[mode];
            for value in choices(spec) {
                let patch = self.add(with_values(module, &[(mode, value)]))?;
                let label = format!("{}: {}", spec.label, param::format(spec, value));
                self.cells.push(Cell::new(label, patch));
            }
        }
        if !widest.is_empty() {
            let patch = self.add(with_values(module, &widest))?;
            self.cells.push(Cell::new("Every control at its widest text", patch));
        }
        if let Some(patch) = modulated(module) {
            let patch = self.add(patch)?;
            play(&mut self.patches[patch], module, frames);
            self.cells.push(Cell::new("Every control modulated", patch));
        }
        Ok(())
    }

    /// The driven cells, and the three visions of the first.
    fn add_driven(&mut self, frames: usize) -> Result<(), String> {
        let full = self.add(module_view::driven(self.module))?;
        play(&mut self.patches[full], self.module, frames);
        let driven = Cell::new("Driven", full);
        self.cells.push(driven.clone());
        if moves(self.module) {
            let mut app = open(module_view::driven(self.module), ReducedMotion::On)?;
            play_reduced(&mut app, self.module, frames);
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

    /// The control whose text can be the widest: its widget, its parameter,
    /// and that value. A mode or a held button keeps its value.
    fn widest_control(&self, text: &mut dyn TextMeasure) -> Option<(usize, usize, f32)> {
        let modes = modes(self.module);
        let mut best: Option<(f32, (usize, usize, f32))> = None;
        for widget in self.controls() {
            let Some(index) = self.module.param_index(self.module.panel.widgets[widget].bind()) else {
                continue;
            };
            let spec = &self.module.params[index];
            if modes.contains(&index) || spec.is_transient() {
                continue;
            }
            let (value, width) = widest(spec, text);
            if best.is_none_or(|(most, _)| width > most) {
                best = Some((width, (widget, index, value)));
            }
        }
        // Every control is a mode or a button: the first one, as it comes.
        best.map(|(_, found)| found).or_else(|| {
            let widget = self.controls().next()?;
            let index = self.module.param_index(self.module.panel.widgets[widget].bind())?;
            Some((widget, index, self.module.params[index].default))
        })
    }

    /// The first face with a handle, and the handle the keys are on. A face
    /// with one handle has no inside: the face itself has the keys.
    fn face_handle(&self) -> Option<(usize, Option<usize>)> {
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
            let first = *shown.first()?;
            Some((widget, (shown.len() > 1).then_some(first)))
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
        let tile = self.tile(cell);
        let bounds = Rect::new(Point::ORIGIN, self.size(cell));
        let pose = cell.pose;
        let app = &mut self.patches[cell.patch];
        app.window_scale = scale;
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
            pointer: pose
                .hover
                .and_then(|widget| app.session.scene.module(MODULE)?.widget_bounds(widget))
                .map(|bounds| bounds.center()),
            hover_text: pose.hover.is_some(),
            ..Still::default()
        };
        let model = app
            .canvas_model()
            .overview(None)
            .focused_tile(pose.tile.then_some(MODULE))
            .focused_port(pose.port)
            .still(still);
        let input = CanvasInput::still(&model, still, app.clock.now());
        then(&input, &model, bounds)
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
        lines.extend(spoken.map(|text| format!("Spoken: {text}")));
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
    let loaded = Loaded::read(config, true, Source::Recovered(Box::new(patch)), &NoLibrary)?;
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

/// Plays a patch's engine for `frames` frames, with the MIDI message the
/// module reads.
fn play(app: &mut App, module: &ModuleDescriptor, frames: usize) {
    app.play_midi_to(module);
    app.run_engine(frames);
}

/// Plays a patch's engine in slices of one reduced-motion step, on a clock
/// that moves by each slice. So the marks that step every 250 ms show the
/// same values however long the computer takes.
fn play_reduced(app: &mut App, module: &ModuleDescriptor, frames: usize) {
    app.clock = Clock::stepped(Instant::now());
    app.follow_motion();
    app.play_midi_to(module);
    let step = (motion::STEP.as_secs_f32() * SAMPLE_RATE) as usize;
    let mut run = app.start_run(frames);
    let mut left = frames;
    while left > 0 {
        let slice = left.min(step);
        app.run_slice(&mut run, slice);
        app.clock.advance(Duration::from_secs_f32(slice as f32 / SAMPLE_RATE));
        left -= slice;
        if left > 0 {
            app.show_run(&run);
        }
    }
    app.finish_run(run);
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

/// The module with an LFO on every parameter whose control takes modulation.
/// A parameter that shapes the graph never does. `None` when no control does.
fn modulated(module: &'static ModuleDescriptor) -> Option<Patch> {
    let targets: BTreeSet<&'static str> = module
        .panel
        .widgets
        .iter()
        .filter(|widget| widget.kind.takes_modulation())
        .flat_map(|widget| widget.params())
        .filter(|name| {
            module
                .param_index(name)
                .is_some_and(|index| !module.params[index].options.shapes_graph)
        })
        .collect();
    if targets.is_empty() {
        return None;
    }
    let mut patch = module_view::hollow(module);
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
    Some(patch)
}

/// The parameters that decide which controls, choices, or graph show.
fn modes(module: &ModuleDescriptor) -> Vec<usize> {
    let of_params = module.params.iter().flat_map(|spec| {
        [
            spec.options.shown_when.map(|when| when.param),
            spec.options.count_choices.map(|count| count.param),
            spec.options.shapes_graph.then_some(spec.name),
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
/// face, a light, a meter, or another live display.
fn moves(module: &ModuleDescriptor) -> bool {
    module
        .panel
        .widgets
        .iter()
        .any(|widget| !widget.is_control() && !matches!(widget.kind, WidgetKind::Shape { .. }))
}

/// The value whose text is the widest, and that width. Each different text is
/// measured once.
fn widest(spec: &ParamSpec, text: &mut dyn TextMeasure) -> (f32, f32) {
    let steps = (0..=TEXT_STEPS).map(|step| spec.denormalize(f32::from(step) / f32::from(TEXT_STEPS)));
    let values: Vec<f32> = if spec.options.choices.is_empty() {
        steps.chain([spec.min, spec.max]).collect()
    } else {
        choices(spec).collect()
    };
    let mut seen = BTreeSet::new();
    let mut best = (spec.default, 0.0);
    for value in values {
        let value = spec.clamp(value);
        // The text follows the range the control takes for the value.
        let ranged = spec
            .load_range(None, value)
            .map_or(*spec, |(range, _)| spec.in_range(range));
        let words = param::format(&ranged, value);
        if seen.contains(&words) {
            continue;
        }
        let width = text.measure(&words, crate::style::CONTROL_TEXT, None).width;
        if width > best.1 {
            best = (value, width);
        }
        seen.insert(words);
    }
    best
}

/// Where each cell goes, in logical pixels, and the size of the whole sheet:
/// cells in rows of at most three, lined up at the top, below the header.
/// Each cell's size takes its label in.
fn place(header: Size, cells: &[Size], gap: f32) -> (Vec<Point>, Size) {
    let mut places = Vec::with_capacity(cells.len());
    let mut whole = Size::new(header.width + 2.0 * gap, header.height + 2.0 * gap);
    for row in cells.chunks(COLUMNS) {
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
