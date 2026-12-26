use super::*;
use crate::Args;
use clap::Parser;
use kudelma_canvas::{FrameRecord, GridAttribute};
use kudelma_core::{FaceKind, data, param};
use kudelma_modules::{
    clock, display, distort, env, eq, filter, fx, gate, math, mix, note, phase, rand, test_modules, time, transport,
};
use kudelma_ui::paint::testing::{Painted, Recorder};
use kudelma_ui_core::TextStyle;
use std::time::Duration;

/// A tenth of a second, for a test that runs many modules.
const SHORT: usize = 4_800;

/// Every module the player can add, the test modules included.
fn every_module() -> Vec<&'static ModuleDescriptor> {
    crate::registry(true).browsable().collect()
}

/// A module's sheet, with text of a fixed width.
fn sheet(id: &str, frames: usize) -> Sheet {
    let module = module_view::find(id, true).unwrap_or_else(|e| panic!("{e}"));
    Sheet::new(module, frames, &mut Recorder::default()).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// What a cell draws: its instance data and its text.
fn record(sheet: &mut Sheet, cell: &Cell) -> (FrameRecord, Vec<Painted>) {
    sheet.pose(cell, 2.0, |input, model, bounds| {
        let mut recorder = Recorder::default();
        input.paint(model, bounds, &mut recorder);
        let frame = input.drawing(model, bounds, &FrameCache::default()).frame;
        (frame.record(), recorder.painted)
    })
}

/// The first cell whose label holds `words`.
fn cell(sheet: &Sheet, words: &str) -> Cell {
    let found = sheet.cells.iter().find(|cell| cell.label.contains(words));
    found.unwrap_or_else(|| panic!("no cell \"{words}\"")).clone()
}

/// The module's values in a cell.
fn params(sheet: &Sheet, cell: &Cell) -> Vec<f32> {
    let graph = sheet.patches[cell.patch].session.controller.graph();
    graph.node(kudelma_core::ModuleId(MODULE)).unwrap().params.clone()
}

/// The test parts [`every_module_has_a_sheet`] spreads the modules over.
const SHEET_PARTS: usize = 6;

/// Every module of part `part` has a sheet: each of its patches opens and
/// runs, and each cell has a picture that holds the tile. The modules of
/// part `part` are those whose place in [`every_module`] leaves `part` over
/// when divided by [`SHEET_PARTS`].
fn modules_have_sheets(part: usize) {
    for (_, module) in every_module()
        .into_iter()
        .enumerate()
        .filter(|(index, _)| index % SHEET_PARTS == part)
    {
        let mut sheet = sheet(module.id, SHORT);
        for cell in sheet.cells.clone() {
            let (frame, _) = record(&mut sheet, &cell);
            let shapes: usize = frame.lists.iter().map(|list| list.items.len()).sum();
            assert!(shapes > 0, "{}: {}", module.id, cell.label);
            let (size, tile) = (sheet.size(&cell), sheet.tile(&cell));
            assert!(
                size.width > tile.width * cell.zoom && size.height > tile.height * cell.zoom,
                "{}: {}",
                module.id,
                cell.label
            );
        }
    }
}

/// [`modules_have_sheets`] in parts.
mod every_module_has_a_sheet {
    use super::*;

    const _: () = assert!(SHEET_PARTS == 6, "one test per part");

    /// The first part of the modules.
    #[test]
    fn part_1() {
        modules_have_sheets(0);
    }

    /// The second part of the modules.
    #[test]
    fn part_2() {
        modules_have_sheets(1);
    }

    /// The third part of the modules.
    #[test]
    fn part_3() {
        modules_have_sheets(2);
    }

    /// The fourth part of the modules.
    #[test]
    fn part_4() {
        modules_have_sheets(3);
    }

    /// The fifth part of the modules.
    #[test]
    fn part_5() {
        modules_have_sheets(4);
    }

    /// The sixth part of the modules.
    #[test]
    fn part_6() {
        modules_have_sheets(5);
    }
}

/// A measured face, a number line, and a ring run their whole second, and
/// their driven cell differs from the plain one.
#[test]
fn a_face_of_each_kind_runs_to_the_end() {
    for (id, kind) in [
        (filter::SVF.id, FaceKind::ResponseCurve),
        (math::ADD.id, FaceKind::NumberLine),
        (phase::PHASE.id, FaceKind::PhaseRing),
    ] {
        let mut sheet = sheet(id, RUN);
        let faces = sheet.module.panel.widgets.iter().filter_map(|w| w.face_spec());
        assert!(faces.into_iter().any(|face| face.kind == kind), "{id}: {kind:?}");
        let (plain, driven) = (cell(&sheet, "100%"), cell(&sheet, "Driven"));
        assert_ne!(record(&mut sheet, &plain), record(&mut sheet, &driven), "{id}");
    }
}

/// The reduced-motion cell is the same each time, however long the
/// computer takes, and its number line has a dot.
#[test]
fn reduced_motion_draws_the_same_each_time() {
    let add = module_view::find(math::ADD.id, false).unwrap();
    let reduced = |wait: Duration| {
        let mut slices = 0;
        let mut sheet = Sheet {
            module: add,
            widest: Vec::new(),
            patches: vec![open(module_view::driven(add), ReducedMotion::On).unwrap()],
            cells: Vec::new(),
            drags: Vec::new(),
        };
        play_reduced(&mut sheet.patches[0], add, RUN, || {
            slices += 1;
            if slices == 2 {
                std::thread::sleep(wait);
            }
        });
        assert_eq!(slices, 5, "four steps and the rest");
        let face = add.panel.widgets.iter().position(|w| w.face_spec().is_some()).unwrap();
        let live = sheet.patches[0].session.values.line_live(MODULE, face).cloned();
        (record(&mut sheet, &Cell::new("reduced", 0)), live)
    };
    let quick = reduced(Duration::ZERO);
    // Longer than a step, between two slices, so a step that read the real
    // clock would differ.
    let slow = reduced(motion::STEP + Duration::from_millis(50));
    assert_eq!(quick, slow);
    let live = quick.1.expect("Add's number line runs");
    assert!(live.marks.iter().any(|mark| mark.main), "{live:?}");
}

/// Each cell with the keys or the pointer on a part differs from the plain
/// cell: the hovered control and curve, the focused control, handle, step
/// grid cell, port, and tile.
#[test]
fn each_pose_shows() {
    let poses: &[(&str, &[&str])] = &[
        (
            filter::SVF.id,
            &[
                " hover text",
                " focused, widest text",
                "Face handle focused",
                " port focused",
                "Selected and focused",
            ],
        ),
        (
            filter::CROSSOVER.id,
            &[
                " hover text",
                " focused, widest text",
                "Face handle focused",
                " port focused",
                "Selected and focused",
            ],
        ),
        (note::CHORD_SEQUENCER.id, &["Step grid cell focused"]),
        (env::SEGMENT_ENVELOPE.id, &["Curve pinned end focused"]),
        (
            test_modules::SEQUENCE.id,
            &[
                "Curve hover text",
                "Curve point focused",
                "Curve smooth points",
                "Curve smooth point focused",
            ],
        ),
    ];
    for &(id, words) in poses {
        let mut sheet = sheet(id, SHORT);
        let plain = cell(&sheet, "100%");
        let plain = record(&mut sheet, &plain);
        for &words in words {
            let posed = cell(&sheet, words);
            assert_ne!(record(&mut sheet, &posed), plain, "{id}: {words}");
            // The selected tile alone does not explain the difference.
            if posed.pose.selected {
                let selected = posed.clone().posed(Pose {
                    selected: true,
                    ..Pose::default()
                });
                assert_ne!(
                    record(&mut sheet, &posed),
                    record(&mut sheet, &selected),
                    "{id}: {words}"
                );
            }
        }
    }
}

/// What one cell must hold: its label, zoom, vision, and the module's values.
type Held<'a> = (&'a str, f32, Vision, &'a [f32]);

/// Checks every cell of a sheet, in order.
fn holds(sheet: &Sheet, cells: &[Held<'_>]) {
    let labels: Vec<&str> = sheet.cells.iter().map(|cell| cell.label.as_str()).collect();
    let wanted: Vec<&str> = cells.iter().map(|cell| cell.0).collect();
    assert_eq!(labels, wanted);
    for (cell, &(label, zoom, vision, values)) in sheet.cells.iter().zip(cells) {
        assert!((cell.zoom - zoom).abs() < 1e-4, "{label}: zoom {}", cell.zoom);
        assert_eq!(cell.vision, vision, "{label}");
        let held = params(sheet, cell);
        let same = held
            .iter()
            .zip(values)
            .all(|(a, b)| (a - b).abs() < 1e-3 * b.abs().max(1e-3));
        assert!(same && held.len() == values.len(), "{label}: {held:?}, not {values:?}");
    }
}

/// Every cell of two sheets, written out, so a cell that shows other values,
/// another zoom, or another vision than its label says fails. The Multimode Filter has
/// knobs alone, so it has no widest text cell; Euclid has number boxes.
#[test]
fn each_cell_holds_what_its_label_says() {
    use Vision::{Deuteranopia, Normal, Protanopia, Tritanopia};
    let (wide, reduced, header) = (
        kudelma_canvas::DEFAULT_ZOOM,
        kudelma_canvas::READABLE_ZOOM,
        0.75 * kudelma_canvas::READABLE_ZOOM,
    );
    // Cutoff, Resonance, Key track, and its amount.
    let plain: &[f32] = &[1_000.0, 0.2, 0.0, 1.0];
    let tracking: &[f32] = &[1_000.0, 0.2, 1.0, 1.0];
    holds(
        &sheet(filter::SVF.id, SHORT),
        &[
            ("Close, 180%", 1.8, Normal, plain),
            ("100%", 1.0, Normal, plain),
            ("Default zoom, 82%", wide, Normal, plain),
            ("Reduced, 54%", reduced, Normal, plain),
            ("Header and jacks, 40%", header, Normal, plain),
            ("Cutoff hover text", 1.0, Normal, plain),
            // The first of the longest texts, where every letter is as wide.
            (
                "Cutoff focused, widest text 10.2 kHz",
                1.0,
                Normal,
                &[10_187.4, 0.2, 0.0, 1.0],
            ),
            ("Face handle focused", 1.0, Normal, plain),
            ("Pointer in the picture", 1.0, Normal, plain),
            ("Pointer on face handle", 1.0, Normal, plain),
            // 40 px right of a 200 px throw is a fifth of the cutoff's three
            // decades, about 3.98 times; 20 px up adds 0.1 to the resonance.
            ("Face handle dragged", 1.0, Normal, &[3_981.07, 0.3, 0.0, 1.0]),
            ("In port focused", 1.0, Normal, plain),
            ("Selected and focused", 1.0, Normal, plain),
            ("Every control at minimum", 1.0, Normal, &[20.0, 0.0, 0.0, 0.0]),
            ("Every control at maximum", 1.0, Normal, &[20_000.0, 1.0, 1.0, 2.0]),
            ("Every control modulated", 1.0, Normal, plain),
            ("Key track off, E5 in Pitch, 100%", 1.0, Normal, plain),
            ("Key track on, E5 in Pitch, 100%", 1.0, Normal, tracking),
            ("Key track off, 82%", 0.82, Normal, plain),
            ("Key track on, E5 in Pitch, 82%", 0.82, Normal, tracking),
            ("Driven", 1.0, Normal, plain),
            ("Driven, with reduced motion", 1.0, Normal, plain),
            ("Driven, with increased contrast", 1.0, Normal, plain),
            ("Driven, seen with protanopia", 1.0, Protanopia, plain),
            ("Driven, seen with deuteranopia", 1.0, Deuteranopia, plain),
            ("Driven, seen with tritanopia", 1.0, Tritanopia, plain),
        ],
    );
    let plain: &[f32] = &[0.0, 16.0, 4.0, 0.0, 1.0];
    let widest: &[f32] = &[0.0, 10.0, 10.0, 10.0, 0.996_132_8];
    holds(
        &sheet(gate::EUCLID.id, SHORT),
        &[
            ("Close, 133%", 4.0 / 3.0, Normal, plain),
            ("100%", 1.0, Normal, plain),
            ("Default zoom, 82%", wide, Normal, plain),
            ("Reduced, 54%", reduced, Normal, plain),
            ("Header and jacks, 40%", header, Normal, plain),
            ("Source hover text", 1.0, Normal, plain),
            // The first value that reads 100%, where every letter is as wide.
            (
                "Length focused, widest text 100%",
                1.0,
                Normal,
                &[0.0, 16.0, 4.0, 0.0, 0.996_132_8],
            ),
            ("Face handle focused", 1.0, Normal, plain),
            ("Pointer in the picture", 1.0, Normal, plain),
            ("Pointer on face handle", 1.0, Normal, plain),
            // The pointer goes 40 px right and 20 px up from the top of the
            // ring, so the nearest step is the second.
            ("Face handle dragged", 1.0, Normal, &[0.0, 16.0, 4.0, 1.0, 1.0]),
            ("Phase port focused", 1.0, Normal, plain),
            ("Selected and focused", 1.0, Normal, plain),
            ("Every control at minimum", 1.0, Normal, &[0.0, 1.0, 0.0, 0.0, 0.01]),
            ("Every control at maximum", 1.0, Normal, &[0.0, 32.0, 32.0, 31.0, 1.0]),
            ("Source: Phase (default)", 1.0, Normal, plain),
            ("Source: Clock", 1.0, Normal, &[1.0, 16.0, 4.0, 0.0, 1.0]),
            ("Every control at its widest text: Steps 10", 1.0, Normal, widest),
            ("Every control modulated", 1.0, Normal, plain),
            ("Driven", 1.0, Normal, plain),
            ("Driven, with reduced motion", 1.0, Normal, plain),
            ("Driven, with increased contrast", 1.0, Normal, plain),
            ("Driven, seen with protanopia", 1.0, Protanopia, plain),
            ("Driven, seen with deuteranopia", 1.0, Deuteranopia, plain),
            ("Driven, seen with tritanopia", 1.0, Tritanopia, plain),
        ],
    );
}

/// The Modulated and driven cells are played, each in its own motion: they
/// differ from the same patch before the run, and the reduced cell is the
/// one that stepped.
#[test]
fn the_moving_cells_are_played() {
    let before = |patch: Patch, module| {
        let mut sheet = Sheet {
            module,
            widest: Vec::new(),
            patches: vec![open(patch, ReducedMotion::Off).unwrap()],
            cells: Vec::new(),
            drags: Vec::new(),
        };
        record(&mut sheet, &Cell::new("before", 0))
    };
    let mut svf = sheet(filter::SVF.id, RUN);
    let module = svf.module;
    let shown = cell(&svf, "Every control modulated");
    assert_ne!(
        record(&mut svf, &shown),
        before(modulated(module).expect("it takes modulation"), module)
    );
    // An Add's number line has a dot that reduced motion steps.
    let mut add = sheet(math::ADD.id, RUN);
    let module = add.module;
    let (full, reduced) = (cell(&add, "Driven"), cell(&add, "Driven, with reduced motion"));
    assert!(!add.patches[full.patch].motion_reduced());
    assert!(add.patches[reduced.patch].motion_reduced());
    let shown = record(&mut add, &full);
    assert_ne!(shown, before(module_view::driven(module), module));
    let stepped = record(&mut add, &reduced);
    assert_ne!(stepped, shown);
    let mut alone = Sheet {
        module,
        widest: Vec::new(),
        patches: vec![open(module_view::driven(module), ReducedMotion::On).unwrap()],
        cells: Vec::new(),
        drags: Vec::new(),
    };
    play_reduced(&mut alone.patches[0], module, RUN, || ());
    assert_eq!(stepped, record(&mut alone, &Cell::new("stepped", 0)));
    for vision in ["protanopia", "deuteranopia", "tritanopia"] {
        assert_eq!(cell(&add, vision).patch, full.patch, "{vision}");
    }
}

/// Every other cell runs for a moment, so a face shows its readings as it
/// does in the running app: the Transport's bar says where it is, and Add
/// its equation.
#[test]
fn a_still_cell_runs_for_a_moment() {
    let transport = sheet(transport::TRANSPORT.id, RUN);
    let lines = transport.header(2.0, None);
    assert!(
        lines[2].contains("Bar 1, beat 1 of 4."),
        "a quarter of a second: {lines:?}"
    );
    let lines = sheet(math::ADD.id, RUN).header(2.0, None);
    assert!(lines[2].contains("equals 0.00."), "{lines:?}");
    let mut live = sheet(transport::TRANSPORT.id, RUN);
    let module = live.module;
    let shown = cell(&live, "100%");
    let mut before = Sheet {
        module,
        widest: Vec::new(),
        patches: vec![open(module_view::hollow(module), ReducedMotion::Off).unwrap()],
        cells: Vec::new(),
        drags: Vec::new(),
    };
    assert_ne!(record(&mut live, &shown), record(&mut before, &Cell::new("before", 0)));
}

/// A face with several handles has the keys on its first one. A face with
/// one has no inside, so the face itself has the keys.
#[test]
fn a_handle_has_the_keys_only_inside_a_face() {
    let one = sheet(filter::SVF.id, SHORT);
    assert_eq!(cell(&one, "Face handle focused").pose.handle, None);
    let mut several = sheet(eq::EQ.id, SHORT);
    let inside = cell(&several, "Face handle focused");
    assert_eq!(inside.pose.handle, Some(0));
    let face = inside.clone().posed(Pose {
        handle: None,
        ..inside.pose
    });
    assert_ne!(record(&mut several, &inside), record(&mut several, &face));
}

/// The hovered cell has the whole hover text: the control's name, its
/// description, and the key that types a value.
#[test]
fn the_hovered_cell_has_its_hover_text() {
    let mut sheet = sheet(filter::SVF.id, SHORT);
    let hovered = cell(&sheet, " hover text");
    let texts = |painted: Vec<Painted>| -> Vec<String> {
        painted.iter().filter_map(|p| p.as_text().map(str::to_owned)).collect()
    };
    let plain = hovered.clone().posed(Pose::default());
    let more = texts(record(&mut sheet, &hovered).1);
    let without = texts(record(&mut sheet, &plain).1);
    let cutoff = &sheet.module.params[param!(filter::SVF, "cutoff").index()];
    assert_eq!(
        more[without.len()..],
        [cutoff.label, cutoff.description, "Enter to type a value"]
    );
    assert_eq!(more[..without.len()], without);
    let hover = &crate::canvas::canvas_style().canvas.hover;
    assert!(sheet.size(&hovered).width >= hover.max_width + 2.0 * hover.gap);
}

/// No cell shows the patch map, though its patch reaches out of view.
#[test]
fn no_cell_shows_the_map() {
    let mut sheet = sheet(filter::SVF.id, SHORT);
    let close = cell(&sheet, "Driven").at(2.0);
    let (_, without) = record(&mut sheet, &close);
    let app = &sheet.patches[close.patch];
    let map = app.map_view().expect("a saved setting shows the map");
    let bounds = Rect::new(Point::ORIGIN, sheet.size(&close));
    let tile = sheet.tile(&close);
    let still = Still {
        camera: Camera {
            origin: Point::new(tile.x, tile.y),
            zoom: close.zoom,
        },
        ..Still::default()
    };
    let painted = |map| {
        let model = app.canvas_model().overview(map).still(still);
        let mut recorder = Recorder::default();
        CanvasInput::still(&model, still, app.clock.now()).paint(&model, bounds, &mut recorder);
        recorder.painted
    };
    let quads = |painted: &[Painted]| painted.iter().filter(|p| matches!(p, Painted::Quad(_))).count();
    assert!(
        quads(&painted(Some(map))) > quads(&painted(None)),
        "the map would show in a cell of this size"
    );
    assert_eq!(quads(&without), quads(&painted(None)));
}

/// A measure that counts what it is asked.
#[derive(Default)]
struct Counting(usize);

impl TextMeasure for Counting {
    fn measure(&mut self, text: &str, _: TextStyle, _: Option<f32>) -> Size {
        self.0 += 1;
        Size::new(text.len() as f32, 1.0)
    }
}

/// A Seed has 65,536 values, and its widest text is found with few
/// measures. A choice is tried at each of its names.
#[test]
fn the_widest_text_is_found_with_few_measures() {
    let random = module_view::find(rand::RANDOM.id, false).unwrap();
    let seed = param!(rand::RANDOM, "seed").index();
    let mut count = Counting::default();
    let found = widest(random, seed, &mut count);
    assert!(count.0 <= 259, "{} measures", count.0);
    assert_eq!(param::format(&random.params[seed], found.value), found.words);
    assert_eq!(found.words.len() as f32, found.width);
    assert!(found.width >= 5.0, "a seed of five digits, not {}", found.words);
    // A number with few values has few texts, and each is measured once.
    let euclid = module_view::find(gate::EUCLID.id, false).unwrap();
    let steps = param!(gate::EUCLID, "steps").index();
    let mut count = Counting::default();
    widest(euclid, steps, &mut count);
    assert_eq!(count.0, choices(&euclid.params[steps]).count());

    let clock = module_view::find(clock::CLOCK.id, false).unwrap();
    let choice = param!(clock::CLOCK, "note").index();
    let found = widest(clock, choice, &mut Counting::default());
    let names = clock.params[choice].options.choices;
    assert!(names.contains(&found.words.as_str()));
    let longest = names.iter().map(|name| name.len()).max().unwrap();
    assert_eq!(found.width, longest as f32);
}

/// The number of cells follows the table in visual-system.md, and never
/// grows with the number of controls.
#[test]
fn the_number_of_cells_follows_the_modes() {
    for module in every_module() {
        let sheet = sheet(module.id, 1);
        let has = |label: &str| sheet.cells.iter().any(|cell| cell.label == label);
        let chosen: usize = modes(module).iter().map(|&m| choices(&module.params[m]).count()).sum();
        let controls = sheet.controls().count() > 0;
        let found = modes(module);
        let free = module
            .params
            .iter()
            .enumerate()
            .any(|(index, spec)| !found.contains(&index) && !spec.is_transient());
        assert_eq!(has("Every control at minimum"), free, "{}", module.id);
        // Only a number box and a choice box show their text without the keys.
        let shows_text = sheet.controls().any(|widget| {
            let widget = &module.panel.widgets[widget];
            let index = module.param_index(widget.bind()).expect("a control has a parameter");
            matches!(
                widget.kind,
                WidgetKind::Number { .. } | WidgetKind::Select | WidgetKind::TwoWay
            ) && !found.contains(&index)
                && !module.params[index].is_transient()
        });
        let starts = |words: &str| sheet.cells.iter().filter(|cell| cell.label.starts_with(words)).count();
        assert_eq!(
            starts("Every control at its widest text: "),
            usize::from(shows_text),
            "{}",
            module.id
        );
        // Each handle shown has a focused cell, one with the pointer on it,
        // and a dragged cell.
        let handles = sheet.face_handles().map_or(0, |(_, shown)| shown.len());
        let grid = module
            .panel
            .widgets
            .iter()
            .any(|w| matches!(w.kind, WidgetKind::Grid { .. }));
        let port = sheet.first_port().is_some();
        let left_out = 2 * usize::from(!controls)
            + usize::from(!grid)
            + 2 * usize::from(!free)
            + usize::from(!shows_text)
            + usize::from(!port)
            + usize::from(modulated(module).is_none())
            + usize::from(!moves(module));
        let pickers = module.panel.widgets.iter().filter(|w| w.shows_grid().is_some()).count();
        // A curve's hover text, off its line and on it, its focused point,
        // its focused section, its smooth points, and a focused smooth point
        // have a cell each.
        let curve = 6 * usize::from((module.panel.widgets.iter()).any(|w| matches!(w.kind, WidgetKind::Curve { .. })));
        // A curve whose slot declares markers has a cell of its markers, and
        // one whose slot pins its ends has a cell of a selected end.
        let marks: usize = (module.panel.widgets.iter())
            .filter(|w| matches!(w.kind, WidgetKind::Curve { .. }))
            .filter_map(|w| w.data_slot().and_then(|name| module.data_index(name)))
            .map(|slot| match module.data[slot].kind {
                kudelma_core::DataKind::Curve(spec) => {
                    usize::from(!spec.markers.is_empty()) + usize::from(spec.pins.is_some())
                }
                _ => 0,
            })
            .sum();
        let cases = cases::of(module).len();
        // A taps face also shows at two small sizes, with and without its readouts.
        let small = 2 * usize::from(
            module
                .panel
                .widgets
                .iter()
                .filter_map(|widget| widget.face_spec())
                .any(|face| face.kind == kudelma_core::FaceKind::Taps),
        );
        // A choice that shows a display the default hides has a driven cell.
        let shown = shown_choices(module).len();
        // A Keys widget has a cell with keys held and latched.
        let keys = usize::from((module.panel.widgets.iter()).any(|w| matches!(w.kind, WidgetKind::Keys { .. })));
        // A picture with handles has one cell with the pointer on none of them.
        let in_picture = usize::from(handles > 0);
        // A fork focuses each input after the first, as every row ends at its path.
        let fork = module
            .face()
            .filter(|(_, face)| face.kind == kudelma_core::FaceKind::Fork)
            .map_or(0, |_| module.inputs.len().saturating_sub(1));
        assert_eq!(
            sheet.cells.len(),
            20 + 3 * handles + in_picture + chosen + cases + small + 4 * pickers + curve + marks + shown + keys + fork
                - left_out,
            "{}",
            module.id
        );
        assert_eq!(has("Every control at maximum"), free, "{}", module.id);
    }
}

/// A step grid's attribute picker adds a driven cell for each view past
/// Value, each showing its view, and the picker with its list open
/// (visual-system.md, The module sheet, rule 8).
#[test]
fn an_attribute_picker_has_a_cell_for_each_view_and_one_open() {
    let mut sheet = sheet(test_modules::SEQUENCE.id, SHORT);
    let picker = sheet
        .module
        .panel
        .widgets
        .iter()
        .position(|w| w.shows_grid().is_some())
        .expect("a picker");
    let grid = sheet
        .module
        .panel
        .widgets
        .iter()
        .position(|w| w.shows_grid().is_none() && w.data_slot() == Some("pattern"))
        .expect("its grid");
    for attribute in [GridAttribute::Chance, GridAttribute::Repeat, GridAttribute::Accent] {
        let label = format!("Driven, showing {}", attribute.name());
        let cell = sheet
            .cells
            .iter()
            .find(|c| c.label == label)
            .unwrap_or_else(|| panic!("{label}"));
        let app = &sheet.patches[cell.patch];
        assert_eq!(app.session.data_widgets.shown(MODULE, grid), attribute, "{label}");
        let slot = data!(test_modules::SEQUENCE, "pattern").index();
        let node = app.session.controller.graph().node(kudelma_core::ModuleId(MODULE));
        let Some(kudelma_core::SlotData::Pattern(pattern)) = node.and_then(|n| n.data(slot)) else {
            panic!("{label}: a pattern");
        };
        let step = pattern.step(0, 1);
        assert!(!step.on && step.chance == 0.5 && step.repeat == 2, "{label}: {step:?}");
    }
    let open = sheet
        .cells
        .iter()
        .find(|c| c.label == "Show list open")
        .cloned()
        .expect("the open cell");
    assert!(open.pose.open && open.pose.widget == Some(picker));
    let listed = sheet.pose(&open, 1.0, |input, model, bounds| input.open_list(model, bounds));
    assert!(listed.is_some(), "the list is open");
}

/// A mode is a parameter that decides what else shows, and each of its
/// choices has a cell.
#[test]
fn each_mode_choice_has_a_cell() {
    let clock = sheet(clock::CLOCK.id, SHORT);
    let found = modes(clock.module);
    assert!(!found.is_empty());
    for mode in found {
        let spec = &clock.module.params[mode];
        for value in choices(spec) {
            let mut label = format!("{}: {}", spec.label, param::format(spec, value));
            if value == spec.default {
                label.push_str(" (default)");
            }
            assert_eq!(
                clock.cells.iter().filter(|cell| cell.label == label).count(),
                1,
                "{label}"
            );
        }
    }
}

/// A choice that another value's dB span follows is a mode, so each of
/// Drive's modes has a cell, showing its curve and its Drive text
/// (visual-system.md, The module sheet, rule 9).
#[test]
fn a_choice_a_span_follows_is_a_mode() {
    let drive = sheet(distort::drive::DRIVE.id, SHORT);
    let mode = param!(distort::drive::DRIVE, "mode").index();
    assert_eq!(modes(drive.module), [mode]);
    assert!(drive.cells.iter().any(|cell| cell.label == "Mode: Fuzz"));
}

/// The minimum, maximum, and widest cells keep every mode at its default.
#[test]
fn the_extremes_keep_the_modes() {
    let euclid = sheet(gate::EUCLID.id, SHORT);
    let found = modes(euclid.module);
    assert!(!found.is_empty());
    for label in [
        "Every control at minimum",
        "Every control at maximum",
        "Every control at its widest text",
    ] {
        let values = params(&euclid, &cell(&euclid, label));
        for &mode in &found {
            assert_eq!(values[mode], euclid.module.params[mode].default, "{label}");
        }
        assert_ne!(values, euclid.module.default_params(), "{label}");
    }
}

/// The minimum, maximum, and widest cells never press a held button.
#[test]
fn a_held_button_is_never_set() {
    let held = |module: &ModuleDescriptor| module.params.iter().any(|spec| spec.is_transient());
    let module = every_module().into_iter().find(|m| held(m)).expect("a held button");
    let sheet = sheet(module.id, SHORT);
    for cell in &sheet.cells {
        let values = params(&sheet, cell);
        for (index, spec) in module.params.iter().enumerate() {
            if spec.is_transient() {
                assert_eq!(values[index], spec.default, "{}", spec.name);
            }
        }
    }
}

/// An LFO reaches every parameter that takes one, at the depth a dropped
/// cable gets, so a list of three choices reaches its next one.
#[test]
fn every_control_is_modulated() {
    let svf = module_view::find(filter::SVF.id, false).unwrap();
    let patch = modulated(svf).expect("the Multimode Filter takes modulation");
    let targets: BTreeSet<_> = patch.modulation.iter().map(|m| m.target.1.as_str()).collect();
    assert!(
        targets.contains("cutoff") && targets.contains("resonance"),
        "{targets:?}"
    );
    assert!(patch.modulation.iter().all(|m| m.enabled));
    let depth = |patch: &Patch, name: &str| {
        let found = patch.modulation.iter().find(|m| m.target.1 == name);
        found.expect("an assignment").depth
    };
    assert_eq!(depth(&patch, "cutoff"), crate::modulation::DEFAULT_DEPTH);
    let noise = module_view::find(kudelma_modules::osc::NOISE.id, false).unwrap();
    let patch = modulated(noise).expect("Noise takes modulation");
    assert_eq!(depth(&patch, "colour"), 0.5, "one step of three choices");
}

/// The header has the ID with its version, the scale, the commit when there
/// is one, and the face's spoken line or "none".
#[test]
fn the_header_says_what_it_is() {
    let svf = sheet(filter::SVF.id, SHORT);
    let lines = svf.header(2.0, None);
    assert_eq!(lines[0], format!("Multimode Filter: {}", svf.module.kind()));
    assert_eq!(lines[1], "Scale 2");
    assert!(lines[2].contains("Cutoff 1.0 kHz"), "{lines:?}");
    assert_eq!(svf.header(1.5, Some("abc1234"))[1], "Scale 1.5, commit abc1234");
    assert!(lines[2].starts_with("Spoken: "), "{lines:?}");
    assert_eq!(
        sheet(mix::MIXER.id, SHORT).header(2.0, None)[2],
        "Spoken: none",
        "no face"
    );
}

/// The close cell is alone in its row, the others are in rows of at most
/// three, lined up at the top, and none covers another or the header.
#[test]
fn cells_do_not_cover_each_other() {
    let cells: Vec<Size> = (1..=8_u8)
        .map(|n| Size::new(f32::from(n) * 10.0, f32::from(n) * 7.0))
        .collect();
    let header = Size::new(300.0, 40.0);
    let (places, whole) = place(header, &cells, 5.0);
    let rects: Vec<Rect> = places
        .iter()
        .zip(&cells)
        .map(|(&at, &size)| Rect::new(at, size))
        .collect();
    assert_eq!(places[1].x, places[0].x, "the second cell starts a row");
    assert_eq!(
        places[1].y,
        places[0].y + cells[0].height + 5.0,
        "right under the close cell"
    );
    assert_eq!(places[1].y, places[3].y);
    assert!(places[4].y > places[3].y, "a fifth cell starts a row");
    for (index, a) in rects.iter().enumerate() {
        assert!(a.y >= 45.0 && a.x + a.width < whole.width && a.y + a.height < whole.height);
        for b in &rects[index + 1..] {
            let apart = a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
            assert!(apart, "{a:?} {b:?}");
        }
    }
    assert!(whole.width >= header.width);
}

/// A scale that makes a cell, a label, or the whole sheet too large is an
/// error, with no GPU and before anything is drawn. The default is not.
#[test]
fn a_huge_scale_is_an_error() {
    let svf = sheet(filter::SVF.id, 1);
    let mut text = kudelma_ui::paint::Typesetter::new();
    let mut lay_out = |scale: f32| draw::Layout::new(&svf, scale, None, &mut text).map(|_| ());
    for scale in [1.0, 2.0, 4.0] {
        assert_eq!(lay_out(scale), Ok(()), "{scale}");
    }
    for scale in [16.0, 1e6, f32::MAX] {
        let part = lay_out(scale).expect_err("a part is too large");
        assert!(part.contains("8192"), "{part}");
    }
    assert!(lay_out(1e-6).is_err(), "a picture has a pixel");
    // Each part is small enough, and the sheet is not.
    let mut many = svf;
    many.cells = many.cells.iter().cycle().take(20 * many.cells.len()).cloned().collect();
    let mut lay_out = |scale: f32| draw::Layout::new(&many, scale, None, &mut text).map(|_| ());
    assert_eq!(lay_out(1.0), Ok(()));
    let whole = lay_out(6.0).expect_err("too many pixels in all");
    assert!(whole.contains("the sheet has"), "{whole}");
    // A label alone is too long, in one line.
    many.cells = vec![Cell::new("long ".repeat(1_000), 0)];
    let label = draw::Layout::new(&many, 1.0, None, &mut text).map(|_| ());
    let label = label.expect_err("a label is too long");
    assert!(label.contains("8192"), "{label}");
}

/// The sheet takes one module or all of them, and no other picture flag.
#[test]
fn flags_that_do_not_go_together_are_refused() {
    let parse = |flags: &[&str]| Args::try_parse_from([&["kudelma-app"], flags].concat());
    let sheet = ["--module", filter::SVF.id, "--module-sheet", "a.png"];
    let args = parse(&sheet).expect("one module");
    assert_eq!(args.view.scale, 2.0, "twice the pixels, unless --scale says");
    let scaled = parse(&[&sheet[..], &["--scale", "1", "--test-modules"]].concat()).expect("a scale");
    assert_eq!(scaled.view.scale, 1.0);
    assert!(parse(&["--module", "all", "--module-sheet", "folder"]).is_ok());
    for refused in [
        &["--screenshot", "b.png"][..],
        &["--screenshot-window", "b.png"],
        &["--dump-ui"],
        &["--drive"],
        &["--control", "kudelma.sock"],
        &["--measure", "--bench-seconds", "1"],
        &["p.ron"],
    ] {
        assert!(parse(&[&sheet[..], refused].concat()).is_err(), "{refused:?}");
    }
    assert!(parse(&["--module-sheet", "a.png"]).is_err(), "it needs --module");
    // `all` is for the sheet only.
    let all = parse(&["--module", "all", "--dump-ui"]).expect("the word parses");
    assert!(all.module_view.check(&all).is_err());
    let all = parse(&["--module", "all", "--module-sheet", "folder"]).expect("a folder");
    assert!(all.module_view.check(&all).is_ok());
}

/// A sheet's file is named by the module's ID, with no version.
#[test]
fn a_sheet_is_named_by_its_module() {
    let svf = module_view::find(filter::SVF.id, false).unwrap();
    assert_eq!(file_name(svf), "core.filter.multimode.png");
}

/// Only the sheet and tests step the clock: the running app always follows
/// the system's.
#[test]
fn only_the_sheet_steps_the_clock() {
    fn visit(folder: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(folder).expect("a source folder") {
            let path = entry.expect("an entry").path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "tests" {
                    visit(&path, found);
                }
            } else if name.ends_with(".rs")
                && !name.ends_with("tests.rs")
                && std::fs::read_to_string(&path).unwrap().contains("Clock::stepped(")
            {
                found.push(name);
            }
        }
    }
    let mut found = Vec::new();
    visit(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    found.sort();
    // `ui_test.rs` is the test harness.
    assert_eq!(found, ["module_sheet.rs", "ui_test.rs"]);
}

/// With a GPU, each cell of the Multimode Filter's sheet draws: it has many colours or
/// differs from an empty cell, and its tile's own area is not the
/// background. The whole sheet is a PNG file that opens.
#[test]
fn a_sheet_draws() {
    let Ok(mut pen) = draw::Pen::new(1.0) else {
        assert!(
            !std::env::var("KUDELMA_REQUIRE_GPU").is_ok_and(|value| value == "1"),
            "coverage requires a GPU adapter"
        );
        return;
    };
    let mut svf = sheet(filter::SVF.id, SHORT);
    let background = crate::canvas::canvas_style().surfaces.canvas;
    let background = [background.r, background.g, background.b].map(|part| (part * 255.0).round() as u8);
    for index in 0..svf.cells.len() {
        let cell = svf.cells[index].clone();
        let picture = pen.cell(&mut svf, index).expect("a picture");
        let pixel = |x: usize, y: usize| -> [u8; 3] {
            let at = (y * picture.width + x) * 4;
            [picture.pixels[at], picture.pixels[at + 1], picture.pixels[at + 2]]
        };
        let colours: BTreeSet<[u8; 4]> = picture.pixels.as_chunks::<4>().0.iter().copied().collect();
        // An empty cell has the background and the grid's dots.
        assert!(colours.len() > 50, "{}: {} colours", cell.label, colours.len());
        // The middle of the tile's header, with no text at that place.
        let tile = svf.tile(&cell);
        let (size, zoom) = (svf.size(&cell), cell.zoom);
        let left = (size.width - tile.width * zoom) / 2.0;
        let top = (size.height - tile.height * zoom) / 2.0;
        let at = |x: f32, y: f32| {
            let x = left + tile.width * zoom * x;
            let y = top + tile.height * zoom * y;
            pixel(x as usize, y as usize)
        };
        let seen = cell
            .vision
            .simulate_rgba(&[background[0], background[1], background[2], 255]);
        let far = |colour: [u8; 3]| {
            let parts = colour.iter().zip(&seen);
            parts.map(|(&a, &b)| a.abs_diff(b)).max().unwrap_or_default() > 4
        };
        for (x, y) in [(0.5, 0.05), (0.5, 0.3), (0.5, 0.95)] {
            assert!(far(at(x, y)), "{}: the tile is the background at {x}, {y}", cell.label);
        }
        // One of the grid's dots may stand at the edge, so a run of it is read.
        let edge = (0..10)
            .map(|y| pixel(1, picture.height / 2 + y))
            .filter(|&at| far(at))
            .count();
        assert!(edge < 5, "{}: the edge is not", cell.label);
    }
    let folder = kudelma_test::TempDir::new("module-sheet");
    let path = folder.path().join("svf.png");
    pen.draw(&mut svf, &path).expect("a sheet");
    let file = std::fs::File::open(&path).expect("the file");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("a PNG");
    let info = reader.info().size();
    assert!(info.0 > 400 && info.1 > 1_000, "{info:?}");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];
    reader.next_frame(&mut pixels).expect("its pixels");
    assert!(pixels.iter().any(|&part| part > 128), "the labels are drawn");
}

/// A face of several handles has a focused cell and a dragged cell for each
/// handle it shows, each naming its handle; a face of one names none.
#[test]
fn each_handle_has_a_focused_and_a_dragged_cell() {
    let eq = sheet(eq::EQ.id, SHORT);
    let (widget, shown) = eq.face_handles().expect("the EQ has a face");
    assert!(shown.len() > 1, "{shown:?}");
    for (n, &handle) in shown.iter().enumerate() {
        let name = eq.handle_name(widget, handle);
        let focused = cell(&eq, &format!("Face handle focused: {name}"));
        assert_eq!(focused.pose.handle, Some(handle), "{name}");
        let dragged = cell(&eq, &format!("Face handle dragged: {name}"));
        assert_eq!(dragged.pose.handle, Some(handle), "{name}");
        assert!(dragged.drag.is_some(), "{name}");
        // Each dragged cell has its own patch, so no drag moves another.
        let others = eq.cells.iter().filter(|c| c.patch == dragged.patch).count();
        assert_eq!(others, 1, "{name}");
        assert!(n < eq.drags.len());
    }
    let svf = sheet(filter::SVF.id, SHORT);
    let labels: Vec<&str> = svf
        .cells
        .iter()
        .map(|c| c.label.as_str())
        .filter(|l| l.starts_with("Face handle"))
        .collect();
    assert_eq!(labels, ["Face handle focused", "Face handle dragged"]);
}

/// A dragged cell moves only what its handle moves: the handle's twins, and
/// no other parameter.
#[test]
fn a_drag_moves_only_its_handles_twins() {
    let eq = sheet(eq::EQ.id, SHORT);
    let module = eq.module;
    let defaults = module.default_params();
    let (widget, shown) = eq.face_handles().expect("the EQ has a face");
    let handles = module.panel.widgets[widget].face_spec().unwrap().handles;
    for handle in shown {
        let name = eq.handle_name(widget, handle);
        let moved = params(&eq, &cell(&eq, &format!("Face handle dragged: {name}")));
        let own: Vec<usize> = handles[handle].params().filter_map(|p| module.param_index(p)).collect();
        for (index, (now, was)) in moved.iter().zip(&defaults).enumerate() {
            if !own.contains(&index) {
                assert_eq!(now, was, "{name} moved {}", module.params[index].name);
            }
        }
        assert!(own.iter().any(|&i| moved[i] != defaults[i]), "{name} moved nothing");
    }
}

/// A dragged cell draws the canvas mid-drag: it differs from the same
/// patch drawn still, and from the plain cell.
#[test]
fn a_dragged_cell_draws_the_drag() {
    let mut svf = sheet(filter::SVF.id, SHORT);
    let dragged = cell(&svf, "Face handle dragged");
    let plain = cell(&svf, "100%");
    let still = Cell {
        drag: None,
        ..dragged.clone()
    };
    let drawn = record(&mut svf, &dragged);
    assert_ne!(drawn, record(&mut svf, &plain));
    assert_ne!(drawn, record(&mut svf, &still));
}

/// A dragged cell shows a moving face's picture where the drag took it, so
/// another tick changes nothing: Stutter's bracket ends at its handle.
#[test]
fn a_dragged_cell_shows_the_newest_picture() {
    let mut stutter = sheet(fx::buffer_repeat::BUFFER_REPEAT.id, SHORT);
    let dragged = cell(&stutter, "Face handle dragged");
    let drawn = record(&mut stutter, &dragged);
    let (still, bounds) = stutter.still(&dragged);
    let app = &stutter.patches[dragged.patch];
    let model = app.canvas_model().overview(None).still(still);
    let later = Moment {
        pointer: None,
        bounds,
        now: app.clock.now() + Duration::from_secs(1),
    };
    stutter.drags[dragged.drag.unwrap()].handle(&model, &Event::Redraw, later);
    drop(model);
    assert_eq!(drawn, record(&mut stutter, &dragged));
}

/// Each named case holds its values, its tempo, and its pose, and a case
/// that names what the module does not have is an error.
#[test]
fn each_case_holds_what_it_names() {
    let line = sheet(time::DELAY.id, SHORT);
    let time = param!(time::DELAY, "time").index();
    for (words, value) in [("Time 1.0 ms", 0.001), ("Time 200 ms", 0.2), ("Time 2.0 s", 2.0)] {
        assert_eq!(params(&line, &cell(&line, words))[time], value, "{words}");
    }
    let delay = sheet(fx::delay::DELAY.id, SHORT);
    let module = delay.module;
    let notes = cell(
        &delay,
        "Notes, 2 bars dotted at 30 BPM: held at 16.0 s, the band from an LFO on Note",
    );
    let held = params(&delay, &notes);
    let spec = |name| &module.params[module.param_index(name).unwrap()];
    assert_eq!(
        param::format(spec("time_mode"), held[param!(fx::delay::DELAY, "time_mode").index()]),
        "Notes"
    );
    assert_eq!(
        param::format(spec("note"), held[param!(fx::delay::DELAY, "note").index()]),
        "2 bars dotted"
    );
    let graph = delay.patches[notes.patch].session.controller.graph();
    let transport = graph
        .nodes()
        .find(|(_, node)| node.descriptor.id == transport::TRANSPORT.id)
        .map(|(_, node)| node)
        .expect("a Transport");
    let tempo = param!(transport::TRANSPORT, "tempo").index();
    assert_eq!(transport.params[tempo], 30.0);
    let bogus = |case: cases::Case| with_case(module, &case).err().unwrap_or_default();
    let none = cases::Case {
        label: "bogus",
        values: &[],
        tempo: None,
        assigned: None,
        focus: None,
        control: None,
        open: false,
        armed: None,
        hover: None,
        held: None,
        playing: None,
        swept: None,
        zoom: None,
        companions: &[],
        driven: false,
        voices: None,
        seconds: None,
        played: false,
        in_major: false,
        level_db: None,
        chord: None,
    };
    assert!(
        bogus(cases::Case {
            values: &[("nothing", cases::Set::Number(1.0))],
            ..none
        })
        .contains("no parameter")
    );
    assert!(
        bogus(cases::Case {
            values: &[("mode", cases::Set::Choice("Loud"))],
            ..none
        })
        .contains("no choice")
    );
    assert!(
        bogus(cases::Case {
            values: &[("feedback", cases::Set::Number(500.0))],
            ..none
        })
        .contains("out of range")
    );
    assert!(
        bogus(cases::Case {
            assigned: Some("nothing"),
            ..none
        })
        .contains("no parameter")
    );
    assert!(
        bogus(cases::Case {
            held: Some(("nothing", 1.0)),
            ..none
        })
        .contains("no input")
    );
    assert!(
        bogus(cases::Case {
            playing: Some(("nothing", [1.0; 2])),
            ..none
        })
        .contains("no input")
    );
}

/// Audio Out's cases play into it, each side at its own level, so its meter
/// shows on the sheet: the right bar as the left one or lower, and the light
/// on past 0 dB only (module-faces.md, The meter in a port row).
#[test]
fn audio_outs_cases_move_its_meter() {
    let sheet = sheet(kudelma_modules::io::AUDIO_OUT.id, 24_000);
    let shown = |label: &str| {
        let cell = cell(&sheet, label);
        let value = sheet.patches[cell.patch].session.values.get(module_view::MODULE, 0);
        let value = value.expect("the meter's value");
        (
            value.position,
            value.right.map(|(rms, _)| rms),
            value.clip,
            value.text.clone(),
        )
    };
    let (left, right, clip, text) = shown("Playing at \u{2212}12 dB");
    assert!(
        left > 0.0 && right.is_none_or(|right| right == left),
        "{left} {right:?}"
    );
    assert!(!clip);
    assert_eq!(text, "Peak \u{2212}12.0 dB.");
    let (left, right, clip, _) = shown("Louder on the left");
    assert!(right.expect("a right side") < left);
    assert!(!clip);
    let (_, _, clip, text) = shown("Past 0 dB: the light is on");
    assert!(clip, "{text}");
}

/// A held input reaches the module as its value, even past the Constant's
/// range, so the Number's long readouts show the number the case names.
#[test]
fn a_held_input_carries_its_value_past_the_constants_range() {
    let module = &display::NUMBER;
    for value in [-1234.567_f32, 0.233_33, 1e-6] {
        let case = cases::Case {
            label: "held",
            values: &[],
            tempo: None,
            assigned: None,
            focus: None,
            control: None,
            open: false,
            armed: None,
            hover: None,
            held: Some(("in", value)),
            playing: None,
            swept: None,
            zoom: None,
            companions: &[],
            driven: false,
            voices: None,
            seconds: None,
            played: false,
            in_major: false,
            level_db: None,
            chord: None,
        };
        let patch = with_case(module, &case).expect("the case builds");
        let mut app = open(patch, ReducedMotion::Off).expect("the patch opens");
        app.run_engine(STILL);
        let graph = app.session.controller.graph();
        let (id, _) = graph
            .nodes()
            .find(|(_, node)| node.descriptor.id == module.id)
            .expect("the Number");
        let read = app.session.controller.display(id, 0).expect("its value");
        assert!((read - value).abs() <= value.abs() * 1e-5, "{value}: read {read}");
    }
}

/// A case's handle is found by a parameter it moves, along or across, and
/// one that no handle moves is an error.
#[test]
fn a_case_names_its_handle_by_a_parameter() {
    let svf = sheet(filter::SVF.id, 1);
    let (widget, _) = svf.face_handles().unwrap();
    assert_eq!(svf.handle_of("cutoff"), Some((widget, 0)));
    assert_eq!(svf.handle_of("resonance"), Some((widget, 0)));
    assert_eq!(svf.handle_of("nothing"), None);
}

/// The link cases put the pictured module in the state their labels name:
/// a companion of its name joins it, and a Send placed first keeps the
/// name (routing.md, Send and receive, rule 10).
#[test]
fn the_link_cases_show_their_states() {
    use kudelma_core::LinkState;
    let state = |module: &'static kudelma_core::ModuleDescriptor, label: &str| {
        let case = cases::of(module)
            .iter()
            .find(|case| case.label.starts_with(label))
            .expect("the case");
        let app = open(with_case(module, case).expect("the case builds"), ReducedMotion::Off).expect("the patch opens");
        app.session
            .controller
            .graph()
            .link_state(kudelma_core::ModuleId(module_view::MODULE))
    };
    let (send, receive) = (&kudelma_modules::route::SEND, &kudelma_modules::route::RECEIVE);
    assert_eq!(state(send, "Joined"), Some(LinkState::Send { receives: 2 }));
    assert_eq!(state(send, "Another Send"), Some(LinkState::SendTaken));
    assert_eq!(state(receive, "Joined"), Some(LinkState::Joined));
}

/// A sheet draws the waves of the table that an empty slot plays, Basic's
/// four, as the app does: its levels are built before the first block
/// (`docs/design/wavetables.md`, rule 15).
#[test]
fn a_wavetable_sheet_shows_the_tables_waves() {
    let patch = with_values(&kudelma_modules::osc::WAVETABLE, &[]);
    let app = open(patch, ReducedMotion::Off).expect("the Wavetable opens");
    let (index, _) = kudelma_modules::osc::WAVETABLE.face().expect("a face");
    let face = app.session.values.get(1, index).and_then(|value| value.face.as_ref());
    let kudelma_canvas::FacePicture::Wave(picture) = &face.expect("a value").picture else {
        panic!("a wave picture");
    };
    assert_eq!(picture.stack.as_ref().map(|stack| stack.waves.len()), Some(4));
}
