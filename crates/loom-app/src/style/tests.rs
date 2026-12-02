/// Quiet text stays readable wherever it sits: secondary text on the
/// panels and on the browser's highlighted row, a closed tab's title,
/// and a quiet pick list's handle and placeholder, all at 4.5:1 or
/// more (WCAG 1.4.3).
#[test]
fn quiet_text_meets_contrast() {
    use loom_style::{floors::TEXT_CONTRAST as MIN_TEXT_CONTRAST, measure::contrast_ratio};
    let secondary = super::QUIET;
    let highlight = super::HIGHLIGHTED_ROW.fill;
    // A closed tab's title is quiet text (`tabs.rs`).
    let closed_tab = super::QUIET;
    for (name, text, fill) in [
        ("quiet text on the panel", secondary, super::PANEL_FILL),
        ("quiet text on a card", secondary, super::RAISED),
        ("quiet text on the highlighted row", secondary, highlight),
        ("a closed tab's title", closed_tab, super::PANEL_FILL),
        // A modulation card's quiet polarity select marks itself in the
        // quiet colour (plan 3.2, row 4d.2), which the card rows check.
    ] {
        let ratio = contrast_ratio(text, fill);
        assert!(ratio >= MIN_TEXT_CONTRAST, "{name}: {ratio:.2}:1");
    }
}

/// Marks that identify a control are readable on both panels and cards.
#[test]
fn active_control_marks_and_family_icons_meet_contrast() {
    use loom_style::measure::contrast_ratio;
    let canvas = loom_style::DARK;
    for fill in [super::PANEL_FILL, super::RAISED] {
        assert!(
            contrast_ratio(super::ICON_COLOUR, fill) >= loom_style::floors::MARK_CONTRAST,
            "the family icon on {fill:?}"
        );
    }
    for (mark, fill) in [
        (canvas.surfaces.tile_edge, canvas.surfaces.canvas),
        (canvas.surfaces.control_edge, canvas.surfaces.control_body),
        (canvas.surfaces.control_edge, canvas.surfaces.tile),
        (canvas.surfaces.canvas, canvas.roles.value),
        (canvas.roles.light_off, canvas.surfaces.tile),
        (canvas.roles.focus, canvas.surfaces.tile),
    ] {
        assert!(
            contrast_ratio(mark, fill) >= loom_style::floors::MARK_CONTRAST,
            "{mark:?} on {fill:?}"
        );
    }
    assert!(contrast_ratio(canvas.surfaces.text, canvas.surfaces.control_track) >= loom_style::floors::TEXT_CONTRAST);
}

/// The check box look the runtime reads (`check_look`) meets 3:1 on both
/// panels (WCAG 2.2, SC 1.4.11): an off box's edge and an on box's fill
/// against the panel, the mark against the fill, and the focus ring around
/// either against the panel.
#[test]
fn the_check_box_look_meets_contrast() {
    use loom_style::measure::contrast_ratio;
    let look = super::check_look();
    let ring = super::focus_ring().color;
    assert!(
        contrast_ratio(look.mark, look.fill) >= loom_style::floors::MARK_CONTRAST,
        "the mark on the fill"
    );
    for panel in [super::PANEL_FILL, super::RAISED] {
        for (what, colour) in [("edge", look.edge), ("fill", look.fill), ("ring", ring)] {
            let ratio = contrast_ratio(colour, panel);
            assert!(
                ratio >= loom_style::floors::MARK_CONTRAST,
                "{what} on {panel:?}: {ratio:.2}:1"
            );
        }
    }
    // The runtime's boxes read the same look.
    assert_eq!(crate::drawing::panel_style().check, look);
}

/// The focus ring stands out at 3:1 or more against every background a
/// panel part sits on: the panel, a card, and the highlighted row (WCAG
/// 2.2, 1.4.11 and 2.4.13), and is at least 2 logical pixels wide.
#[test]
fn the_focus_ring_stands_out() {
    use loom_style::measure::contrast_ratio;
    let ring = super::focus_ring();
    assert!(ring.width >= loom_style::floors::FOCUS_WIDTH, "{} px", ring.width);
    for (name, fill) in [
        ("the panel", super::PANEL_FILL),
        ("a card", super::RAISED),
        ("the highlighted row", super::HIGHLIGHTED_ROW.fill),
    ] {
        let ratio = contrast_ratio(ring.color, fill);
        assert!(ratio >= loom_style::floors::MARK_CONTRAST, "on {name}: {ratio:.2}:1");
    }
    // The ring is drawn `offset` outside the element, so a strip of the
    // panel's colour lies between it and a button's fill: its neighbours
    // on both sides are the panel's colour, checked above, whatever the
    // button's role (WCAG 2.2, SC 2.4.13 measures a focus indicator
    // against what is next to it). Against the fills themselves it is
    // 1.1:1 to 2.3:1 for the filled roles, which the gap makes harmless.
    assert!(
        ring.offset >= 1.0,
        "a gap between the ring and a fill: {} px",
        ring.offset
    );
}

