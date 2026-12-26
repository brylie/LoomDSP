use super::*;
use crate::export::{Token, tokens};
use crate::measure::contrast_ratio;
use crate::{DARK, Kind};

/// The colour of the token at `path` in `list`.
fn colour_of(list: &[Token], path: &str) -> Option<kudelma_ui_core::Color> {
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

/// Every surface an entry is checked on is a colour token or a surface
/// made from tokens, and a made surface's path is no token's.
#[test]
fn every_surface_is_a_colour_token_or_made() {
    let list = tokens(&DARK);
    for entry in COLOUR_USES {
        for (surface, _) in entry.on {
            let made = MADE_SURFACES.iter().any(|(path, _)| path == surface);
            assert!(
                colour_of(&list, surface).is_some() || made,
                "{}: no surface {surface}",
                entry.path
            );
        }
    }
    for (path, make) in MADE_SURFACES {
        assert!(list.iter().all(|t| t.path != *path), "{path} is a token's path");
        assert_eq!(surface(&DARK, &list, path), Some(make(&DARK)), "{path}");
    }
}

/// A copy whose ghost over the panel hides the drop outline fails the
/// floors, and the line names the made surface: a control's body in white
/// still holds the outline at 3:1, but the ghost's blend of it with the
/// panel does not (visual-system.md, Selection and focus).
#[test]
fn a_ghost_that_hides_the_drop_outline_fails() {
    let mut copy = DARK;
    copy.surfaces.control_body = kudelma_ui_core::Color::WHITE;
    let on_body = contrast_ratio(copy.surfaces.control_edge, copy.surfaces.control_body);
    assert!(on_body >= crate::floors::MARK_CONTRAST, "{on_body:.2}:1");
    let broken = crate::floors::uses_hold(&copy);
    assert!(
        broken
            .iter()
            .any(|b| b.starts_with("surfaces.control_edge on made.ghost_on_tile")),
        "{broken:?}"
    );
    assert!(crate::floors::uses_hold(&DARK).is_empty());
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

/// A key column's floors that the table cannot say, since a colour has
/// one entry: a lit key stands apart from an unlit natural, an unlit
/// sharp, and the tile by 3:1, so lit and unlit differ in lightness, not
/// by hue alone; and the light name on both unlit keys passes 4.5:1. A
/// natural is under 3:1 against the tile on purpose: a key is found by its
/// name and its jack's row (module-faces.md, The lamp column, Keys).
#[test]
fn keys_meet_their_floors() {
    let keys = &DARK.faces.keys;
    let lit = DARK.roles.light_on;
    for (what, ground) in [
        ("an unlit natural", keys.natural),
        ("an unlit sharp", DARK.surfaces.slot),
        ("the tile", DARK.surfaces.tile),
    ] {
        let ratio = contrast_ratio(lit, ground);
        assert!(ratio >= 3.0, "a lit key against {what}: {ratio}");
    }
    for (what, key) in [("natural", keys.natural), ("sharp", DARK.surfaces.slot)] {
        let ratio = contrast_ratio(DARK.surfaces.text, key);
        assert!(ratio >= 4.5, "a name on a {what} key: {ratio}");
    }
    assert!(contrast_ratio(keys.natural, DARK.surfaces.tile) < 3.0);
}

/// A chord keyboard's floors (module-faces.md, The chord keyboard): a lit
/// key, in `roles.pitch`, stands apart from a grey white key and a black
/// key, `surfaces.slot`, by 3:1, so a lit key differs in lightness, not by
/// hue alone; and the C names, in `text_dim` on the well, pass 4.5:1. Grey
/// and black differ by less on purpose (2.25:1): a key is told by its
/// place.
#[test]
fn chord_keys_meet_their_floors() {
    let lit = DARK.roles.pitch;
    for (what, key) in [
        ("a white key", DARK.faces.keys.chord_white),
        ("a black key", DARK.surfaces.slot),
    ] {
        let ratio = contrast_ratio(lit, key);
        assert!(ratio >= 3.0, "a lit note against {what}: {ratio}");
    }
    let names = contrast_ratio(DARK.surfaces.text_dim, DARK.surfaces.face_well);
    assert!(names >= 4.5, "a C name on the well: {names}");
}
