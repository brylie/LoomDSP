use super::*;
use std::collections::BTreeMap;

/// Every token's path, kind, and value, in the order the walk meets them.
fn tokens(style: &Style) -> Vec<(String, Kind, Value)> {
    let mut all = Vec::new();
    style.visit(|path, kind, value| all.push((path.to_string(), kind, value)));
    all
}

/// The walk reaches every token of every group: the count of tokens under
/// each group's path equals the count the macro gives the group, an empty
/// group included, and the whole walk equals the style's count.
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
    ];
    for (group, leaves) in expected {
        assert_eq!(walked.get(group).copied().unwrap_or(0), leaves, "{group}");
    }
    assert_eq!(tokens(&DARK).len(), Style::LEAVES);
    assert_eq!(Faces::LEAVES, 0, "an empty group has no token");
    assert_eq!(walked.get("faces"), None, "and the walk meets none");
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

/// A `Cargo.toml`'s `[dependencies]` names, in order.
fn dependencies(crate_dir: &str) -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(crate_dir)
        .join("Cargo.toml");
    let text = std::fs::read_to_string(&path).expect("a Cargo.toml");
    let mut in_deps = false;
    let mut names = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
            continue;
        }
        if in_deps && !line.is_empty() && !line.starts_with('#') {
            let name = line.split(['=', '.', ' ']).next().unwrap().trim().to_owned();
            names.push(name);
        }
    }
    names
}

/// `loom-style` depends on `loom-ui-core` alone, so it builds for the web,
/// and `loom-ui`, a general toolkit, does not depend on it (ADR-0054).
#[test]
fn the_definition_depends_on_loom_ui_core_alone() {
    assert_eq!(dependencies("loom-style"), ["loom-ui-core"]);
    assert!(!dependencies("loom-ui").iter().any(|d| d == "loom-style"));
    assert!(!dependencies("loom-ui-core").iter().any(|d| d == "loom-style"));
    assert!(dependencies("loom-canvas").iter().any(|d| d == "loom-style"));
    assert!(dependencies("loom-app").iter().any(|d| d == "loom-style"));
}