/// A scroll container's thumb stands out at 3:1 or more against the panel
/// it runs over, since no track is drawn (WCAG 2.2, 1.4.11), and its
/// tokens are the spec's: 6 px wide, 2 px in, round ends (ui-layer.md,
/// section 5, rule 12).
#[test]
fn the_scrollbar_thumb_stands_out_against_the_panel() {
    use loom_style::measure::contrast_ratio;
    let scroll = super::scroll();
    assert_eq!((scroll.width, scroll.inset, scroll.radius), (6.0, 2.0, 3.0));
    let ratio = contrast_ratio(scroll.thumb, super::PANEL_FILL);
    assert!(ratio >= loom_style::floors::MARK_CONTRAST, "{ratio:.2}:1");
}

/// The ring's reach is the room a scroll container keeps around its
/// content, so a focused part at its edge keeps its whole ring.
#[test]
fn a_scroll_container_keeps_room_for_the_ring() {
    let ring = super::focus_ring();
    assert_eq!(super::scroll().ring, ring.offset + ring.width);
}

/// A radio's note, in the panel style's quiet colour, reads at 4.5:1 or
/// more against the panel (WCAG 2.2, 1.4.3), and a radio's mark at 3:1 or
/// more (1.4.11; ui-layer.md, section 6, rule 9).
#[test]
fn a_radio_note_and_mark_read_against_the_panel() {
    use loom_style::measure::contrast_ratio;
    let panel = super::PANEL_FILL;
    let style = crate::drawing::panel_style();
    let note = contrast_ratio(style.quiet, panel);
    assert!(note >= loom_style::floors::TEXT_CONTRAST, "the note: {note:.2}:1");
    let mark = contrast_ratio(style.mark, panel);
    assert!(mark >= loom_style::floors::MARK_CONTRAST, "the mark: {mark:.2}:1");
}

/// Every canvas menu state meets the text and edge thresholds on the
/// colours the runtime's menus use (`menus/panel.rs`, rows 3b and 3d): the
/// menu's edge stands out at 3:1 against the canvas, a tile, and its own
/// fill; an item's text reads against the menu's fill and a hovered
/// item's; a quiet second line or a missing file's name reaches 4.5:1 on
/// both; and a focused item's ring is the focus ring, checked in
/// `the_focus_ring_stands_out`.
#[test]
fn canvas_menu_contrast() {
    use loom_style::{floors::TEXT_CONTRAST as MIN_TEXT_CONTRAST, measure::contrast_ratio};
    let fill = super::PANEL_FILL;
    let hover = super::RAISED;
    let text = super::TEXT;
    let edge = super::QUIET;
    const { assert!(super::MENU_BORDER >= 1.0, "an edge one pixel wide at least") };
    for background in [loom_style::DARK.surfaces.canvas, loom_style::DARK.surfaces.tile, fill] {
        let ratio = contrast_ratio(edge, background);
        assert!(ratio >= loom_style::floors::MARK_CONTRAST, "menu edge {ratio:.2}:1");
    }
    for (state, under) in [("normal", fill), ("hovered", hover)] {
        let label = contrast_ratio(text, under);
        assert!(label >= MIN_TEXT_CONTRAST, "{state} text {label:.2}:1");
        let quiet = contrast_ratio(edge, under);
        assert!(
            quiet >= loom_style::floors::TEXT_CONTRAST,
            "{state} quiet text {quiet:.2}:1"
        );
    }
}

/// The panel background the role tokens are set for: the one dark theme's
/// (`boot.rs`). A light theme needs a token table of its own.
const ROLE_BACKGROUND: loom_ui_core::Color = loom_ui_core::Color::rgb8(0x22, 0x24, 0x2A);

