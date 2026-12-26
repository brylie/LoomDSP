use crate::drawing::wrap;
use crate::*;
use kudelma_core::EngineConfig;
use kudelma_modules::osc;
use kudelma_patch::{Patch, PreparedPatch};
use kudelma_style::DARK;
use kudelma_style::text::text_width;
use kudelma_ui_core::{Point, Rect};

/// A patch text, ready to draw.
fn prepared(text: &str) -> PreparedPatch {
    let patch = Patch::from_ron(text).unwrap();
    patch
        .prepare(kudelma_modules::registry(), EngineConfig::default(), None)
        .unwrap()
}

/// The library's folder, and the one of the patches kept outside it.
const FOLDERS: [&str; 2] = [
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../patch-library/patches"),
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/held"),
];

/// A library patch, ready to draw.
fn library(stem: &str) -> PreparedPatch {
    let mut files = FOLDERS.iter().map(|folder| format!("{folder}/{stem}.ron"));
    let file = files.find(|file| std::path::Path::new(file).is_file());
    prepared(&std::fs::read_to_string(file.expect("a library patch")).unwrap())
}

/// Every library patch, by name, with the ones kept outside it.
fn every_library_patch() -> Vec<(String, PreparedPatch)> {
    let entries = FOLDERS.iter().flat_map(|folder| std::fs::read_dir(folder).unwrap());
    let paths = entries.map(|entry| entry.unwrap().path());
    let stems = paths.filter(|path| path.extension().is_some_and(|e| e == "ron"));
    let mut stems: Vec<String> = stems
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_owned())
        .collect();
    stems.sort();
    assert!(!stems.is_empty());
    stems.into_iter().map(|stem| (stem.clone(), library(&stem))).collect()
}

/// The picture at the site's size, and its words.
fn picture(patch: &PreparedPatch) -> (Drawing, String) {
    let level = Level::new(patch);
    (Drawing::new(&level, &DARK, SITE_WIDTH), describe(&level))
}

/// A level of tiles named `names`, joined by `cables`.
fn row(names: &[&str], cables: &[(u32, u32)]) -> Level {
    let tiles = names.iter().enumerate().map(|(at, name)| LevelTile {
        id: at as u32,
        name: (*name).to_string(),
        number: None,
        icon: TileIcon::Module(osc::OSCILLATOR.id, None),
        sink: false,
        sub_patch: false,
    });
    let links = cables.iter().map(|&(from, to)| Link {
        from,
        to,
        kind: LinkKind::Cable { stereo: false },
        signal: kudelma_style::SignalRole::Audio,
    });
    Level {
        tiles: tiles.collect(),
        links: links.collect(),
    }
}

/// The description the specification gives for the feedback patch.
#[test]
fn the_words_follow_the_signal_and_say_what_feeds_back() {
    let names = [
        "MIDI Note",
        "Add",
        "Oscillator",
        "Amplifier",
        "Audio Out",
        "Depth and Offset",
    ];
    let level = row(&names, &[(0, 1), (1, 2), (2, 5), (2, 3), (3, 4), (5, 1)]);
    assert_eq!(
        describe(&level),
        "6 modules. MIDI Note to Add to Oscillator to Amplifier to Audio Out. Oscillator feeds back to Add through Depth and Offset."
    );
}

/// A loop that nothing feeds, a module that feeds itself, and a module with
/// no cable are each said, and every pair once.
#[test]
fn the_words_cover_loops_and_loose_modules() {
    let level = row(&["A", "B", "C", "D"], &[(0, 1), (1, 0), (2, 2)]);
    assert_eq!(
        describe(&level),
        "4 modules. C feeds back to itself. A feeds back to itself through B. Not connected: D."
    );
    assert_eq!(describe(&row(&["A"], &[])), "1 module.");
    assert_eq!(describe(&Level::default()), "0 modules.");
}

