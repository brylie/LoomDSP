use super::*;
use std::collections::BTreeMap;

/// Every token's path, kind, and value, in the order the walk meets them.
fn tokens(style: &Style) -> Vec<(String, Kind, Value)> {
    let mut all = Vec::new();
    style.visit(|path, kind, value| all.push((path.to_string(), kind, value)));
    all
}

/// The walk reaches every token of every group: the count of tokens under
/// each group's path equals the count the macro gives the group, and the
/// whole walk equals the style's count.
#[test]
fn the_walk_reaches_every_field_of_every_group() {
    let mut walked: BTreeMap<String, usize> = BTreeMap::new();
    for (path, _, _) in tokens(&DARK) {
        let group = path.split('.').next().unwrap().to_owned();
        *walked.entry(group).or_default() += 1;
    }
    let expected = [
        ("roles", Roles::LEAVES),
        ("surfaces", Surfaces::LEAVES),
        ("canvas", Canvas::LEAVES),
        ("chrome", Chrome::LEAVES),
        ("buttons", Buttons::LEAVES),
        ("swatches", Swatches::LEAVES),
        ("type_scale", TypeScale::LEAVES),
        ("faces", Faces::LEAVES),
        ("icons", Icons::LEAVES),
        ("picture", Picture::LEAVES),
    ];
    for (group, leaves) in expected {
        assert_eq!(walked.get(group).copied().unwrap_or(0), leaves, "{group}");
    }
    assert_eq!(tokens(&DARK).len(), Style::LEAVES);
}

/// Each token has one path, made of its group and field joined by dots,
/// and the kinds of a few known tokens are as the visual system lists.
#[test]
fn every_token_has_one_path_and_a_kind() {
    let all = tokens(&DARK);
    let mut seen = std::collections::BTreeSet::new();
    for (path, _, _) in &all {
        assert!(seen.insert(path.clone()), "{path} twice");
        assert!(!path.is_empty() && !path.contains(".."), "{path}");
    }
    let kind = |want: &str| all.iter().find(|(p, _, _)| p == want).map(|(_, k, _)| *k);
    assert_eq!(kind("roles.audio"), Some(Kind::Colour));
    assert_eq!(kind("surfaces.tile"), Some(Kind::Colour));
    assert_eq!(kind("type_scale.small"), Some(Kind::Size));
    assert_eq!(kind("type_scale.line_height"), Some(Kind::Ratio));
    assert_eq!(kind("chrome.focus.width"), Some(Kind::Stroke));
    assert_eq!(kind("chrome.focus.gap"), Some(Kind::Spacing));
    assert_eq!(kind("swatches.base.red"), Some(Kind::Colour));
    assert_eq!(kind("buttons.plain.normal.fill"), Some(Kind::Colour));
    assert_eq!(kind("canvas.cable_dim"), Some(Kind::Ratio));
    assert_eq!(kind("faces.curve.width"), Some(Kind::Stroke));
    assert_eq!(kind("faces.min.response_curve.1"), Some(Kind::Size));
    assert_eq!(kind("canvas.trace.width"), Some(Kind::Size));
}

/// The fingerprint is the same for equal styles and moves when any one
/// token does, a colour or a number.
#[test]
fn the_fingerprint_moves_with_any_token() {
    assert_eq!(DARK.fingerprint(), DARK.clone().fingerprint());
    let mut colour = DARK;
    colour.roles.audio.r = 0.0;
    let mut number = DARK;
    number.canvas.cable_dim = 0.5;
    let mut deep = DARK;
    deep.buttons.plain.off.text.b = 0.0;
    for changed in [colour, number, deep] {
        assert_ne!(changed.fingerprint(), DARK.fingerprint());
    }
}

/// `Style::default` is the dark theme.
#[test]
fn the_default_style_is_dark() {
    assert_eq!(Style::default(), DARK);
}

/// Every dependency a `Cargo.toml` names, in any dependency table: plain,
/// build, dev, or a target's, as `name = ...` lines or as a
/// `[dependencies.<name>]` table of their own.
fn dependencies_in(manifest: &str) -> Vec<String> {
    let mut table = String::new();
    let mut names = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            table = rest.trim_end_matches(']').trim().to_owned();
            // `[dependencies.kudelma-ui]` or `[target.'cfg(unix)'.dependencies.kudelma-ui]`.
            for kind in ["dependencies.", "build-dependencies.", "dev-dependencies."] {
                if let Some((_, name)) = table.split_once(kind) {
                    names.push(name.to_owned());
                }
            }
            continue;
        }
        let in_list = ["dependencies", "build-dependencies", "dev-dependencies"]
            .iter()
            .any(|kind| table == *kind || table.ends_with(&format!(".{kind}")));
        if in_list {
            let name = line.split(['=', '.', ' ']).next().unwrap().trim().to_owned();
            names.push(name);
        }
    }
    names
}