/// One role's rows of the token table: its name and tokens, text on fill
/// for normal, hovered, pressed, and off, fill on the background for the
/// same, and hovered and pressed against normal.
type Row = (&'static str, super::RoleTokens, [f32; 4], [f32; 4], [f32; 2]);

/// Every role's tokens meet visual-system.md, Role tokens, and match its
/// table to two decimals: text at least 4.5:1 on its fill (or on the
/// background, for a state with no fill) in every state; a turned-on fill
/// of a filled role at least 3:1 against the background; hovered and
/// pressed at least 1.3:1 against normal for a filled role, and plain's
/// hover at least 1.5:1 on the background, with pressed a further step.
#[test]
fn the_role_tokens_meet_their_table() {
    use super::{DANGER, PLAIN, PRIMARY, RoleState, SECONDARY};
    use loom_style::measure::contrast_ratio;
    assert_eq!(
        super::PANEL_FILL,
        ROLE_BACKGROUND,
        "the panel fill is the background the table is set for"
    );
    let round = |ratio: f32| (ratio * 100.0).round() / 100.0;
    let on = |state: RoleState| state.fill.unwrap_or(ROLE_BACKGROUND);
    let text = |state: RoleState| round(contrast_ratio(state.text, on(state)));
    let edge = |state: RoleState| round(contrast_ratio(on(state), ROLE_BACKGROUND));
    let step = |a: RoleState, b: RoleState| round(contrast_ratio(on(a), on(b)));
    // Each role's table rows: text on fill for normal, hovered, pressed,
    // off; fill on background for the same; and hovered and pressed
    // against normal.
    let table: [Row; 4] = [
        (
            "primary",
            PRIMARY,
            [8.31, 10.87, 6.31, 4.60],
            [7.65, 10.01, 5.80, 1.83],
            [1.31, 1.32],
        ),
        (
            "secondary",
            SECONDARY,
            [5.03, 6.61, 4.51, 4.75],
            [4.05, 5.31, 3.10, 1.52],
            [1.31, 1.31],
        ),
        (
            "danger",
            DANGER,
            [4.96, 6.56, 4.63, 5.01],
            [3.99, 5.28, 3.02, 1.46],
            [1.32, 1.32],
        ),
        (
            "plain",
            PLAIN,
            [12.66, 7.94, 6.02, 4.98],
            [1.00, 1.59, 2.10, 1.00],
            [1.59, 2.10],
        ),
    ];
    for (name, tokens, texts, edges, steps) in table {
        let states = [tokens.normal, tokens.hovered, tokens.pressed, tokens.off];
        for (state, (want_text, want_edge)) in states.iter().zip(texts.iter().zip(edges)) {
            assert_eq!(text(*state), *want_text, "{name}: text");
            assert_eq!(edge(*state), want_edge, "{name}: fill on the background");
            assert!(
                text(*state) >= loom_style::floors::TEXT_CONTRAST,
                "{name}: text at 4.5:1 or more"
            );
        }
        assert_eq!(
            [step(tokens.hovered, tokens.normal), step(tokens.pressed, tokens.normal)],
            steps,
            "{name}: states against normal"
        );
        if name == "plain" {
            assert!(edge(tokens.hovered) >= 1.5, "plain's hover shows on the bar");
            assert!(
                step(tokens.pressed, tokens.hovered) >= 1.3,
                "plain's press is a step past hover"
            );
        } else {
            for state in &states[..3] {
                assert!(
                    edge(*state) >= loom_style::floors::MARK_CONTRAST,
                    "{name}: a turned-on fill at 3:1 or more"
                );
            }
            assert!(steps.iter().all(|step| *step >= 1.3), "{name}: no state is lost");
        }
    }
}

/// Help's links read at 4.5:1 or more against the dialog they sit on
/// (WCAG 2.2, 1.4.3), always. Against the body text beside them, a link
/// that reaches less than 3:1 cannot be told apart by colour alone, so it
/// must be underlined (1.4.1, technique G183); at 3:1 or more the
/// underline is optional. Today's link colour is 1.65:1 against the body
/// text, which is why the link token underlines.
#[test]
fn help_links_read_and_stand_apart_from_the_text() {
    use loom_style::measure::contrast_ratio;
    let dialog = super::DIALOG;
    let link = super::LINK;
    let on_dialog = contrast_ratio(link.colour, dialog.fill);
    assert!(
        on_dialog >= loom_style::floors::TEXT_CONTRAST,
        "on the dialog: {on_dialog:.2}:1"
    );
    let beside_text = contrast_ratio(link.colour, dialog.text);
    assert!(
        beside_text >= loom_style::floors::MARK_CONTRAST || link.underline,
        "{beside_text:.2}:1 against the body text, and no underline"
    );
    let quiet = contrast_ratio(super::QUIET, dialog.fill);
    assert!(
        quiet >= loom_style::floors::TEXT_CONTRAST,
        "quiet text on the dialog: {quiet:.2}:1"
    );
}

/// The module browser's highlighted row keeps its text readable on its
/// fill, and its outline stands out at 3:1 or more against the panel
/// (1.4.3, 1.4.11).
#[test]
fn the_highlighted_row_reads_and_stands_out() {
    use loom_style::measure::contrast_ratio;
    let panel = super::FLOATING_PANEL;
    let row = super::HIGHLIGHTED_ROW;
    let text = contrast_ratio(panel.text, row.fill);
    assert!(
        text >= loom_style::floors::TEXT_CONTRAST,
        "text on the row: {text:.2}:1"
    );
    let quiet = contrast_ratio(super::QUIET, row.fill);
    assert!(
        quiet >= loom_style::floors::TEXT_CONTRAST,
        "quiet text on the row: {quiet:.2}:1"
    );
    let outline = contrast_ratio(row.border, panel.fill);
    assert!(
        outline >= loom_style::floors::MARK_CONTRAST,
        "the outline: {outline:.2}:1"
    );
}

/// How much contrast a pair needs (WCAG 2.2).
#[derive(Debug, Clone, Copy)]
enum Need {
    /// Text against what it is drawn on: 4.5:1 (SC 1.4.3).
    Text,
    /// The only mark of a control or its state against what is next to
    /// it: 3:1 (SC 1.4.11).
    Mark,
    /// Not a control's only mark, so no minimum: listed so the pair and
    /// the reason stay in one place, and a reader sees it was weighed.
    Exempt(&'static str),
}

impl Need {
    /// The ratio it needs.
    fn ratio(self) -> f32 {
        match self {
            Self::Text => loom_style::floors::TEXT_CONTRAST,
            Self::Mark => loom_style::floors::MARK_CONTRAST,
            Self::Exempt(_) => 1.0,
        }
    }
}

/// Every colour pair the app's panels draw as text, or as a control's only
/// mark, meets WCAG 2.2 (#463): text 4.5:1, a mark 3:1. One table, so a
/// new token or a new use of one is checked by adding a row. A modulation
/// card's half-clear fill lies between `PANEL_FILL` and `RAISED`, both
/// checked. Pairs other tests already pin are not repeated: the role
/// tokens (`the_role_tokens_meet_their_table`), the focus ring, the check
/// box, the scroll thumb, the menus, the radio, links, the highlighted
/// row, the family swatches, and the canvas's own marks.
///
/// One row is exempt, with its reason beside it: a slider's track.
#[test]
fn every_colour_pair_the_app_draws_meets_its_minimum() {
    use super::*;
    use Need::{Exempt, Mark, Text};
    let rows: &[(&str, loom_ui_core::Color, loom_ui_core::Color, Need)] = &[
        ("body text on the panel", TEXT, PANEL_FILL, Text),
        (
            "body text on a raised fill: open tab, dialog, card, hover text",
            TEXT,
            RAISED,
            Text,
        ),
        (
            "quiet text on the panel: details, closed tabs, placeholders",
            QUIET,
            PANEL_FILL,
            Text,
        ),
        (
            "quiet text on a raised fill: a browser field's placeholder",
            QUIET,
            RAISED,
            Text,
        ),
        (
            "a warning or an error in the stats bar, its bold word too",
            ERROR_TEXT,
            PANEL_FILL,
            Text,
        ),
        (
            "an inspector warning's word and reason on the panel",
            ERROR_TEXT,
            PANEL_FILL,
            Text,
        ),
        (
            "a warning's word on a raised fill: the warning red's tint",
            WARNING_TINT,
            RAISED,
            Text,
        ),
        ("a refused field's border on a raised fill", ERROR_TEXT, RAISED, Mark),
        ("a family icon on a browser row", ICON_COLOUR, FLOATING_PANEL.fill, Mark),
        ("a family icon in the inspector's title", ICON_COLOUR, PANEL_FILL, Mark),
        (
            "a family icon on the browser's highlighted row",
            ICON_COLOUR,
            HIGHLIGHTED_ROW.fill,
            Mark,
        ),
        (
            "a warning's or an error's triangle on the panel",
            ERROR_TEXT,
            PANEL_FILL,
            Mark,
        ),
        ("selected text in a field", TEXT, SELECTION, Text),
        ("a row's text while it is lit as a drop target", TEXT, SELECTION, Text),
        ("a text field's border, its only edge", FIELD.border, FIELD.fill, Mark),
        ("a select's border, its only edge", select().border, PANEL_FILL, Mark),
        (
            "a select's text on its raised fill (8.85:1)",
            select().colour,
            select().background,
            Text,
        ),
        (
            "a select's open mark on its raised fill",
            select().mark,
            select().background,
            Mark,
        ),
        (
            "a browser field's edge, on the browser",
            FIELD_EDGE,
            FLOATING_PANEL.fill,
            Mark,
        ),
        ("the open right-column tab's border", FIELD_EDGE, PANEL_FILL, Mark),
        ("the Outline's chosen row's border", FIELD_EDGE, PANEL_FILL, Mark),
        ("a developer switch's track while off", CONTROL_EDGE, PANEL_FILL, Mark),
        (
            "a developer switch's knob on its off track",
            PANEL_FILL,
            CONTROL_EDGE,
            Mark,
        ),
        ("a developer switch's track while on", ACCENT, PANEL_FILL, Mark),
        ("a developer switch's knob on its on track", PANEL_FILL, ACCENT, Mark),
        ("a slider's thumb and fill, on the panel", ACCENT, PANEL_FILL, Mark),
        ("a slider's fill against its track", ACCENT, EDGE, Mark),
        (
            "a slider's track, on the panel (1.76:1)",
            EDGE,
            PANEL_FILL,
            // Brylie, 2026-11-27. WCAG 2.2 Understanding 1.4.11 asks 3:1
            // of what identifies a control and its state; a track that
            // passed would need a grey too close to the amber fill to tell
            // the two apart (1.08:1 for the quiet colour).
            Exempt("the thumb and fill carry the value at 3:1 or more; the track only shows the range"),
        ),
        ("a refused field's outline", ERROR_TEXT, PANEL_FILL, Mark),
    ];
    let failing: Vec<String> = rows
        .iter()
        .filter_map(|&(what, fg, bg, need)| {
            if let Need::Exempt(why) = need {
                assert!(!why.is_empty(), "{what}: an exempt row says why");
            }
            let ratio = loom_style::measure::contrast_ratio(fg, bg);
            (ratio < need.ratio()).then(|| format!("{what}: {ratio:.2}:1, needs {}:1", need.ratio()))
        })
        .collect();
    assert!(failing.is_empty(), "{}", failing.join("\n"));
}

/// A select has a raised fill, so it reads apart from a text field, which
/// is an outline on the panel (#901): its text on that fill and its edge on
/// the panel are pinned, so a token that drifts shows here first.
#[test]
fn a_select_reads_apart_from_a_text_field() {
    use super::{FIELD, FIELD_EDGE, PANEL_FILL, RAISED, TEXT, select};
    use loom_style::measure::contrast_ratio;
    assert_ne!(select().background, FIELD.fill, "a select is filled, a field is not");
    assert_eq!(select().background, RAISED);
    let near = |got: f32, want: f32| (got - want).abs() < 0.01;
    let text = contrast_ratio(TEXT, RAISED);
    assert!(near(text, 8.85), "the text on its fill: {text:.2}:1");
    let edge = contrast_ratio(FIELD_EDGE, PANEL_FILL);
    assert!(near(edge, 7.12), "its edge on the panel: {edge:.2}:1");
}

mod behaviour;
mod literals;

use literals::{Finding, What};

/// The crates the literal rule reads: the three that draw.
const READ: [&str; 3] = ["loom-app", "loom-canvas", "loom-ui"];

/// The repository's root folder.
fn repository() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// True for a file the rule leaves out: a test file, or one under a
/// `tests` folder, since tests may write a value to check it.
fn is_test(path: &std::path::Path) -> bool {
    let name = path.file_name().unwrap().to_string_lossy();
    name == "tests.rs" || name.ends_with("_tests.rs") || path.components().any(|c| c.as_os_str() == "tests")
}

/// Every `.rs` and `.wgsl` file under `dir`, test files left out, as paths
/// from the repository's root.
fn sources_under(dir: &std::path::Path, files: &mut Vec<String>) {
    let root = repository().canonicalize().expect("the repository");
    for entry in std::fs::read_dir(dir).expect("a source folder") {
        let path = entry.expect("a source entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "tests") {
                sources_under(&path, files);
            }
            continue;
        }
        let kind = path.extension().and_then(|e| e.to_str());
        if matches!(kind, Some("rs" | "wgsl")) && !is_test(&path) {
            let full = path.canonicalize().expect("a source file");
            files.push(full.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"));
        }
    }
}

/// What each file the rule reads writes, by path from the repository's
/// root: `style.rs` by its stricter scan, a shader by the WGSL scan, the
/// rest by the Rust scan.
fn scanned() -> Vec<(String, Vec<Finding>)> {
    let mut files = Vec::new();
    for krate in READ {
        let before = files.len();
        sources_under(&repository().join("crates").join(krate).join("src"), &mut files);
        let read = &files[before..];
        assert!(
            read.iter().any(|f| f.ends_with(".rs")),
            "{krate}: the scan read no .rs file"
        );
        if krate == "loom-canvas" {
            assert!(
                read.iter().any(|f| f.ends_with(".wgsl")),
                "{krate}: the scan read no .wgsl file"
            );
        }
    }
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let source = std::fs::read_to_string(repository().join(&path)).expect("a readable source");
            let findings = if path == STYLE_RS {
                literals::scan_style(&source)
            } else if path.ends_with(".wgsl") {
                literals::scan_wgsl(&source)
            } else {
                literals::scan_rust(&source)
            };
            (path, findings)
        })
        .collect()
}