/// A run that leads into a loop is said up to the loop, and the loop from
/// where it starts, whether the loop is longer than the way out or not, and
/// also when the run joins it past the tile it goes back to.
#[test]
fn a_loop_is_said_from_where_it_starts() {
    let words = |names: &[&str], cables: &[(u32, u32)]| describe(&row(names, cables));
    assert_eq!(
        words(
            &["Osc", "Mixer", "Filter", "Delay", "Out"],
            &[(0, 1), (1, 2), (2, 3), (3, 1), (1, 4)],
        ),
        "5 modules. Osc to Mixer. Mixer feeds back to itself through Filter and Delay. Mixer to Out."
    );
    assert_eq!(
        words(&["A", "B", "C"], &[(0, 1), (1, 2), (2, 1)]),
        "3 modules. A to B. B feeds back to itself through C."
    );
    // Z joins the loop at its second tile, so Z itself feeds nothing back.
    assert_eq!(
        words(&["Z", "T", "Y", "A"], &[(0, 2), (1, 2), (2, 1), (3, 1)]),
        "4 modules. Z to Y. Y feeds back to T. A to T to Y."
    );
}

/// No library patch has a loop said through the module it starts from or
/// the one it goes back to.
#[test]
fn no_loop_goes_through_its_own_ends() {
    let mut loops = 0;
    for (stem, patch) in every_library_patch() {
        let words = picture(&patch).1;
        for sentence in words.split(". ").filter(|s| s.contains(" feeds back to ")) {
            loops += 1;
            let (start, rest) = sentence.split_once(" feeds back to ").unwrap();
            let Some((target, through)) = rest.split_once(" through ") else {
                continue;
            };
            let through: Vec<&str> = through
                .trim_end_matches('.')
                .split(", ")
                .flat_map(|s| s.split(" and "))
                .collect();
            assert!(
                !through.contains(&start) && !through.contains(&target),
                "{stem}: {sentence}"
            );
        }
    }
    assert!(loops > 0, "the library has patches with feedback");
}

/// Modulation is said after the cables, with what is switched off, and
/// sub-patches are counted apart.
#[test]
fn the_words_say_modulation_and_sub_patches() {
    let mut level = row(&["LFO", "Filter", "Delay", "Voice"], &[(1, 2)]);
    level.tiles[3].sub_patch = true;
    for (to, enabled) in [(1, true), (2, true), (3, false)] {
        level.links.push(Link {
            from: 0,
            to,
            kind: LinkKind::Modulation { enabled },
            signal: kudelma_style::SignalRole::Modulation,
        });
    }
    assert_eq!(
        describe(&level),
        "3 modules and 1 sub-patch. Filter to Delay. LFO modulates Filter and Delay. \
         LFO modulates Voice, but this is switched off."
    );
}

/// A name wraps at its spaces and hyphens, and is cut where it does not fit.
#[test]
fn a_name_wraps_and_is_cut_where_it_does_not_fit() {
    let size = 11.0;
    assert_eq!(wrap("Voice Assigner", 200.0, size, 3), ["Voice Assigner"]);
    assert_eq!(wrap("Voice Assigner", 60.0, size, 3), ["Voice", "Assigner"]);
    assert_eq!(wrap("Start and Reset Hub", 60.0, size, 2), ["Start and", "Reset Hub"]);
    let lines = wrap("Start and Reset Hub", 60.0, size, 1);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("Start") && lines[0].ends_with('…'), "{lines:?}");
    assert!(text_width(&lines[0], size) <= 60.0, "{lines:?}");
    assert_eq!(
        wrap("Cross-modulated pair", 80.0, size, 2),
        ["Cross-", "modulated pair"]
    );
    assert_eq!(wrap("All-Pass", 80.0, size, 2), ["All-Pass"]);
    assert!(wrap("", 50.0, size, 3).is_empty());
}

/// Two modules of one type show the same name in the picture. The number
/// that tells them apart is in each square's title and in the words.
#[test]
fn the_picture_leaves_out_the_numbers_and_the_words_keep_them() {
    let mut level = row(&["Envelope", "Envelope"], &[(0, 1)]);
    level.tiles[0].number = Some(5);
    level.tiles[1].number = Some(28);
    let drawing = Drawing::new(&level, &DARK, SITE_WIDTH);
    for (tile, title) in drawing.tiles.iter().zip(["Envelope 5", "Envelope 28"]) {
        let lines: Vec<&str> = tile.lines.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!(lines, ["Envelope"]);
        assert_eq!(tile.title, title);
    }
    assert_eq!(describe(&level), "2 modules. Envelope 5 to Envelope 28.");
}