/// The dependencies a crate's `Cargo.toml` names.
fn dependencies(crate_dir: &str) -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(crate_dir)
        .join("Cargo.toml");
    dependencies_in(&std::fs::read_to_string(&path).expect("a Cargo.toml"))
}

/// A manifest with its `[dev-dependencies]` table left out: what reaches a
/// user and the web build.
fn without_dev_dependencies(manifest: &str) -> String {
    let mut out = String::new();
    let mut dev = false;
    for line in manifest.lines() {
        if line.trim_start().starts_with('[') {
            dev = line.contains("dev-dependencies");
        }
        if !dev {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// `kudelma-style` depends on `kudelma-ui-core` alone, so it builds for the web,
/// and the canvas and the app read it. Its tests may read JSON
/// (`serde_json`, a dev-dependency, which reaches no user). That `kudelma-ui`
/// does not depend on it is checked in `kudelma-ui`'s own purity test, which a
/// change to `kudelma-ui`'s manifest runs (ADR-0051).
#[test]
fn the_definition_depends_on_kudelma_ui_core_alone() {
    let manifest = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .expect("a Cargo.toml");
    assert_eq!(
        dependencies_in(&without_dev_dependencies(&manifest)),
        ["kudelma-ui-core"]
    );
    assert_eq!(
        dependencies("kudelma-style"),
        ["kudelma-ui-core", "serde_json"],
        "serde_json for the tests only"
    );
    assert!(!dependencies("kudelma-ui-core").iter().any(|d| d == "kudelma-style"));
    assert!(dependencies("kudelma-canvas").iter().any(|d| d == "kudelma-style"));
    assert!(dependencies("kudelma-app").iter().any(|d| d == "kudelma-style"));
}

/// The manifest reader finds a dependency in every table that can hold
/// one, so a dependency cannot hide in a target table or a table of its
/// own.
#[test]
fn every_dependency_table_is_read() {
    let manifest = "\
[package]
name = \"x\"

[dependencies]
kudelma-ui-core.workspace = true

[target.'cfg(unix)'.dependencies]
libc = \"0.2\"

[dependencies.kudelma-style]
workspace = true

[dev-dependencies]
naga = { version = \"27\" }

[build-dependencies]
cc = \"1\"

[lints]
workspace = true
";
    assert_eq!(
        dependencies_in(manifest),
        ["kudelma-ui-core", "libc", "kudelma-style", "naga", "cc"]
    );
}

/// The chrome's lines that a player needs to find or operate a control are
/// marks: a text field's border and an off check box's edge are kind
/// Stroke, at least the mark width, and a refused field's border is twice
/// the field's, so it reads without colour (visual-system.md, Which lines
/// are marks, and Overlays).
#[test]
fn the_chromes_marks_are_strokes() {
    let all = tokens(&DARK);
    let token = |want: &str| {
        all.iter()
            .find(|(p, _, _)| p == want)
            .map(|(_, kind, value)| (*kind, value.number().unwrap_or_default()))
            .unwrap_or_else(|| panic!("{want}"))
    };
    for path in ["chrome.field.border", "chrome.check.border"] {
        let (kind, width) = token(path);
        assert_eq!(kind, Kind::Stroke, "{path}");
        assert!(width >= crate::floors::MARK_WIDTH, "{path}: {width}");
    }
    assert_eq!(DARK.chrome.field.invalid, 2.0 * DARK.chrome.field.border);
    assert_eq!(token("chrome.rule").0, Kind::Rule, "a rule only separates");
}

/// The edge of the body of a canvas control a player operates (a number, a
/// select, a toggle, a button, an XY pad) and the XY
/// pad's live ring are marks, kind Stroke at the mark width or more, as
/// the knob's ring is; a display box's edge only separates, and is a Rule
/// (visual-system.md, Which lines are marks; E6).
#[test]
fn the_canvas_controls_body_edges_are_marks() {
    let all = tokens(&DARK);
    let token = |want: &str| {
        all.iter()
            .find(|(p, _, _)| p == want)
            .map(|(_, kind, value)| (*kind, value.number().unwrap_or_default()))
            .unwrap_or_else(|| panic!("{want}"))
    };
    for path in ["canvas.controls.body_edge", "canvas.controls.xy_live_ring"] {
        let (kind, width) = token(path);
        assert_eq!(kind, Kind::Stroke, "{path}");
        assert!(width >= crate::floors::MARK_WIDTH, "{path}: {width}");
    }
    assert_eq!(
        token("canvas.controls.edge").0,
        Kind::Rule,
        "a display's box only separates"
    );
}

/// Every icon's path data uses only the commands M, L, H, V, C, S, A, and Z,
/// absolute or relative, so the rasteriser only ever reads lines, cubic
/// curves, and arcs (visual-system.md, How an icon is drawn).
#[test]
fn icon_paths_use_only_lines_curves_and_arcs() {
    let mut seen = 0;
    DARK.visit(|path, kind, value| {
        if let (Kind::Icon, Value::Icon((stroke, fill))) = (kind, value) {
            seen += 1;
            for data in [stroke, fill] {
                for c in data.chars().filter(char::is_ascii_alphabetic) {
                    assert!("MLHVCSAZmlhvcsaz".contains(c), "{path}: `{c}` in {data}");
                }
            }
            assert!(!stroke.is_empty() || !fill.is_empty(), "{path} draws something");
        }
    });
    assert_eq!(
        seen, 24,
        "nine family icons, the question mark, two triangles, the drop arrow, the window's five button icons, Help, the submenu's mark, the Outline's open mark, Remove, and the two pins"
    );
}

/// The icons are at least 3:1 on what they sit on: a family icon on the
/// header and on the panels (the browser, help), and a triangle in the
/// error text on the panels and on a raised row (visual-system.md, Family
/// icons; WCAG 2.2, SC 1.4.11).
#[test]
fn the_icons_meet_three_to_one() {
    use crate::measure::contrast_ratio;
    for (what, colour, ground) in [
        ("family icon on the header", DARK.icons.colour, DARK.surfaces.header),
        ("family icon on the tile", DARK.icons.colour, DARK.surfaces.tile),
        ("family icon on a panel", DARK.icons.colour, DARK.chrome.panel_fill),
        ("family icon on a raised row", DARK.icons.colour, DARK.chrome.raised),
        ("triangle on a panel", DARK.chrome.error_text, DARK.chrome.panel_fill),
        ("triangle on a raised row", DARK.chrome.error_text, DARK.chrome.raised),
    ] {
        let ratio = contrast_ratio(colour, ground);
        assert!(ratio >= 3.0, "{what}: {ratio:.2}");
    }
}

/// The new-module issue form and the contributor guide each ask every
/// question of the visual system's checklist for a new module, so a new
/// module gets the design system by default (visual-system.md, Checklist
/// for a new module).
#[test]
fn the_new_module_checklist_is_in_the_form_and_the_guide() {
    let form = include_str!("../../../.github/ISSUE_TEMPLATE/module.yml");
    let guide = include_str!("../../../CONTRIBUTING.md");
    // The Agreed checklist's order (visual-system.md, Checklist for a new
    // module), which CONTRIBUTING.md follows too.
    let questions = [
        "Its anatomy",
        "Its face archetype",
        "Its traits and family",
        "Its spoken line, written first",
        "Every handle's keyboard path",
        "Its reduced-motion form",
        "Its tokens",
    ];
    let mut last = 0;
    let mut last_in_guide = 0;
    for question in questions {
        let in_guide = guide
            .find(question)
            .unwrap_or_else(|| panic!("CONTRIBUTING.md asks: {question}"));
        assert!(
            in_guide > last_in_guide,
            "CONTRIBUTING.md asks {question} in the checklist's order"
        );
        last_in_guide = in_guide;
        let label = format!("label: {question}");
        let at = form
            .find(&label)
            .unwrap_or_else(|| panic!("the issue form asks: {question}"));
        // Each question is its own required field, in the checklist's
        // order.
        let field = &form[at..form[at..].find("  - type: ").map_or(form.len(), |end| at + end)];
        assert!(
            field.contains("required: true"),
            "the form requires an answer to: {question}"
        );
        assert!(at > last, "the form asks {question} in the checklist's order");
        last = at;
    }
}