/// The app's style module: it names the definition's fields, so every
/// number in it counts.
const STYLE_RS: &str = "crates/loom-app/src/style.rs";

/// The app's sources.
const APP: &str = "crates/loom-app/src/";

/// The size calls the app has written only through `style.rs` since M1
/// (visual-system.md, acceptance criteria): a number in one is refused
/// outright there, never counted on the ratchet.
const KEPT_AT_ZERO: [&str; 4] = [".size(", "text_size(", ".radius(", ".border("];

/// One entry of the ratchet list: a file still allowed size literals, the
/// issue that empties it, and how many it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    /// The issue that empties the file.
    issue: u32,
    /// The file, from the repository's root.
    path: String,
    /// How many literals it holds.
    count: usize,
}

/// The issues that may own a ratchet entry: the M2.5 issues after #942,
/// each of which empties its files. #949 deletes the list.
const OWNERS: [u32; 7] = [943, 944, 945, 946, 947, 948, 949];

/// The ratchet list's entries, from its text: one `<issue> <path> <count>`
/// per line, under comment lines. A line in any other shape is an error, so
/// no entry is read without its issue.
fn ratchet(text: &str) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        let entry = match parts.as_slice() {
            [issue, path, count] => issue.parse().ok().zip(count.parse().ok()).map(|(issue, count)| Entry {
                issue,
                path: (*path).to_owned(),
                count,
            }),
            _ => None,
        };
        entries.push(entry.ok_or_else(|| format!("ratchet line {}: not `<issue> <path> <count>`: {line}", n + 1))?);
    }
    Ok(entries)
}