/// A cable leaves the middle of the source's right edge and enters the
/// middle of the target's left edge; stereo is thicker, and modulation is
/// dashed while it is on and dotted while it is off.
#[test]
fn lines_show_direction_and_kind() {
    let mut level = row(&["Saw", "Delay"], &[(0, 1)]);
    let line = |level: &Level| {
        let mut drawing = Drawing::new(level, &DARK, SITE_WIDTH);
        let (from, to) = (drawing.tiles[0].square, drawing.tiles[1].square);
        let line = drawing.lines.remove(0);
        let middle = from.y + from.height / 2.0;
        assert_eq!(line.start, Point::new(from.x + from.width, middle));
        assert_eq!(line.steps, [Step::Line(Point::new(to.x, middle))]);
        line
    };
    let mono = line(&level);
    assert_eq!(mono.dash, None);
    level.links[0].kind = LinkKind::Cable { stereo: true };
    assert!(line(&level).width > mono.width);
    level.links[0].kind = LinkKind::Modulation { enabled: true };
    let on = line(&level);
    level.links[0].kind = LinkKind::Modulation { enabled: false };
    let off = line(&level);
    assert!(on.dash > off.dash && off.dash.is_some(), "{on:?} {off:?}");
    assert_eq!(on.colour, DARK.roles.assignment);
}

/// Points along a line, close together, its first and last left out.
fn along(line: &DrawnLine) -> Vec<Point> {
    let mut points = Vec::new();
    let mut now = line.start;
    for step in &line.steps {
        let (a, b, end) = match *step {
            Step::Line(to) => (now, to, to),
            Step::Curve([a, b, to]) => (a, b, to),
        };
        for at in 1..=64 {
            let t = at as f32 / 64.0;
            let u = 1.0 - t;
            let mix = |p: f32, a: f32, b: f32, q: f32| {
                u * u * u * p + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * q
            };
            points.push(Point::new(mix(now.x, a.x, b.x, end.x), mix(now.y, a.y, b.y, end.y)));
        }
        now = end;
    }
    points.pop();
    points
}

/// The box around a tile's name, as wide as its lines are estimated.
fn name_box(tile: &DrawnTile, text_size: f32) -> Option<Rect> {
    let width = tile
        .lines
        .iter()
        .map(|(_, text)| text_width(text, text_size))
        .fold(0.0, f32::max);
    let (first, last) = (tile.lines.first()?.0, tile.lines.last()?.0);
    Some(Rect::new(
        Point::new(first.x - width / 2.0, first.y - text_size),
        kudelma_ui_core::Size::new(width, last.y - first.y + text_size),
    ))
}

