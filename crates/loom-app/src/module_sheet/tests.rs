use super::*;
use crate::Args;
use clap::Parser;
use loom_canvas::FrameRecord;
use loom_core::FaceKind;
use loom_ui::paint::testing::{Painted, Recorder};
use loom_ui_core::TextStyle;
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

/// The first cell whose label ends with `end`.
fn cell(sheet: &Sheet, end: &str) -> Cell {
    let found = sheet.cells.iter().find(|cell| cell.label.ends_with(end));
    found.unwrap_or_else(|| panic!("no cell \"{end}\"")).clone()
}

/// Every module has a sheet: each of its patches opens and runs, and each
/// cell has a picture that holds the tile.
#[test]
fn every_module_has_a_sheet() {
    for module in every_module() {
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

/// A measured face, a number line, and a ring run their whole second, and
/// their driven cell differs from the plain one.
#[test]
fn a_face_of_each_kind_runs_to_the_end() {
    for (id, kind) in [
        ("loom.filter.svf", FaceKind::ResponseCurve),
        ("loom.math.add", FaceKind::NumberLine),
        ("loom.phase.generator", FaceKind::PhaseRing),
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
    let add = module_view::find("loom.math.add", false).unwrap();
    let reduced = |wait: Duration| {
        let mut sheet = Sheet {
            module: add,
            patches: vec![open(module_view::driven(add), ReducedMotion::On).unwrap()],
            cells: Vec::new(),
        };
        std::thread::sleep(wait);
        play_reduced(&mut sheet.patches[0], add, RUN);
        let face = add.panel.widgets.iter().position(|w| w.face_spec().is_some()).unwrap();
        let live = sheet.patches[0].session.values.line_live(MODULE, face).cloned();
        (record(&mut sheet, &Cell::new("reduced", 0)), live)
    };
    let quick = reduced(Duration::ZERO);
    // Longer than a step, so a step that read the real clock would differ.
    let slow = reduced(motion::STEP + Duration::from_millis(50));
    assert_eq!(quick, slow);
    let live = quick.1.expect("Add's number line runs");
    assert!(live.marks.iter().any(|mark| mark.main), "{live:?}");
}

/// Each cell with the keys or the pointer on a part differs from the plain
/// cell: the hovered control, the focused control, handle, port, and tile.
#[test]
fn each_pose_shows() {
    for id in ["loom.filter.svf", "loom.filter.crossover"] {
        let mut sheet = sheet(id, SHORT);
        let plain = cell(&sheet, "100%");
        let plain = record(&mut sheet, &plain);
        for end in [
            " hovered",
            "widest text",
            "Face handle focused",
            " port focused",
            "Selected and focused",
        ] {
            let posed = cell(&sheet, end);
            assert_ne!(record(&mut sheet, &posed), plain, "{id}: {end}");
            // The selected tile alone does not explain the difference.
            if posed.pose.selected {
                let selected = posed.clone().posed(Pose {
                    selected: true,
                    ..Pose::default()
                });
                assert_ne!(record(&mut sheet, &posed), record(&mut sheet, &selected), "{id}: {end}");
            }
        }
    }
}

/// A face with several handles has the keys on its first one. A face with
/// one has no inside, so the face itself has the keys.
#[test]
fn a_handle_has_the_keys_only_inside_a_face() {
    let one = sheet("loom.filter.svf", SHORT);
    assert_eq!(cell(&one, "Face handle focused").pose.handle, None);
    let mut several = sheet("loom.eq.eq", SHORT);
    let inside = cell(&several, "Face handle focused");
    assert_eq!(inside.pose.handle, Some(0));
    let face = inside.clone().posed(Pose {
        handle: None,
        ..inside.pose
    });
    assert_ne!(record(&mut several, &inside), record(&mut several, &face));
}

/// The hovered cell has the hover text, uncut.
#[test]
fn the_hovered_cell_has_its_hover_text() {
    let mut sheet = sheet("loom.filter.svf", SHORT);
    let hovered = cell(&sheet, " hovered");
    let texts = |painted: Vec<Painted>| -> Vec<String> {
        painted.iter().filter_map(|p| p.as_text().map(str::to_owned)).collect()
    };
    let plain = hovered.clone().posed(Pose::default());
    let more = texts(record(&mut sheet, &hovered).1).len();
    assert!(more > texts(record(&mut sheet, &plain).1).len());
    let hover = &crate::canvas::canvas_style().canvas.hover;
    assert!(sheet.size(&hovered).width >= hover.max_width + 2.0 * hover.gap);
}

/// No cell shows the patch map, though its patch reaches out of view.
#[test]
fn no_cell_shows_the_map() {
    let mut sheet = sheet("loom.filter.svf", SHORT);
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
    let random = module_view::find("loom.rand.random", false).unwrap();
    let seed = &random.params[random.param_index("seed").expect("Random has a seed")];
    let mut count = Counting::default();
    let (value, width) = widest(seed, &mut count);
    assert!(count.0 <= 259, "{} measures", count.0);
    assert_eq!(param::format(seed, value).len() as f32, width);
    assert!(width >= 5.0, "a seed of five digits, not {value}");
    // A number with few values has few texts, and each is measured once.
    let euclid = module_view::find("loom.gate.euclid", false).unwrap();
    let steps = &euclid.params[euclid.param_index("steps").expect("Euclid has steps")];
    let mut count = Counting::default();
    widest(steps, &mut count);
    assert_eq!(count.0, choices(steps).count());

    let clock = module_view::find("loom.clock.clock", false).unwrap();
    let choice = clock.params.iter().find(|p| !p.options.choices.is_empty()).unwrap();
    let (_, width) = widest(choice, &mut Counting::default());
    let longest = choice.options.choices.iter().map(|name| name.len()).max().unwrap();
    assert_eq!(width, longest as f32);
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
        let handle = sheet.face_handle().is_some();
        let port = sheet.first_port().is_some();
        let left_out = 2 * usize::from(!controls)
            + 3 * usize::from(!free)
            + usize::from(!handle)
            + usize::from(!port)
            + usize::from(modulated(module).is_none())
            + usize::from(!moves(module));
        assert_eq!(sheet.cells.len(), 19 + chosen - left_out, "{}", module.id);
        assert_eq!(has("Every control at maximum"), free, "{}", module.id);
        assert_eq!(has("Every control at its widest text"), free, "{}", module.id);
    }
}

/// A mode is a parameter that decides what else shows, and each of its
/// choices has a cell.
#[test]
fn each_mode_choice_has_a_cell() {
    let clock = sheet("loom.clock.clock", SHORT);
    let found = modes(clock.module);
    assert!(!found.is_empty());
    for mode in found {
        let spec = &clock.module.params[mode];
        for value in choices(spec) {
            let label = format!("{}: {}", spec.label, param::format(spec, value));
            assert_eq!(
                clock.cells.iter().filter(|cell| cell.label == label).count(),
                1,
                "{label}"
            );
        }
    }
}

/// The minimum, maximum, and widest cells keep every mode at its default.
#[test]
fn the_extremes_keep_the_modes() {
    let clock = sheet("loom.clock.clock", SHORT);
    let found = modes(clock.module);
    for label in [
        "Every control at minimum",
        "Every control at maximum",
        "Every control at its widest text",
    ] {
        let graph = clock.patches[cell(&clock, label).patch].session.controller.graph();
        let node = graph.node(loom_core::ModuleId(MODULE)).unwrap();
        for &mode in &found {
            assert_eq!(node.params[mode], clock.module.params[mode].default, "{label}");
        }
        assert_ne!(node.params, clock.module.default_params(), "{label}");
    }
}

/// The minimum, maximum, and widest cells never press a held button.
#[test]
fn a_held_button_is_never_set() {
    let held = |module: &ModuleDescriptor| module.params.iter().any(|spec| spec.is_transient());
    let module = every_module().into_iter().find(|m| held(m)).expect("a held button");
    let sheet = sheet(module.id, SHORT);
    for patch in &sheet.patches {
        let graph = patch.session.controller.graph();
        let node = graph.node(loom_core::ModuleId(MODULE)).unwrap();
        for (index, spec) in module.params.iter().enumerate() {
            if spec.is_transient() {
                assert_eq!(node.params[index], spec.default, "{}", spec.name);
            }
        }
    }
}

/// An LFO reaches every parameter that takes one.
#[test]
fn every_control_is_modulated() {
    let svf = module_view::find("loom.filter.svf", false).unwrap();
    let patch = modulated(svf).expect("the SVF takes modulation");
    let targets: BTreeSet<_> = patch.modulation.iter().map(|m| m.target.1.as_str()).collect();
    assert!(
        targets.contains("cutoff") && targets.contains("resonance"),
        "{targets:?}"
    );
    assert!(patch.modulation.iter().all(|m| m.enabled && m.depth == DEPTH));
}

/// The header has the ID with its version, the scale, the commit when there
/// is one, and the face's spoken line.
#[test]
fn the_header_says_what_it_is() {
    let svf = sheet("loom.filter.svf", SHORT);
    let lines = svf.header(2.0, None);
    assert_eq!(lines[0], format!("SVF: {}", svf.module.kind()));
    assert_eq!(lines[1], "Scale 2");
    assert!(lines[2].contains("Cutoff 1.0 kHz"), "{lines:?}");
    assert_eq!(svf.header(1.5, Some("abc1234"))[1], "Scale 1.5, commit abc1234");
    assert_eq!(sheet("loom.mix.mixer", SHORT).header(2.0, None).len(), 2, "no face");
}

/// Cells are in rows of at most three, lined up at the top, and none covers
/// another or the header.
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
    assert_eq!(places[0].y, places[2].y);
    assert!(places[3].y > places[2].y, "a fourth cell starts a row");
    for (index, a) in rects.iter().enumerate() {
        assert!(a.y >= 45.0 && a.x + a.width < whole.width && a.y + a.height < whole.height);
        for b in &rects[index + 1..] {
            let apart = a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
            assert!(apart, "{a:?} {b:?}");
        }
    }
    assert!(whole.width >= header.width);
}

/// The sheet takes one module or all of them, and no other picture flag.
#[test]
fn flags_that_do_not_go_together_are_refused() {
    let parse = |flags: &[&str]| Args::try_parse_from([&["loom-app"], flags].concat());
    let sheet = ["--module", "loom.filter.svf", "--module-sheet", "a.png"];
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
        &["--control", "loom.sock"],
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
    let svf = module_view::find("loom.filter.svf", false).unwrap();
    assert_eq!(file_name(svf), "loom.filter.svf.png");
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

/// With a GPU, each cell of the SVF's sheet draws: it has many colours or
/// differs from an empty cell, and its tile's own area is not the
/// background. The whole sheet is a PNG file that opens.
#[test]
fn a_sheet_draws() {
    let Ok(mut pen) = draw::Pen::new(1.0) else {
        assert!(
            !std::env::var("LOOM_REQUIRE_GPU").is_ok_and(|value| value == "1"),
            "coverage requires a GPU adapter"
        );
        return;
    };
    let mut svf = sheet("loom.filter.svf", SHORT);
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
        assert!(!far(pixel(1, picture.height / 2)), "{}: the edge is not", cell.label);
    }
    let folder = tempfile::tempdir().expect("a folder");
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