/// The literal rule over what the scan found: every problem, or none. A
/// colour anywhere fails. A number constant on the behaviour list is
/// allowed; every other literal counts toward its file, and each file's
/// count must be its ratchet entry's exactly, with an owner that empties
/// it. A behaviour entry whose file holds no constant of its name fails.
fn literal_problems(
    scanned: &[(String, Vec<Finding>)],
    entries: &[Entry],
    behaviour: &[behaviour::Behaviour],
) -> Vec<String> {
    let mut problems = Vec::new();
    let allowed = |path: &str, name: &str| behaviour.iter().any(|b| b.file == path && b.name == name);
    let mut counts = std::collections::BTreeMap::new();
    for (path, findings) in scanned {
        let mut count = 0;
        for finding in findings {
            match &finding.what {
                What::Colour => problems.push(format!(
                    "{path}:{}: a colour built outside the style definition",
                    finding.line
                )),
                What::SizeCall(call) if path.starts_with(APP) && path != STYLE_RS && KEPT_AT_ZERO.contains(call) => {
                    problems.push(format!(
                        "{path}:{}: a number in `{call}`, which the app has written only through style.rs since M1",
                        finding.line
                    ))
                }
                What::Constant(name) if allowed(path, name) => {}
                _ => count += 1,
            }
        }
        if count > 0 {
            counts.insert(path.as_str(), count);
        }
    }
    for b in behaviour {
        assert!(
            !b.reason.is_empty(),
            "{} {}: a behaviour entry says why",
            b.file,
            b.name
        );
        let holds = scanned.iter().any(|(path, findings)| {
            path == b.file && findings.iter().any(|f| f.what == What::Constant(b.name.to_owned()))
        });
        if !holds {
            problems.push(format!(
                "{}: no number constant {} for its behaviour entry",
                b.file, b.name
            ));
        }
    }
    let mut listed = std::collections::BTreeSet::new();
    for entry in entries {
        if !listed.insert(entry.path.as_str()) {
            problems.push(format!("{}: listed twice in the ratchet", entry.path));
        }
        if !OWNERS.contains(&entry.issue) {
            problems.push(format!("{}: #{} is no issue that empties it", entry.path, entry.issue));
        }
        let found = counts.get(entry.path.as_str()).copied().unwrap_or(0);
        if entry.count == 0 {
            problems.push(format!("{}: an entry at 0 is removed", entry.path));
        } else if found != entry.count {
            problems.push(format!(
                "{}: holds {found} literals, the ratchet says {}; lower the entry in the same change",
                entry.path, entry.count
            ));
        }
    }
    for (path, count) in &counts {
        if !listed.contains(path) {
            problems.push(format!(
                "{path}: {count} literals and no ratchet entry naming the issue that empties it"
            ));
        }
    }
    problems
}