/// True when two boxes share any area.
fn meet(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// Checks what every picture keeps: whole pixels, no square or name over
/// another, everything inside the picture, and lines of at most two curves
/// with no corner, level at both ends (patch-library.md, The picture).
/// Returns how many lines run behind a square, more than a pixel deep.
fn check(what: &str, drawing: &Drawing) -> usize {
    let names: Vec<Option<Rect>> = drawing.tiles.iter().map(|t| name_box(t, drawing.text_size)).collect();
    let lines: Vec<Vec<Point>> = drawing.lines.iter().map(along).collect();
    let inside = |x: f32, y: f32| x >= 0.0 && y >= 0.0 && x <= drawing.size.width && y <= drawing.size.height;
    for (at, tile) in drawing.tiles.iter().enumerate() {
        let square = tile.square;
        assert_eq!(
            (square.x.fract(), square.y.fract()),
            (0.0, 0.0),
            "{what}: {}",
            tile.title
        );
        let whole = names[at].unwrap_or(square);
        assert!(inside(whole.x.min(square.x), whole.y), "{what}: {}", tile.title);
        assert!(inside(square.x + square.width, square.y + square.height), "{what}");
        for (other, name) in drawing.tiles.iter().zip(&names).skip(at + 1) {
            let boxes = [Some(square), names[at]];
            for (a, b) in boxes.iter().flat_map(|a| [(a, Some(other.square)), (a, *name)]) {
                if let (Some(a), Some(b)) = (a, b) {
                    assert!(!meet(*a, b), "{what}: {} and {}", tile.title, other.title);
                }
            }
        }
    }
    for (line, points) in drawing.lines.iter().zip(&lines) {
        assert!(points.iter().all(|p| inside(p.x, p.y)), "{what}: {line:?} leaves");
        assert!(line.steps.len() <= 2, "{what}: more than one middle point in {line:?}");
        let directions = directions(line);
        for pair in directions.windows(2) {
            let (into, out) = (pair[0].1, pair[1].0);
            assert!(into.x * out.x + into.y * out.y > 0.999, "{what}: a corner in {line:?}");
        }
        for level in [directions[0].0, directions[directions.len() - 1].1] {
            assert!(level.x > 0.999, "{what}: an end that is not level in {line:?}");
        }
    }
    let behind = |points: &&Vec<Point>| {
        drawing.tiles.iter().any(|tile| {
            let Rect { x, y, width, height } = tile.square;
            let deep = |p: &Point| (p.x - x).min(x + width - p.x).min(p.y - y).min(y + height - p.y);
            points.iter().any(|point| deep(point) > 1.0)
        })
    };
    lines.iter().filter(behind).count()
}

/// Every library patch's picture keeps the rules above. No line runs behind
/// a square, but for a few in a patch of a hundred modules, where one middle
/// point cannot clear them all. Each picture is no wider than
/// the site's column unless it is at the least gap, has Audio Out at the
/// right, and cuts no name.
#[test]
fn every_library_picture_is_clear() {
    for (stem, patch) in every_library_patch() {
        let level = Level::new(&patch);
        let drawing = Drawing::new(&level, &DARK, SITE_WIDTH);
        let behind = check(&stem, &drawing);
        let most = if level.tiles.len() > 60 { 6 } else { 0 };
        assert!(behind <= most, "{stem}: {behind} lines behind a square");
        let mut lefts: Vec<f32> = drawing.tiles.iter().map(|tile| tile.square.x).collect();
        lefts.sort_by(f32::total_cmp);
        lefts.dedup();
        let pitch = lefts
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .fold(f32::INFINITY, f32::min);
        let least = DARK.picture.square + DARK.picture.least_column_gap;
        assert!(drawing.size.width <= SITE_WIDTH || pitch == least, "{stem}: {pitch}");
        // A line that does not run to the right closes a loop.
        let at = |id: u32| level.tiles.iter().position(|tile| tile.id == id).unwrap();
        for link in &level.links {
            if drawing.tiles[at(link.from)].square.x < drawing.tiles[at(link.to)].square.x {
                continue;
            }
            let mut reached = std::collections::BTreeSet::from([link.to]);
            let mut before = 0;
            while before < reached.len() {
                before = reached.len();
                let next = level.links.iter().filter(|other| reached.contains(&other.from));
                let next: Vec<u32> = next.map(|other| other.to).collect();
                reached.extend(next);
            }
            assert!(
                reached.contains(&link.from),
                "{stem}: {} to {} closes no loop",
                link.from,
                link.to
            );
        }
        for (tile, drawn) in level.tiles.iter().zip(&drawing.tiles) {
            let joined = level.links.iter().any(|link| link.to == tile.id);
            assert!(
                !(tile.sink && joined) || Some(&drawn.square.x) == lefts.last(),
                "{stem}: {} is last",
                drawn.title
            );
            assert!(
                drawn.lines.iter().all(|(_, text)| !text.contains('…')),
                "{stem}: {}",
                drawn.title
            );
            let icon = drawn.icon.map(|(_, icon)| icon);
            assert!(
                icon.is_some_and(|icon| icon != DARK.icons.unknown),
                "{stem}: {}",
                drawn.title
            );
        }
    }
}

/// Levels with cables and modulation at random, loops and lines of a module
/// to itself among them, keep the same rules.
#[test]
fn a_tangled_level_is_clear() {
    let mut state = 1_u32;
    let mut below = |limit: u32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) % limit
    };
    let (mut behind, mut all) = (0, 0);
    for round in 0..60 {
        let count = 2 + below(24);
        let names = [
            "Saw",
            "Pitch Quantiser",
            "Escape-Time Fractal",
            "A very long name of mine",
        ];
        let names: Vec<&str> = (0..count).map(|_| names[below(4) as usize]).collect();
        let mut pairs = std::collections::BTreeSet::new();
        for _ in 0..below(2 * count) {
            pairs.insert((below(count), below(count)));
        }
        let pairs: Vec<(u32, u32)> = pairs.into_iter().collect();
        let mut level = row(&names, &pairs);
        for link in &mut level.links {
            if below(3) == 0 {
                link.kind = LinkKind::Modulation { enabled: true };
            }
        }
        let drawing = Drawing::new(&level, &DARK, SITE_WIDTH);
        behind += check(&format!("round {round}"), &drawing);
        all += pairs.len();
        assert_eq!(drawing.lines.len(), pairs.len());
    }
    assert!(behind * 10 <= all, "{behind} of {all} lines behind a square");
}

