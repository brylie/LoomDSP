use super::*;
use crate::DARK;

/// The file's place on disk: the repository's root, then [`PATH`].
fn on_disk() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(PATH)
}

/// The committed file is the one the definition writes, byte for byte. It
/// is built in memory and never written here, unless `KUDELMA_UPDATE_TOKENS=1`
/// asks for it on purpose, as reference renders are (visual-system.md,
/// Token export and gallery). A mismatch names the first line that differs.
#[test]
fn the_export_is_current() {
    let built = json(&DARK);
    if std::env::var_os("KUDELMA_UPDATE_TOKENS").is_some_and(|v| v == "1") {
        std::fs::write(on_disk(), &built).expect("the token export written");
        return;
    }
    let committed = std::fs::read_to_string(on_disk()).expect("docs/design/style-tokens.json is committed");
    if committed == built {
        return;
    }
    let (n, (have, want)) = committed
        .lines()
        .chain(std::iter::repeat(""))
        .zip(built.lines().chain(std::iter::repeat("")))
        .enumerate()
        .find(|(_, (a, b))| a != b)
        .expect("a line differs");
    panic!(
        "{PATH} is not current: line {} has\n  {have}\nwhere the definition writes\n  {want}\nRun `KUDELMA_UPDATE_TOKENS=1 cargo test -p kudelma-style` and commit the file.",
        n + 1
    );
}

/// The path is fixed, relative, and inside the repository's docs: nothing
/// can point the writer elsewhere (visual-system.md, How the file is written
/// and checked).
#[test]
fn the_export_has_one_fixed_path() {
    assert_eq!(PATH, "docs/design/style-tokens.json");
    assert!(!PATH.contains(".."));
}

/// Checks every token under `node` as the format says, counting them in
/// `leaves`.
fn walk(node: &serde_json::Value, name: &str, leaves: &mut usize) {
    let object = node.as_object().expect("an object");
    if let Some(value) = object.get("$value") {
        *leaves += 1;
        match object["$type"].as_str().expect("a $type") {
            "color" => {
                assert_eq!(value["colorSpace"], "srgb", "{name}");
                assert_eq!(value["components"].as_array().map(Vec::len), Some(3), "{name}");
                assert!(value["hex"].as_str().is_some_and(|h| h.len() == 7), "{name}");
            }
            "dimension" => assert_eq!(value["unit"], "px", "{name}"),
            "duration" => {
                assert_eq!(value["unit"], "ms", "{name}");
                assert!(value["value"].is_number(), "{name}");
            }
            "number" | "fontWeight" => assert!(value.is_number(), "{name}"),
            // The format allows one name or a list; ours is one name.
            "fontFamily" => assert!(value.as_str().is_some_and(|f| !f.is_empty()), "{name}"),
            other => panic!("{name}: no such $type {other}"),
        }
        return;
    }
    for (key, child) in object {
        if key.starts_with('$') {
            continue;
        }
        assert!(!key.contains(['.', '{', '}']), "{key}");
        walk(child, key, leaves);
    }
}

/// The file parses as JSON, and every token follows the format: a `$type`
/// the format defines, a colour as sRGB components with its hex, a
/// dimension as a value in px, a duration as a value in ms; no name starts with `$` or holds a `.`,
/// `{`, or `}`. The icons, which the format has no type for, are listed
/// under the file's own extensions.
#[test]
fn the_export_follows_the_format() {
    let file: serde_json::Value = serde_json::from_str(&json(&DARK)).expect("valid JSON");
    let mut leaves = 0;
    walk(&file, "", &mut leaves);
    let all = tokens(&DARK);
    let icons = all.iter().filter(|t| t.kind == Kind::Icon).count();
    assert_eq!(leaves + icons, all.len(), "every token but the icons is a leaf");
    let ours = &file["$extensions"]["org.kudelma"];
    assert_eq!(ours["format"], FORMAT);
    assert_eq!(ours["icons"].as_object().map(|o| o.len() - 1), Some(icons));
}