/// Outside the style definition, the sources of `loom-app`, `loom-canvas`,
/// and `loom-ui` build no colour, and every size literal and number
/// constant left is either on the behaviour list, with its reason, or
/// counted exactly on the ratchet list under the issue that empties its
/// file (visual-system.md, The literal rule). `style.rs` counts every
/// number it holds. The scan fails if it read no Rust file of a crate or no
/// shader of the canvas.
#[test]
fn no_style_is_written_outside_the_definition() {
    let scanned = scanned();
    let entries = ratchet(include_str!("ratchet.txt")).expect("a well-formed ratchet list");
    let problems = literal_problems(&scanned, &entries, behaviour::BEHAVIOUR);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The ratchet list is written in one block per issue, so no two issues
/// edit the same lines: each issue's entries sit together, under its
/// heading.
#[test]
fn the_ratchet_list_is_one_block_per_issue() {
    let text = include_str!("ratchet.txt");
    let mut seen: Vec<u32> = Vec::new();
    for entry in ratchet(text).unwrap() {
        if seen.last() != Some(&entry.issue) {
            assert!(
                !seen.contains(&entry.issue),
                "#{}: its entries are in one block",
                entry.issue
            );
            seen.push(entry.issue);
            assert!(
                text.contains(&format!("## #{}", entry.issue)),
                "#{}: its block has a heading",
                entry.issue
            );
        }
    }
}

/// The checks behind the literal test fail where they should: a colour, a
/// file with literals and no entry, a count that differs, an entry at 0, an
/// entry with no issue that empties it, a malformed line, and a behaviour
/// entry whose file has no constant of that name.
#[test]
fn the_literal_checks_fail_where_they_should() {
    use behaviour::Behaviour;
    let at = |line, what| Finding { line, what };
    let scanned = vec![
        (
            "a.rs".to_owned(),
            vec![
                at(1, What::SizeCall("Shape::new(")),
                at(2, What::Constant("MIN_ZOOM".into())),
            ],
        ),
        ("b.rs".to_owned(), vec![at(3, What::SizeField)]),
    ];
    let app_size = vec![(
        "crates/loom-app/src/toolbar.rs".to_owned(),
        vec![at(4, What::SizeCall(".size("))],
    )];
    let toolbar = [Entry {
        issue: 948,
        path: "crates/loom-app/src/toolbar.rs".to_owned(),
        count: 1,
    }];
    let problems = literal_problems(&app_size, &toolbar, &[]);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("toolbar.rs:4: a number in `.size(`")),
        "{problems:?}"
    );
    let zoom = Behaviour {
        file: "a.rs",
        name: "MIN_ZOOM",
        reason: "the camera",
    };
    let entry = |issue, path: &str, count| Entry {
        issue,
        path: path.to_owned(),
        count,
    };
    let good = [entry(945, "a.rs", 1), entry(948, "b.rs", 1)];
    assert_eq!(
        literal_problems(&scanned, &good, std::slice::from_ref(&zoom)),
        Vec::<String>::new()
    );

    let fails = |scanned: &[(String, Vec<Finding>)], entries: &[Entry], behaviour: &[Behaviour], expect: &str| {
        let problems = literal_problems(scanned, entries, behaviour);
        assert!(problems.iter().any(|p| p.contains(expect)), "{expect}: {problems:?}");
    };
    let mut coloured = scanned.clone();
    coloured[1].1.push(at(9, What::Colour));
    fails(&coloured, &good, std::slice::from_ref(&zoom), "b.rs:9: a colour");
    fails(
        &scanned,
        &good[..1],
        std::slice::from_ref(&zoom),
        "b.rs: 1 literals and no ratchet entry",
    );
    fails(
        &scanned,
        &[entry(945, "a.rs", 2), good[1].clone()],
        std::slice::from_ref(&zoom),
        "holds 1 literals, the ratchet says 2",
    );
    fails(
        &scanned,
        &[good[0].clone(), good[1].clone(), entry(945, "c.rs", 0)],
        std::slice::from_ref(&zoom),
        "an entry at 0",
    );
    fails(
        &scanned,
        &[entry(942, "a.rs", 1), good[1].clone()],
        std::slice::from_ref(&zoom),
        "#942 is no issue",
    );
    fails(&scanned, &good, &[], "a.rs: holds 2 literals");
    let gone = Behaviour {
        file: "b.rs",
        name: "MIN_ZOOM",
        reason: "moved",
    };
    fails(&scanned, &good, &[zoom, gone], "b.rs: no number constant MIN_ZOOM");
    assert!(ratchet("945 a.rs").is_err(), "a line with no count");
    assert!(ratchet("a.rs 3").is_err(), "a line with no issue");
    assert_eq!(ratchet("# a heading\n\n945 a.rs 3\n").unwrap(), [entry(945, "a.rs", 3)]);
}