/// The steps of a line that turn it, as the directions it leaves and enters
/// each in.
fn directions(line: &DrawnLine) -> Vec<(Point, Point)> {
    let unit = |from: Point, to: Point| {
        let (x, y) = (to.x - from.x, to.y - from.y);
        let long = (x * x + y * y).sqrt();
        Point::new(x / long, y / long)
    };
    let mut now = line.start;
    let mut found = Vec::new();
    for step in &line.steps {
        let (out, into, end) = match *step {
            Step::Line(to) => (unit(now, to), unit(now, to), to),
            Step::Curve([a, b, to]) => (unit(now, a), unit(b, to), to),
        };
        found.push((out, into));
        now = end;
    }
    found
}

/// How far a line goes above or below the heights of its two ends.
fn swing(line: &DrawnLine) -> f32 {
    let points = along(line);
    let end = points.last().unwrap_or(&line.start).y;
    let (top, bottom) = (line.start.y.min(end), line.start.y.max(end));
    points.iter().map(|p| (top - p.y).max(p.y - bottom)).fold(0.0, f32::max)
}

/// Lines are calm in every library picture: nearly all need no middle
/// point, none goes far above or below its two ends, and none turns abruptly.
#[test]
fn lines_are_calm() {
    let (mut single, mut all) = (0, 0);
    for (stem, patch) in every_library_patch() {
        let drawing = Drawing::new(&Level::new(&patch), &DARK, SITE_WIDTH);
        for line in &drawing.lines {
            let points = along(line);
            if points.last().unwrap().x < line.start.x {
                continue;
            }
            all += 1;
            single += usize::from(line.steps.len() == 1);
            let swing = swing(line);
            assert!(swing <= DARK.picture.row, "{stem}: {swing} px out: {:?}", line.start);
            let turn = sharpest(line);
            assert!(turn < 1.0, "{stem}: turns {turn} at once: {:?}", line.start);
        }
    }
    assert!(single * 10 >= all * 9, "{single} of {all} lines have no middle point");
}

/// The tightest bend of a line within 12 px on each side of its middle
/// point, in radians. A corner would turn there all at once.
fn sharpest(line: &DrawnLine) -> f32 {
    let Some(&Step::Curve([_, _, middle])) = line.steps.first().filter(|_| line.steps.len() == 2) else {
        return 0.0;
    };
    let near: Vec<Point> = along(line)
        .into_iter()
        .filter(|p| (p.x - middle.x).hypot(p.y - middle.y) <= 12.0)
        .collect();
    near.windows(3)
        .map(|p| {
            let (a, b) = (
                (p[1].y - p[0].y).atan2(p[1].x - p[0].x),
                (p[2].y - p[1].y).atan2(p[2].x - p[1].x),
            );
            let turn = (b - a).abs();
            turn.min(std::f32::consts::TAU - turn)
        })
        .sum()
}

/// A cable that skips over a tile of its row goes round it by little more
/// than the tile needs, and one that goes back runs close under the tiles.
#[test]
fn a_line_goes_round_by_as_little_as_it_can() {
    let level = row(&["Saw", "Filter", "Mixer"], &[(0, 1), (1, 2), (0, 2), (2, 0)]);
    let drawing = Drawing::new(&level, &DARK, SITE_WIDTH);
    assert_eq!(check("a skip and a loop", &drawing), 0);
    let square = drawing.tiles[1].square;
    let below = swing(&drawing.lines[2]);
    assert!(below > 0.0 && below < square.height + 20.0, "{below}");
    let back = swing(&drawing.lines[3]);
    assert!(back > square.height / 2.0 && back < square.height, "{back}");
}

/// A line that goes back past a module that feeds itself stays apart from
/// that module's own loop.
#[test]
fn a_return_line_keeps_off_an_own_loop() {
    let level = row(&["Saw", "Filter", "Mixer"], &[(0, 1), (1, 2), (1, 1), (2, 0)]);
    let drawing = Drawing::new(&level, &DARK, SITE_WIDTH);
    assert_eq!(check("a loop inside a loop", &drawing), 0);
    let lowest = |line: &DrawnLine| along(line).iter().map(|point| point.y).fold(0.0, f32::max);
    let back: Vec<f32> = drawing
        .lines
        .iter()
        .filter(|line| along(line).last().is_some_and(|end| end.x < line.start.x))
        .map(lowest)
        .collect();
    assert_eq!(back.len(), 2);
    assert!((back[0] - back[1]).abs() >= 7.0, "{back:?}");
}

