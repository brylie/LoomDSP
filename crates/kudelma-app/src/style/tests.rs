/// Quiet text stays readable wherever it sits: secondary text on the
/// panels and on the browser's highlighted row, a closed tab's title,
/// and a quiet pick list's handle and placeholder, all at 4.5:1 or
/// more (WCAG 1.4.3).
#[test]
fn quiet_text_meets_contrast() {
    use kudelma_style::{floors::TEXT_CONTRAST as MIN_TEXT_CONTRAST, measure::contrast_ratio};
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
    use kudelma_style::measure::contrast_ratio;
    let canvas = kudelma_style::DARK;
    for fill in [super::PANEL_FILL, super::RAISED] {
        assert!(
            contrast_ratio(super::ICON_COLOUR, fill) >= kudelma_style::floors::MARK_CONTRAST,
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
            contrast_ratio(mark, fill) >= kudelma_style::floors::MARK_CONTRAST,
            "{mark:?} on {fill:?}"
        );
    }
    assert!(
        contrast_ratio(canvas.surfaces.text, canvas.surfaces.control_track) >= kudelma_style::floors::TEXT_CONTRAST
    );
}

/// The check box look the runtime reads (`check_look`) meets 3:1 on both
/// panels (WCAG 2.2, SC 1.4.11): an off box's edge and an on box's fill
/// against the panel, the mark against the fill, and the focus ring around
/// either against the panel.
#[test]
fn the_check_box_look_meets_contrast() {
    use kudelma_style::measure::contrast_ratio;
    let look = super::check_look();
    let ring = super::focus_ring().color;
    assert!(
        contrast_ratio(look.mark, look.fill) >= kudelma_style::floors::MARK_CONTRAST,
        "the mark on the fill"
    );
    for panel in [super::PANEL_FILL, super::RAISED] {
        for (what, colour) in [("edge", look.edge), ("fill", look.fill), ("ring", ring)] {
            let ratio = contrast_ratio(colour, panel);
            assert!(
                ratio >= kudelma_style::floors::MARK_CONTRAST,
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
    use kudelma_style::measure::contrast_ratio;
    let ring = super::focus_ring();
    assert!(ring.width >= kudelma_style::floors::FOCUS_WIDTH, "{} px", ring.width);
    for (name, fill) in [
        ("the panel", super::PANEL_FILL),
        ("a card", super::RAISED),
        ("the highlighted row", super::HIGHLIGHTED_ROW.fill),
    ] {
        let ratio = contrast_ratio(ring.color, fill);
        assert!(ratio >= kudelma_style::floors::MARK_CONTRAST, "on {name}: {ratio:.2}:1");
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
    use kudelma_style::measure::contrast_ratio;
    let scroll = super::scroll();
    assert_eq!((scroll.width, scroll.inset, scroll.radius), (6.0, 2.0, 3.0));
    let ratio = contrast_ratio(scroll.thumb, super::PANEL_FILL);
    assert!(ratio >= kudelma_style::floors::MARK_CONTRAST, "{ratio:.2}:1");
}

/// The ring's reach is the room a scroll container keeps around its
/// content, so a focused part at its edge keeps its whole ring.
#[test]
fn a_scroll_container_keeps_room_for_the_ring() {
    let ring = super::focus_ring();
    assert_eq!(super::scroll().ring, ring.offset + ring.width);
}

/// A note in the panel style's quiet colour reads at 4.5:1 or more
/// against the panel (WCAG 2.2, 1.4.3), and a mark, such as a check box's
/// tick, at 3:1 or more (1.4.11).
#[test]
fn a_quiet_note_and_a_mark_read_against_the_panel() {
    use kudelma_style::measure::contrast_ratio;
    let panel = super::PANEL_FILL;
    let style = crate::drawing::panel_style();
    let note = contrast_ratio(style.quiet, panel);
    assert!(note >= kudelma_style::floors::TEXT_CONTRAST, "the note: {note:.2}:1");
    let mark = contrast_ratio(style.mark, panel);
    assert!(mark >= kudelma_style::floors::MARK_CONTRAST, "the mark: {mark:.2}:1");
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
    use kudelma_style::{floors::TEXT_CONTRAST as MIN_TEXT_CONTRAST, measure::contrast_ratio};
    let fill = super::PANEL_FILL;
    let hover = super::RAISED;
    let text = super::TEXT;
    let edge = super::QUIET;
    const { assert!(super::MENU_BORDER >= 1.0, "an edge one pixel wide at least") };
    for background in [
        kudelma_style::DARK.surfaces.canvas,
        kudelma_style::DARK.surfaces.tile,
        fill,
    ] {
        let ratio = contrast_ratio(edge, background);
        assert!(ratio >= kudelma_style::floors::MARK_CONTRAST, "menu edge {ratio:.2}:1");
        // The module browser's floating panel has no shadow either, so its
        // outline is its only edge, as a menu's is.
        let floating = contrast_ratio(super::FLOATING_PANEL.border, background);
        assert!(
            floating >= kudelma_style::floors::MARK_CONTRAST,
            "floating panel edge {floating:.2}:1"
        );
    }
    for (state, under) in [("normal", fill), ("hovered", hover)] {
        let label = contrast_ratio(text, under);
        assert!(label >= MIN_TEXT_CONTRAST, "{state} text {label:.2}:1");
        let quiet = contrast_ratio(edge, under);
        assert!(
            quiet >= kudelma_style::floors::TEXT_CONTRAST,
            "{state} quiet text {quiet:.2}:1"
        );
    }
}

/// The panel background the role tokens are set for: the one dark theme's
/// (`boot.rs`). A light theme needs a token table of its own.
const ROLE_BACKGROUND: kudelma_ui_core::Color = kudelma_ui_core::Color::rgb8(0x22, 0x24, 0x2A);

/// One role's rows of the token table: its name and tokens, text on fill
/// for normal, hovered, pressed, and off, fill on the background for the
/// same, and hovered and pressed against normal.
type Row = (&'static str, super::RoleTokens, [f32; 4], [f32; 4], [f32; 2]);

/// Every role's tokens meet visual-system.md, Role tokens, and match its
/// table to two decimals: text at least 4.5:1 on its fill (or on the
/// background, for a state with no fill) in every state; hovered a visible
/// step from normal (1.1:1 or more) and pressed a further one (1.3:1 or
/// more) for a filled role, and plain's hover at least 1.5:1 on the
/// background, with pressed a further step. A raised role is raised while
/// it waits and hovers, and sunk while it is held, so a press never rests
/// on colour alone. A raised fill needs no 3:1 against the bar: its label
/// at 4.5:1 is what identifies it, as a module's button (ADR-0093), and the
/// window's outline comes back with increased contrast.
#[test]
fn the_role_tokens_meet_their_table() {
    use super::{DANGER, PLAIN, PRIMARY, RoleState, SECONDARY};
    use kudelma_style::measure::contrast_ratio;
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
            [5.77, 5.75, 9.10, 5.54],
            [2.31, 2.70, 1.47, 1.28],
            [1.17, 1.58],
        ),
        (
            "danger",
            DANGER,
            [7.73, 9.78, 5.47, 5.01],
            [6.22, 7.87, 4.40, 1.46],
            [1.27, 1.41],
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
                text(*state) >= kudelma_style::floors::TEXT_CONTRAST,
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
            assert!(steps[0] >= 1.1 && steps[1] >= 1.3, "{name}: no state is lost");
            assert!(
                tokens.normal.relief.is_raised() && tokens.hovered.relief.is_raised(),
                "{name}: raised while it waits"
            );
            assert!(
                tokens.pressed.relief.sink > 0.0 && !tokens.pressed.relief.is_raised(),
                "{name}: sunk while held"
            );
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
    use kudelma_style::measure::contrast_ratio;
    let dialog = super::DIALOG;
    let link = super::LINK;
    let on_dialog = contrast_ratio(link.colour, dialog.fill);
    assert!(
        on_dialog >= kudelma_style::floors::TEXT_CONTRAST,
        "on the dialog: {on_dialog:.2}:1"
    );
    let beside_text = contrast_ratio(link.colour, dialog.text);
    assert!(
        beside_text >= kudelma_style::floors::MARK_CONTRAST || link.underline,
        "{beside_text:.2}:1 against the body text, and no underline"
    );
    let quiet = contrast_ratio(super::QUIET, dialog.fill);
    assert!(
        quiet >= kudelma_style::floors::TEXT_CONTRAST,
        "quiet text on the dialog: {quiet:.2}:1"
    );
}

/// The module browser's highlighted row keeps its text readable on its
/// fill, and its outline stands out at 3:1 or more against the panel
/// (1.4.3, 1.4.11).
#[test]
fn the_highlighted_row_reads_and_stands_out() {
    use kudelma_style::measure::contrast_ratio;
    let panel = super::FLOATING_PANEL;
    let row = super::HIGHLIGHTED_ROW;
    let text = contrast_ratio(panel.text, row.fill);
    assert!(
        text >= kudelma_style::floors::TEXT_CONTRAST,
        "text on the row: {text:.2}:1"
    );
    let quiet = contrast_ratio(super::QUIET, row.fill);
    assert!(
        quiet >= kudelma_style::floors::TEXT_CONTRAST,
        "quiet text on the row: {quiet:.2}:1"
    );
    let outline = contrast_ratio(row.border, panel.fill);
    assert!(
        outline >= kudelma_style::floors::MARK_CONTRAST,
        "the outline: {outline:.2}:1"
    );
}

/// Your patches' picked row is a state, so its outline is a mark at 3:1 or
/// more on the dialog and on the row's own fill, and its text reads on the
/// row (WCAG 2.2, SC 1.4.11 and 1.4.3).
#[test]
fn your_patches_picked_row_reads_and_stands_out() {
    use kudelma_style::measure::contrast_ratio;
    let dialog = super::DIALOG;
    for (what, under) in [("the dialog", dialog.fill), ("the picked row", super::RAISED)] {
        let ratio = contrast_ratio(super::PICKED_BORDER, under);
        assert!(
            ratio >= kudelma_style::floors::MARK_CONTRAST,
            "the outline on {what}: {ratio:.2}:1"
        );
    }
    let text = contrast_ratio(dialog.text, super::RAISED);
    assert!(
        text >= kudelma_style::floors::TEXT_CONTRAST,
        "text on the row: {text:.2}:1"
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
            Self::Text => kudelma_style::floors::TEXT_CONTRAST,
            Self::Mark => kudelma_style::floors::MARK_CONTRAST,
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
/// box, the scroll thumb, the menus, a quiet note, links, the highlighted
/// row, the family swatches, and the canvas's own marks.
///
/// One row is exempt, with its reason beside it: a slider's track.
#[test]
fn every_colour_pair_the_app_draws_meets_its_minimum() {
    use super::*;
    use Need::{Exempt, Mark, Text};
    let rows: &[(&str, kudelma_ui_core::Color, kudelma_ui_core::Color, Need)] = &[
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
        (
            "a text field's edge, inside on its well",
            FIELD.border,
            FIELD.fill,
            Mark,
        ),
        (
            "a text field's edge, outside on the panel",
            FIELD.border,
            PANEL_FILL,
            Mark,
        ),
        (
            "a select's value in its well",
            select().colour,
            select().background,
            Text,
        ),
        (
            "a select's value in its hovered well",
            select().colour,
            select().hovered.unwrap(),
            Text,
        ),
        (
            "a select's down mark in its well",
            select().mark,
            select().background,
            Mark,
        ),
        (
            "a select's down mark in its hovered well",
            select().mark,
            select().hovered.unwrap(),
            Mark,
        ),
        ("a field's hint in its well", QUIET, WELL, Text),
        (
            "a browser field's edge, on the browser",
            FIELD_EDGE,
            FLOATING_PANEL.fill,
            Mark,
        ),
        (
            "the line at the left of the Outline's current row, on its raised fill",
            TEXT,
            RAISED,
            Mark,
        ),
        ("a switch's track while off", CONTROL_EDGE, PANEL_FILL, Mark),
        ("a switch's knob on its off track", PANEL_FILL, CONTROL_EDGE, Mark),
        ("a switch's track while on", ACCENT, PANEL_FILL, Mark),
        ("a switch's knob on its on track", PANEL_FILL, ACCENT, Mark),
        ("a slider's thumb and fill, on the panel", ACCENT, PANEL_FILL, Mark),
        ("a slider's fill against its track", ACCENT, SLIDER_TRACK, Mark),
        (
            "a rule between parts of the window, on the panel",
            EDGE,
            PANEL_FILL,
            Mark,
        ),
        (
            "a rule between parts of the window, beside the canvas",
            EDGE,
            kudelma_style::DARK.surfaces.canvas,
            Mark,
        ),
        ("a rule in a dialog, on its raised fill", RAISED_EDGE, RAISED, Mark),
        (
            "a slider's track, on the panel (1.76:1)",
            SLIDER_TRACK,
            PANEL_FILL,
            // Brylie, 2026-11-27. WCAG 2.2 Understanding 1.4.11 asks 3:1
            // of what identifies a control and its state; a track that
            // passed would need a grey too close to the amber fill to tell
            // the two apart (1.08:1 for the quiet colour).
            Exempt("the thumb and fill carry the value at 3:1 or more; the track only shows the range"),
        ),
        ("a refused field's outline", ERROR_TEXT, PANEL_FILL, Mark),
        // The sidebar is on the tile's surface (visual-system.md, The
        // sidebar), so what it draws is measured there too.
        ("body text on the sidebar", TEXT, SIDEBAR_FILL, Text),
        (
            "quiet text on the sidebar: a description, a section heading, a closed tab",
            QUIET,
            SIDEBAR_FILL,
            Text,
        ),
        ("the open tab's line, on the sidebar", TEXT, SIDEBAR_FILL, Mark),
        ("the Help icon, on the sidebar", TEXT, SIDEBAR_FILL, Mark),
        (
            "a family icon in the inspector's title",
            ICON_COLOUR,
            SIDEBAR_FILL,
            Mark,
        ),
        (
            "an inspector warning's word and reason, on the sidebar",
            WARNING_TINT,
            SIDEBAR_FILL,
            Text,
        ),
        (
            "a warning's triangle and a refused field's outline, on the sidebar",
            ERROR_TEXT,
            SIDEBAR_FILL,
            Mark,
        ),
        ("a slider's thumb and fill, on the sidebar", ACCENT, SIDEBAR_FILL, Mark),
        (
            "a switch's track while off, on the sidebar",
            CONTROL_EDGE,
            SIDEBAR_FILL,
            Mark,
        ),
        ("a switch's track while on, on the sidebar", ACCENT, SIDEBAR_FILL, Mark),
        (
            "a text field's border, on the sidebar",
            FIELD.border,
            SIDEBAR_FILL,
            Mark,
        ),
        (
            "the canvas, past the sidebar's edge",
            kudelma_style::DARK.surfaces.canvas,
            SIDEBAR_FILL,
            Exempt("the edge is the tone and the shadow; nothing there is a control"),
        ),
    ];
    let failing: Vec<String> = rows
        .iter()
        .filter_map(|&(what, fg, bg, need)| {
            if let Need::Exempt(why) = need {
                assert!(!why.is_empty(), "{what}: an exempt row says why");
            }
            let ratio = kudelma_style::measure::contrast_ratio(fg, bg);
            (ratio < need.ratio()).then(|| format!("{what}: {ratio:.2}:1, needs {}:1", need.ratio()))
        })
        .collect();
    assert!(failing.is_empty(), "{}", failing.join("\n"));
}

/// A select is a sunk well with no outline, as a value box is, and its
/// down mark is what tells it from a text field and says that it opens
/// (#901; designer, 2026-12-19): the well is no boundary at 3:1 on the
/// panel (1.05:1), so the mark and the value carry it, at 3:1 and 4.5:1 or
/// more in the well at rest and hovered. The values are pinned, so a token
/// that drifts shows here first.
#[test]
fn a_select_is_told_by_its_mark() {
    use super::{TEXT, TEXT_DIM, WELL, WELL_HOVERED, select};
    use kudelma_style::measure::contrast_ratio;
    let select = select();
    assert_eq!(select.background, WELL);
    assert_eq!(select.hovered, Some(WELL_HOVERED));
    assert_eq!(select.relief, kudelma_ui::paint::Relief::sunk(super::WELL_SHADE));
    assert_eq!(select.border_width * select.border.a, 0.0, "no outline");
    assert_eq!((select.colour, select.mark), (TEXT, TEXT_DIM));
    let near = |got: f32, want: f32| (got - want).abs() < 0.01;
    for (well, mark, value) in [(WELL, 6.21, 13.30), (WELL_HOVERED, 5.49, 11.76)] {
        let got = contrast_ratio(TEXT_DIM, well);
        assert!(near(got, mark), "the mark in {well:?}: {got:.2}:1");
        let got = contrast_ratio(TEXT, well);
        assert!(near(got, value), "the value in {well:?}: {got:.2}:1");
    }
}

mod behaviour;
mod literals;

use literals::{Finding, What};

/// The crates the literal rule reads: the three that draw.
const READ: [&str; 3] = ["kudelma-app", "kudelma-canvas", "kudelma-ui"];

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

/// Every file the rule reads, by path from the repository's root, sorted,
/// without scanning them: for the tests that need only the list.
fn scanned_paths() -> Vec<String> {
    let mut files = Vec::new();
    for krate in READ {
        let before = files.len();
        sources_under(&repository().join("crates").join(krate).join("src"), &mut files);
        let read = &files[before..];
        assert!(
            read.iter().any(|f| f.ends_with(".rs")),
            "{krate}: the scan read no .rs file"
        );
        if krate == "kudelma-canvas" {
            assert!(
                read.iter().any(|f| f.ends_with(".wgsl")),
                "{krate}: the scan read no .wgsl file"
            );
        }
    }
    files.sort();
    files
}

/// What each file the rule reads writes, by path from the repository's
/// root: `style.rs` by its stricter scan, a shader by the WGSL scan, the
/// rest by the Rust scan.
fn scanned() -> Vec<(String, Vec<Finding>)> {
    scanned_paths()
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
const STYLE_RS: &str = "crates/kudelma-app/src/style.rs";

/// The literal rule over what the scan found: every problem, or none. A
/// colour anywhere fails, and so does every size literal and every number
/// constant that is not on the behaviour list: no file is allowed one
/// (visual-system.md, The literal rule). A behaviour entry whose file holds
/// no constant of its name fails, so the list cannot keep a name that moved
/// or went.
fn literal_problems(scanned: &[(String, Vec<Finding>)], behaviour: &[behaviour::Behaviour]) -> Vec<String> {
    let mut problems = Vec::new();
    let allowed = |path: &str, name: &str| behaviour.iter().any(|b| b.file == path && b.name == name);
    for (path, findings) in scanned {
        for finding in findings {
            let line = finding.line;
            match &finding.what {
                What::Colour => problems.push(format!("{path}:{line}: a colour built outside the style definition")),
                What::Constant(name) if allowed(path, name) => {}
                What::Constant(name) => problems.push(format!(
                    "{path}:{line}: the number constant {name}: a token in the style definition, or a behaviour entry with its reason"
                )),
                What::SizeCall(call) => problems.push(format!(
                    "{path}:{line}: a number in `{call}`: take the size from the style definition"
                )),
                What::SizeField => problems.push(format!(
                    "{path}:{line}: a size in a field named for one: take it from the style definition"
                )),
                What::Number => problems.push(format!(
                    "{path}:{line}: a number in style.rs, which names the definition's fields and holds none"
                )),
            }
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
    problems
}

/// Outside the style definition, the sources of `kudelma-app`, `kudelma-canvas`,
/// and `kudelma-ui` build no colour and hold no size literal, and every number
/// constant left is on the behaviour list, with its reason
/// (visual-system.md, The literal rule). `style.rs` is read as every other
/// file. The scan fails if it read no Rust file of a crate or no shader of
/// the canvas.
#[test]
fn no_style_is_written_outside_the_definition() {
    let problems = literal_problems(&scanned(), behaviour::BEHAVIOUR);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The checks behind the literal test fail where they should: a colour, a
/// number in a size call, a size in a field named for one, a number
/// constant not on the behaviour list, and a behaviour entry whose file has
/// no constant of that name; a constant on the list passes.
#[test]
fn the_literal_checks_fail_where_they_should() {
    use behaviour::Behaviour;
    let at = |line, what| Finding { line, what };
    let zoom = Behaviour {
        file: "a.rs",
        name: "MIN_ZOOM",
        reason: "the camera",
    };
    let allowed = vec![("a.rs".to_owned(), vec![at(2, What::Constant("MIN_ZOOM".into()))])];
    assert_eq!(
        literal_problems(&allowed, std::slice::from_ref(&zoom)),
        Vec::<String>::new()
    );
    let fails = |found: What, behaviour: &[Behaviour], expect: &str| {
        let scanned = vec![(
            "a.rs".to_owned(),
            vec![at(2, What::Constant("MIN_ZOOM".into())), at(9, found)],
        )];
        let problems = literal_problems(&scanned, behaviour);
        assert!(problems.iter().any(|p| p.contains(expect)), "{expect}: {problems:?}");
    };
    let zoom_only = std::slice::from_ref(&zoom);
    fails(What::Colour, zoom_only, "a.rs:9: a colour");
    fails(
        What::SizeCall("Shape::new("),
        zoom_only,
        "a.rs:9: a number in `Shape::new(`",
    );
    fails(What::SizeField, zoom_only, "a.rs:9: a size in a field");
    fails(
        What::Constant("GAP".into()),
        zoom_only,
        "a.rs:9: the number constant GAP",
    );
    fails(What::Number, zoom_only, "a.rs:9: a number in style.rs");
    let gone = Behaviour {
        file: "b.rs",
        name: "MIN_ZOOM",
        reason: "moved",
    };
    let moved = Behaviour {
        file: "a.rs",
        name: "MIN_ZOOM",
        reason: "the camera",
    };
    fails(What::Colour, &[moved, gone], "b.rs: no number constant MIN_ZOOM");
}

/// The scan reads every crate the rule names, Rust and the canvas's
/// shaders, and leaves test files out.
#[test]
fn the_scan_reads_each_crates_sources_and_no_tests() {
    let scanned = scanned_paths();
    for krate in READ {
        let prefix = format!("crates/{krate}/src/");
        assert!(
            scanned.iter().filter(|p| p.starts_with(&prefix)).count() > 10,
            "{krate}"
        );
    }
    assert!(scanned.iter().any(|p| p == "crates/kudelma-canvas/src/canvas.wgsl"));
    assert!(scanned.iter().any(|p| p == STYLE_RS));
    assert!(!scanned.iter().any(|p| is_test(std::path::Path::new(p))));
}

/// The colours the canvas mixed where it drew them are named functions of
/// the definition now: no `mix` or `clock_mark_colour` is left in the
/// canvas, no `CABLE_OPACITY` constant, and no alpha factor on the
/// assignment colour, so the clock mark, a turned-off assignment, and the
/// cables' dimming read their tokens (visual-system.md, Where today's
/// values go).
#[test]
fn the_canvas_mixes_live_in_the_definition() {
    let scanned = scanned_paths();
    let canvas: Vec<&String> = scanned
        .iter()
        .filter(|p| p.starts_with("crates/kudelma-canvas/src/"))
        .collect();
    for path in canvas {
        let source = std::fs::read_to_string(repository().join(path)).unwrap();
        for gone in ["fn mix(", "fn clock_mark_colour(", "CABLE_OPACITY", "assignment.a *"] {
            assert!(!source.contains(gone), "{path} still holds `{gone}`");
        }
    }
    let style = kudelma_style::DARK;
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
    for path in scanned_paths()
        .iter()
        .filter(|p| p.starts_with("crates/kudelma-canvas/src/"))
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
    for krate in ["kudelma-app", "kudelma-canvas", "kudelma-ui", "kudelma-style"] {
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
    for family in kudelma_core::Family::ALL {
        assert!(
            kudelma_style::DARK.icon(family.icon()).is_some(),
            "{} names `{}`",
            family.label(),
            family.icon()
        );
    }
    assert!(kudelma_style::DARK.icon("sub_patch").is_some());
    assert!(kudelma_style::DARK.icon("nothing").is_none());
}

/// The raised orange buttons painted on `layer`: Primary at rest or under
/// the pointer. Lit shares the orange but is sunk, so it is not counted.
fn primaries(ui: &mut crate::ui_test::Ui, layer: kudelma_ui::Layer) -> usize {
    let tokens = super::Role::Primary.tokens();
    let fills = [tokens.normal.fill, tokens.hovered.fill];
    ui.painted(layer)
        .iter()
        .filter(|piece| match piece {
            kudelma_ui::paint::testing::Painted::Quad(quad) => {
                fills.contains(&Some(quad.fill)) && quad.relief.is_raised()
            }
            _ => false,
        })
        .count()
}

/// Orange marks the player's hand: a value they set, and the one main
/// action of a view, which is never more than one (visual-system.md,
/// Button roles, rule 2). So each view shows one Primary at most: the
/// window, with the Matrix's Add form open too, and a question over it.
#[test]
fn a_view_shows_one_primary_at_most() {
    use crate::{CanvasEvent, FileAction, Message};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    assert_eq!(primaries(&mut ui, kudelma_ui::Layer::Panels), 1, "Add module alone");
    ui.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Matrix)));
    ui.send(Message::Matrix(crate::matrix::Event::AddOpen));
    let _ = ui.redraw();
    assert!(ui.text("Create").is_some(), "the Add form is open");
    assert_eq!(
        primaries(&mut ui, kudelma_ui::Layer::Panels),
        1,
        "with the Add form open"
    );
    ui.app_mut().edit(|app| {
        app.session
            .controller
            .add_module(&kudelma_modules::osc::OSCILLATOR)
            .unwrap();
        app.commit();
    });
    ui.send(Message::File(FileAction::New));
    let _ = ui.redraw();
    assert!(ui.app().overlays.question.is_some(), "a question is open");
    assert!(primaries(&mut ui, kudelma_ui::Layer::Question) <= 1, "the question");
    assert_eq!(primaries(&mut ui, kudelma_ui::Layer::Panels), 1, "the window under it");
}

/// The style's font family token names the family `kudelma-ui` bundles and
/// sets the interface in, so the exported tokens say which font the app
/// draws with (ADR-0098).
#[test]
fn the_font_family_token_names_the_bundled_font() {
    assert_eq!(
        kudelma_style::DARK.type_scale.family,
        kudelma_ui::paint::INTERFACE_FAMILY
    );
}