/// The scan reads every crate the rule names, Rust and the canvas's
/// shaders, and leaves test files out.
#[test]
fn the_scan_reads_each_crates_sources_and_no_tests() {
    let scanned = scanned();
    for krate in READ {
        let prefix = format!("crates/{krate}/src/");
        assert!(
            scanned.iter().filter(|(p, _)| p.starts_with(&prefix)).count() > 10,
            "{krate}"
        );
    }
    assert!(scanned.iter().any(|(p, _)| p == "crates/loom-canvas/src/canvas.wgsl"));
    assert!(scanned.iter().any(|(p, _)| p == STYLE_RS));
    assert!(!scanned.iter().any(|(p, _)| is_test(std::path::Path::new(p))));
}

/// The colours the canvas mixed where it drew them are named functions of
/// the definition now: no `mix` or `clock_mark_colour` is left in the
/// canvas, no `CABLE_OPACITY` constant, and no alpha factor on the
/// assignment colour, so the clock mark, a turned-off assignment, and the
/// cables' dimming read their tokens (visual-system.md, Where today's
/// values go).
#[test]
fn the_canvas_mixes_live_in_the_definition() {
    let scanned = scanned();
    let canvas: Vec<&String> = scanned
        .iter()
        .map(|(path, _)| path)
        .filter(|p| p.starts_with("crates/loom-canvas/src/"))
        .collect();
    for path in canvas {
        let source = std::fs::read_to_string(repository().join(path)).unwrap();
        for gone in ["fn mix(", "fn clock_mark_colour(", "CABLE_OPACITY", "assignment.a *"] {
            assert!(!source.contains(gone), "{path} still holds `{gone}`");
        }
    }
    let style = loom_style::DARK;
    assert_eq!(style.canvas.cable_dim, 0.4);
    assert_eq!(style.canvas.assignment_off_alpha, 0.4);
}