/// A long loop has its one middle point level and halfway, as a short one
/// has, in the pictures with a single row above the next.
#[test]
fn a_long_return_line_is_an_even_loop() {
    for stem in ["fm-feedback", "fm-feedback-delay1", "plucked-string"] {
        let drawing = Drawing::new(&Level::new(&library(stem)), &DARK, SITE_WIDTH);
        for line in &drawing.lines {
            let end = *along(line).last().unwrap();
            let Some(&Step::Curve([_, _, middle])) = line.steps.first().filter(|_| end.x < line.start.x) else {
                continue;
            };
            assert!(
                (middle.x - (line.start.x + end.x) / 2.0).abs() < 2.0,
                "{stem}: {middle:?}"
            );
            assert!(swing(line) < DARK.picture.square, "{stem}: {}", swing(line));
        }
    }
}

/// Two lines that go back under the same modules stay apart, the shorter
/// one nearer the modules.
#[test]
fn two_return_lines_stay_apart() {
    let level = row(&["Saw", "Filter", "Mixer"], &[(0, 1), (1, 2), (1, 0), (2, 0)]);
    let drawing = Drawing::new(&level, &DARK, SITE_WIDTH);
    assert_eq!(check("two loops", &drawing), 0);
    let (short, long) = (swing(&drawing.lines[2]), swing(&drawing.lines[3]));
    assert!(long - short >= 7.0, "{short} and {long}");
}

/// A style with no margin and no room round the lanes still draws every
/// line, even where a column has no free place.
#[test]
fn a_style_with_no_room_still_draws() {
    let mut style = DARK;
    style.picture.margin = 0.0;
    style.picture.clear = 0.0;
    style.picture.lane = 0.0;
    let level = row(&["A", "B", "C", "D", "E"], &[(3, 4), (0, 2), (1, 3), (0, 4), (2, 2)]);
    assert_eq!(Drawing::new(&level, &style, SITE_WIDTH).lines.len(), 5);
}

/// The gap between columns shrinks only when the picture would be too wide,
/// and no further than its least.
#[test]
fn the_gap_shrinks_to_fit() {
    let picture = |tiles: u32| {
        let chain: Vec<(u32, u32)> = (1..tiles).map(|at| (at - 1, at)).collect();
        Drawing::new(&row(&vec!["Saw"; tiles as usize], &chain), &DARK, SITE_WIDTH)
    };
    let gap = |drawing: &Drawing| drawing.tiles[1].square.x - drawing.tiles[0].square.x - DARK.picture.square;
    assert_eq!(gap(&picture(5)), DARK.picture.column_gap);
    let (fitted, wide) = (picture(11), picture(40));
    assert!(gap(&fitted) < DARK.picture.column_gap && gap(&fitted) > DARK.picture.least_column_gap);
    assert!(fitted.size.width <= SITE_WIDTH && fitted.size.width > SITE_WIDTH - 12.0);
    assert_eq!(gap(&wide), DARK.picture.least_column_gap);
    assert!(wide.size.width > SITE_WIDTH);
}

/// Modules with no lines are in rows under the rest, by ID, and wrap at the
/// site's width.
#[test]
fn loose_modules_go_in_rows_at_the_bottom() {
    let level = row(&["Saw"; 24], &[(20, 21)]);
    let squares: Vec<Rect> = Drawing::new(&level, &DARK, SITE_WIDTH)
        .tiles
        .iter()
        .map(|t| t.square)
        .collect();
    assert!(squares[0].y > squares[20].y + squares[20].height);
    assert_eq!(squares[1].y, squares[0].y);
    assert!(squares[1].x > squares[0].x);
    // Nine fit the width.
    assert!(
        squares[9].y > squares[8].y && squares[9].x == squares[0].x,
        "{squares:?}"
    );
    let none = Drawing::new(&Level::default(), &DARK, SITE_WIDTH);
    assert!(none.tiles.is_empty() && none.size.width > 0.0);
}

/// A patch has the same picture wherever its modules are on the canvas, and
/// each time.
#[test]
fn a_picture_needs_no_positions_and_is_stable() {
    let patch = library("fm-feedback");
    let mut bare = library("fm-feedback");
    for module in &mut bare.patch.modules {
        module.position = None;
    }
    let (_, words) = picture(&patch);
    assert!(
        words.contains("Oscillator (Sine) feeds back to Add through Depth and Offset."),
        "{words}"
    );
    assert_eq!(picture(&patch), picture(&patch));
    assert_eq!(picture(&patch), picture(&bare));
}

