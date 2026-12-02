use super::*;
use crate::export::{Token, tokens};
use crate::measure::contrast_ratio;
use crate::{DARK, Kind};

/// The colour of the token at `path` in `list`.
fn colour_of(list: &[Token], path: &str) -> Option<loom_ui_core::Color> {
    list.iter().find(|t| t.path == path).and_then(|t| t.value.colour())
}

/// Every colour token has one entry, in the walk's order, and every entry
/// names a colour token, so a new colour says what it is when it is added
/// (#949, Q4).
#[test]
fn every_colour_token_has_a_use() {
    let list = tokens(&DARK);
    let colours: Vec<&str> = list
        .iter()
        .filter(|t| t.kind == Kind::Colour)
        .map(|t| t.path.as_str())
        .collect();
    let table: Vec<&str> = COLOUR_USES.iter().map(|entry| entry.path).collect();
    assert_eq!(colours, table, "the walk's colours against the table");
}

/// Every surface an entry is checked on is a colour token.
#[test]
fn every_surface_is_a_colour_token() {
    let list = tokens(&DARK);
    for entry in COLOUR_USES {
        for (surface, _) in entry.on {
            assert!(
                colour_of(&list, surface).is_some(),
                "{}: no token {surface}",
                entry.path
            );
        }
    }
}

/// Every colour meets its floor on every surface it is checked on, read
/// through the walk (visual-system.md, Token export and gallery).
#[test]
fn every_checked_colour_meets_its_floor() {
    assert_eq!(crate::floors::uses_hold(&DARK), Vec::<String>::new());
}

/// The twelve roles are the table's role colours, in the role table's
/// order, so the floors that read the table check the twelve.
#[test]
fn the_roles_are_the_twelve() {
    let roles: Vec<String> = COLOUR_USES
        .iter()
        .filter(|entry| entry.what == Use::Role)
        .map(|entry| entry.path.to_string())
        .collect();
    let twelve: Vec<String> = DARK
        .roles
        .twelve()
        .iter()
        .map(|(name, _)| format!("roles.{name}"))
        .collect();
    assert_eq!(roles, twelve);
}

/// A decoration, a shade, an inactive control, and a swatch are checked
/// on nothing, and every text role of the floors is checked as text, and
/// as a mark only where a mark of its colour, never its text, is drawn.
#[test]
fn uses_and_floors_agree() {
    for entry in COLOUR_USES {
        if matches!(entry.what, Use::Decoration | Use::Shade | Use::Inactive | Use::Swatch) {
            assert!(entry.on.is_empty(), "{} is checked on something", entry.path);
        }
    }
    for text in crate::floors::TEXT_ROLES {
        let entry = colour_use(text.token).expect("a text role in the table");
        assert!(
            entry.on.iter().any(|(_, floor)| *floor == Floor::Text),
            "{} is checked as text",
            text.token
        );
    }
}

/// A lighter copy of the tile edge fails its floor, so the check bites.
#[test]
fn a_colour_under_its_floor_fails() {
    let mut style = DARK;
    style.surfaces.tile_edge = style.surfaces.tile;
    let broken = crate::floors::uses_hold(&style);
    assert!(
        broken
            .iter()
            .any(|b| b.starts_with("surfaces.tile_edge on surfaces.tile")),
        "{broken:?}"
    );
    let ratio = contrast_ratio(DARK.surfaces.tile_edge, DARK.surfaces.tile);
    assert!(ratio >= Floor::Mark.ratio());
}

/// Each text role of the floors agrees with the uses table: its colour is
/// its token's, read through the walk, and it is checked as text on the
/// surfaces its `on` names (the canvas's three, those and the raised fill,
/// or the panel).
#[test]
fn the_text_roles_agree_with_the_uses_table() {
    let list = tokens(&DARK);
    for text in crate::floors::TEXT_ROLES {
        assert_eq!(
            colour_of(&list, text.token),
            Some((text.colour)(&DARK)),
            "{}",
            text.token
        );
        let entry = colour_use(text.token).expect("in the table");
        let surfaces: Vec<&str> = entry
            .on
            .iter()
            .filter(|(_, floor)| *floor == Floor::Text)
            .map(|(surface, _)| *surface)
            .collect();
        let want: Vec<&str> = match text.on {
            crate::floors::TextOn::Canvas => crate::floors::canvas_surfaces(&DARK).iter().map(|(s, _)| *s).collect(),
            crate::floors::TextOn::CanvasAndRaised => crate::floors::canvas_surfaces(&DARK)
                .iter()
                .map(|(s, _)| *s)
                .chain(["chrome.raised"])
                .collect(),
            crate::floors::TextOn::Panels => crate::floors::panel_surfaces(&DARK).iter().map(|(s, _)| *s).collect(),
        };
        assert_eq!(surfaces, want, "{}: checked where it is drawn", text.token);
    }
}