/// The canvas's arc shape (`gpu::Arc`) is built only under the name
/// `ArcShape`, which the literal rule reads by its radius and thickness. Its
/// plain name is also `std::sync::Arc`'s, so the scan cannot read
/// `Arc::new(`: an import of `gpu::Arc` under another name, or an
/// `Arc::new(` in `gpu.rs`, where the type lives, would let a size past it.
#[test]
fn the_arc_shape_is_built_only_as_arc_shape() {
    for (path, _) in scanned()
        .iter()
        .filter(|(p, _)| p.starts_with("crates/loom-canvas/src/"))
    {
        let source = std::fs::read_to_string(repository().join(path)).unwrap();
        for (n, line) in source.lines().enumerate() {
            if line.contains("gpu::Arc") && !line.contains("gpu::Arc as ArcShape") {
                panic!("{path}:{}: import the arc shape as `ArcShape`: {line}", n + 1);
            }
        }
        if path.ends_with("/gpu.rs") {
            assert!(
                !source.contains("Arc::new("),
                "{path}: build an arc as `ArcShape::new(`"
            );
        }
    }
}

/// The status bar's orange warning colour is gone (visual-system.md,
/// Status messages; F2): no source of the drawing crates or of the style
/// definition names `WARNING_TEXT` or the chrome's `warning_text`, so a
/// warning takes the error colour and its word.
#[test]
fn the_warning_colour_is_gone() {
    let mut files = Vec::new();
    for krate in ["loom-app", "loom-canvas", "loom-ui", "loom-style"] {
        sources_under(&repository().join("crates").join(krate).join("src"), &mut files);
    }
    assert!(files.len() > 50, "the scan read the sources");
    for file in files {
        let text = std::fs::read_to_string(repository().join(&file)).expect("a source file");
        assert!(!text.contains("WARNING_TEXT"), "{file} names WARNING_TEXT");
        assert!(
            !text.contains("chrome.warning_text"),
            "{file} names chrome.warning_text"
        );
    }
}

/// Every family names an icon the style definition draws, and so does the
/// sub-patch, which has no family: the engine core keeps the names, the
/// style the drawings (visual-system.md, The icons' path data).
#[test]
fn every_family_and_the_sub_patch_has_an_icon() {
    for family in loom_core::Family::ALL {
        assert!(
            loom_style::DARK.icon(family.icon()).is_some(),
            "{} names `{}`",
            family.label(),
            family.icon()
        );
    }
    assert!(loom_style::DARK.icon("sub_patch").is_some());
    assert!(loom_style::DARK.icon("nothing").is_none());
}