/// A module this build does not have still has a square, with its label and
/// a question mark.
#[test]
fn an_unknown_module_has_a_square() {
    let patch = prepared(
        r#"Patch(version: 1, modules: [
            (id: 1, kind: "other.thing@1", label: Some("Mine")),
            (id: 2, kind: "core.io.audio-out@1"),
        ], cables: [(from: (1, "out"), to: (2, "in"))])"#,
    );
    let level = Level::new(&patch);
    assert_eq!(level.tiles[0].title(), "Mine");
    assert_eq!(level.tiles[0].icon, TileIcon::Unknown);
    assert_eq!(level.links.len(), 1);
    let drawing = Drawing::new(&level, &DARK, SITE_WIDTH);
    assert_eq!(drawing.tiles[0].icon.map(|(_, icon)| icon), Some(DARK.icons.unknown));
}

/// A module has its own drawing, a sub-patch the one of all sub-patches,
/// and an empty slot none.
#[test]
fn a_square_shows_its_modules_icon() {
    let mut level = row(&["Saw", "Voice", "Filter"], &[]);
    level.tiles[1].icon = TileIcon::SubPatch;
    level.tiles[2].icon = TileIcon::Empty;
    let icons: Vec<_> = Drawing::new(&level, &DARK, SITE_WIDTH)
        .tiles
        .iter()
        .map(|tile| tile.icon.map(|(_, icon)| icon))
        .collect();
    assert_eq!(
        icons,
        [
            kudelma_style::module_icon(osc::OSCILLATOR.id),
            Some(DARK.icons.sub_patch),
            None
        ]
    );
    assert!(icons[0].is_some());
}

/// An Oscillator's square shows the shape that is set, and its title and the
/// description say it; the name drawn does not (ADR-0110).
#[test]
fn an_oscillator_shows_its_shape() {
    let patch = prepared(
        r#"Patch(version: 1, modules: [
            (id: 1, kind: "core.osc.oscillator@1"),
            (id: 2, kind: "core.osc.oscillator@1", params: {"shape": "Saw"}),
            (id: 3, kind: "core.io.audio-out@1"),
        ], cables: [(from: (2, "out"), to: (3, "in"))])"#,
    );
    let level = Level::new(&patch);
    let id = osc::OSCILLATOR.id;
    let icons: Vec<_> = level.tiles.iter().map(|tile| tile.icon).collect();
    assert_eq!(icons[0], TileIcon::Module(id, Some("Sine")));
    assert_eq!(icons[1], TileIcon::Module(id, Some("Saw")));
    assert_eq!(icons[2].choice(), None);
    let drawing = Drawing::new(&level, &DARK, SITE_WIDTH);
    for (tile, shape) in drawing.tiles.iter().zip(["Sine", "Saw"]) {
        let icon = tile.icon.map(|(_, icon)| icon);
        assert_eq!(icon, kudelma_style::choice_icon(id, shape));
    }
    assert_eq!(level.tiles[1].title(), "Oscillator 2 (Saw)");
    assert_eq!(level.tiles[1].name, "Oscillator");
    let words = describe(&level);
    assert!(words.contains("Oscillator 2 (Saw) to Audio Out"), "{words}");
    let (controller, hierarchy) = (&patch.parts.controller, &patch.hierarchy);
    assert_eq!(TileIcon::now(controller, hierarchy, 2), Some(icons[1]));
    assert_eq!(TileIcon::now(controller, hierarchy, 9), None);
}

/// The crate depends on the patch, the style, and plain types, and on
/// nothing that draws, so the app, the command-line tool, and a web build
/// can all use it. `scripts/check-portable.sh` holds it to no files and no
/// clock.
#[test]
fn it_depends_on_no_drawing_code() {
    let manifest = include_str!("../Cargo.toml");
    let (_, rest) = manifest.split_once("\n[dependencies]\n").unwrap();
    let names: Vec<&str> = rest
        .lines()
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split(['.', ' ', '=']).next())
        .collect();
    assert_eq!(
        names,
        ["kudelma-core", "kudelma-patch", "kudelma-style", "kudelma-ui-core"]
    );
    assert_eq!(manifest.matches("dependencies").count(), 2, "no other dependency table");
}