/// Each colour gives its use, its checks with their measured contrast, and
/// its nearest role; a number a floor binds gives the floor; and the file
/// gives the detail edges, each signal type's jack, the selection and focus
/// groups, and the motion limits (visual-system.md, The export; D20).
#[test]
fn the_export_gives_the_detail_jacks_focus_and_motion() {
    let file: serde_json::Value = serde_json::from_str(&json(&DARK)).unwrap();
    let audio = &file["roles"]["audio"];
    assert_eq!(audio["$value"]["hex"], "#35e6f5");
    let ours = &audio["$extensions"]["org.kudelma"];
    assert_eq!(ours["use"], "role");
    assert_eq!(ours["checked_on"].as_array().map(Vec::len), Some(3));
    assert!(ours["checked_on"][0]["contrast"].as_f64().is_some_and(|c| c > 3.0));
    assert!(
        ours["nearest_role"]["role"]
            .as_str()
            .is_some_and(|r| r != "roles.audio")
    );
    let small = &file["type_scale"]["small"]["$extensions"]["org.kudelma"];
    assert_eq!(small["floor"]["name"], "text size");
    let top = &file["$extensions"]["org.kudelma"];
    for key in ["full", "reduced", "title", "icon"] {
        assert!(top["detail"][key].is_number(), "{key}");
    }
    for role in SignalRole::ALL {
        let jack = &top["jacks"][role.name()];
        assert!(
            jack["activity_ring"].as_f64() > jack["reach"].as_f64(),
            "{}",
            role.name()
        );
    }
    assert_eq!(top["jacks"]["phase"]["shape"], "phasering");
    assert!(
        top["selection_and_focus"]["groups"]
            .as_array()
            .is_some_and(|g| !g.is_empty())
    );
    assert_eq!(top["motion"]["reduced_step"]["value"], 250.0);
    assert_eq!(top["motion"]["snapshot"]["value"], 1000.0);
    assert!(
        top["motion"]["driven_ring"]
            .as_str()
            .is_some_and(|t| t.contains("once per beat"))
    );
}

/// The floors read the export's tokens: the role colours they check and
/// every surface of the uses table are tokens of the walk, and a copy of
/// the theme that moves one role colour moves both the file and the
/// floors' figures (visual-system.md: the contrast and ΔE tests read the
/// same tokens as the export).
#[test]
fn the_floors_read_the_exported_tokens() {
    let paths: Vec<String> = tokens(&DARK).into_iter().map(|t| t.path).collect();
    for (name, _) in crate::floors::role_colours(&DARK) {
        assert!(paths.contains(&format!("roles.{name}")), "{name}");
    }
    for entry in crate::uses::COLOUR_USES {
        assert!(paths.iter().any(|p| p == entry.path), "{}", entry.path);
        for (surface, _) in entry.on {
            let made = crate::uses::MADE_SURFACES.iter().any(|(path, _)| path == surface);
            assert!(made || paths.iter().any(|p| p == surface), "{surface}");
        }
    }
    let file: serde_json::Value = serde_json::from_str(&json(&DARK)).unwrap();
    let checked = &file["surfaces"]["control_edge"]["$extensions"][VENDOR]["checked_on"];
    let on_ghost = checked
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["surface"] == "made.ghost_on_tile");
    assert!(on_ghost.is_some(), "the made surface is in the file: {checked}");
    let mut dim = DARK;
    dim.roles.phase = dim.surfaces.tile;
    assert_ne!(json(&dim), json(&DARK), "the file moves");
    assert!(
        crate::floors::mark_contrast(&dim)
            .iter()
            .any(|b| b.starts_with("roles.phase on")),
        "the floors see the same token"
    );
}

/// The description walk gives each token its doc comment on one line, and
/// a group its own.
#[test]
fn a_token_carries_its_doc_comment() {
    let file: serde_json::Value = serde_json::from_str(&json(&DARK)).unwrap();
    let audio = file["roles"]["audio"]["$description"].as_str().unwrap_or_default();
    assert!(!audio.is_empty() && !audio.contains('\n'), "{audio}");
    assert!(file["roles"]["$description"].as_str().is_some_and(|d| !d.is_empty()));
}

/// The file ends with one newline and has no trailing space, so the
/// commit hooks' fixers leave it alone.
#[test]
fn the_export_ends_cleanly() {
    let file = json(&DARK);
    assert!(file.ends_with("}\n") && !file.ends_with("\n\n"));
    assert!(!file.lines().any(|line| line.ends_with(' ')), "no trailing spaces");
}
