use super::*;
use crate::DARK;

/// `#RRGGBB` as a colour, for the copies the tests break.
fn hex(rgb: u32) -> Color {
    Color::rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Every pair of the twelve role colours is at least ΔE 14 apart in normal
/// vision and in protanopia, deuteranopia, and tritanopia; a copy that
/// moves Pitch next to Audio fails.
#[test]
fn role_colours_stay_apart_in_four_visions() {
    assert_eq!(roles_apart(&DARK), Vec::<String>::new());
    let mut close = DARK;
    close.roles.pitch = hex(0x38E3F2);
    let broken = roles_apart(&close);
    assert!(
        broken.iter().any(|b| b.contains("roles.audio and roles.pitch")),
        "{broken:?}"
    );
}

/// The smallest ΔE among the role pairs is the 15.5 the visual system
/// records (assignment and focus, in protanopia), so the margin over the
/// floor shows when a value moves.
#[test]
fn the_closest_role_pair_is_the_one_recorded() {
    let roles = DARK.roles.twelve();
    let mut smallest = (f32::MAX, "", "", Vision::Normal);
    for (i, (a_name, a)) in roles.iter().enumerate() {
        for (b_name, b) in &roles[i + 1..] {
            for vision in Vision::ALL {
                let d = vision.delta_e(*a, *b);
                if d < smallest.0 {
                    smallest = (d, a_name, b_name, vision);
                }
            }
        }
    }
    assert!((smallest.0 - 15.54).abs() < 0.05, "{smallest:?}");
    assert_eq!(
        (smallest.1, smallest.2, smallest.3),
        ("assignment", "focus", Vision::Protanopia)
    );
}

/// Every role colour is at least 3:1 on the canvas, the tile, and the face
/// well; a copy with a dimmer Phase fails on the tile.
#[test]
fn every_role_colour_is_a_mark_on_every_surface() {
    assert_eq!(mark_contrast(&DARK), Vec::<String>::new());
    let mut dim = DARK;
    dim.roles.phase = hex(0x5A3A90);
    let broken = mark_contrast(&dim);
    assert!(
        broken.iter().any(|b| b.starts_with("roles.phase on surfaces.tile")),
        "{broken:?}"
    );
}

/// The text roles' tokens are at least 4.5:1 on what they are drawn on:
/// the value, Phase's tint, and the warning tint on the canvas, the tile,
/// and the face well, and the app's error text on the panel; a copy whose
/// Phase tint is the Phase colour itself fails.
#[test]
fn every_role_drawn_as_text_reads() {
    assert_eq!(text_contrast(&DARK), Vec::<String>::new());
    let mut untinted = DARK;
    untinted.roles.phase_text = untinted.roles.phase;
    let broken = text_contrast(&untinted);
    assert_eq!(broken.len(), 3, "on all three surfaces: {broken:?}");
    let mut dim_error = DARK;
    dim_error.chrome.error_text = hex(0x9A4040);
    assert!(
        text_contrast(&dim_error)
            .iter()
            .any(|b| b.starts_with("chrome.error_text on chrome.panel_fill"))
    );
}

/// Light off is a mark only, never text, and the error text is checked on
/// the panels alone, since a tile takes the warning tint.
#[test]
fn the_text_roles_are_the_ones_the_spec_lists() {
    let tokens: Vec<&str> = TEXT_ROLES.iter().map(|t| t.token).collect();
    assert_eq!(
        tokens,
        [
            "roles.value",
            "roles.phase_text",
            "roles.warning_text",
            "chrome.error_text"
        ]
    );
    assert!(TEXT_ROLES.iter().all(|t| t.role != "light_off"));
    assert_eq!(TEXT_ROLES[3].on, TextOn::Panels);
    // The error text is under 4.5:1 on a tile (4.43), which is why a tile
    // takes the tint.
    let on_tile = contrast_ratio(DARK.chrome.error_text, DARK.surfaces.tile);
    assert!((on_tile - 4.43).abs() < 0.01, "{on_tile:.2}");
}

/// Every pair of role colours under 1.5:1 has its row and its cue in the
/// pairs table, and a copy of the theme that brings another pair under
/// 1.5:1 fails until its row is written (F9).
#[test]
fn every_close_pair_has_a_cue() {
    assert_eq!(close_pairs(&DARK), Vec::<String>::new());
    for p in PAIRS {
        assert!(!p.meet.is_empty() && !p.cue.is_empty(), "{p:?}");
        let names: Vec<&str> = DARK.roles.twelve().iter().map(|(n, _)| *n).collect();
        assert!(names.contains(&p.a) && names.contains(&p.b), "{p:?} names two roles");
    }
    // Selection and light on are 1.50 apart or more today; a darker
    // selection white brings them under.
    let mut grey_selection = DARK;
    grey_selection.roles.selection = hex(0xA8E8B0);
    let missing = close_pairs(&grey_selection);
    assert!(
        missing.iter().any(|m| m.contains("roles.selection and roles.light_on")),
        "{missing:?}"
    );
}

/// Each pair in the table is under 1.5:1 with today's values, so the table
/// holds no stale row, and it holds the 27 pairs the visual system counts,
/// each once.
#[test]
fn every_row_of_the_pairs_table_is_a_close_pair() {
    assert_eq!(PAIRS.len(), 27, "the 27 pairs the visual system counts");
    let mut seen = std::collections::BTreeSet::new();
    for p in PAIRS {
        let key = if p.a < p.b { (p.a, p.b) } else { (p.b, p.a) };
        assert!(seen.insert(key), "{} and {} twice", p.a, p.b);
    }
    let colour = |name: &str| DARK.roles.twelve().into_iter().find(|(n, _)| *n == name).unwrap().1;
    for p in PAIRS {
        let ratio = contrast_ratio(colour(p.a), colour(p.b));
        assert!(ratio < CLOSE_PAIR, "{} and {}: {ratio:.3}", p.a, p.b);
    }
}

/// The focus ring is at least 2 px wide with a 2 px gap; a thinner ring or
/// a smaller gap fails.
#[test]
fn the_focus_ring_holds_its_floor() {
    assert_eq!(focus_ring(&DARK), Vec::<String>::new());
    let mut thin = DARK;
    thin.chrome.focus.width = 1.0;
    thin.chrome.focus.gap = 1.5;
    assert_eq!(focus_ring(&thin).len(), 2);
}

/// No text size of the type scale is under 11 px; a smaller one fails, and
/// the line height, a ratio, is not a size.
#[test]
fn the_type_scale_holds() {
    assert_eq!(text_size(&DARK), Vec::<String>::new());
    assert_eq!(DARK.type_scale.small, TEXT_SIZE);
    let mut small = DARK;
    small.type_scale.small = 10.0;
    assert_eq!(text_size(&small), ["type_scale.small: 10 px"]);
}

/// `check` runs every landed floor: the dark theme passes all, and a copy
/// that breaks two fails with both.
#[test]
fn the_dark_theme_holds_every_landed_floor() {
    assert_eq!(check(&DARK), Vec::<String>::new());
    let mut broken = DARK;
    broken.chrome.focus.width = 1.0;
    broken.type_scale.body = 9.0;
    assert_eq!(check(&broken).len(), 2);
}

/// The floors' table names each floor once, and the five whose checks land
/// with #942 are the ones `check` runs.
#[test]
fn the_floors_table_names_each_floor_once() {
    let names: std::collections::BTreeSet<&str> = FLOORS.iter().map(|f| f.name).collect();
    assert_eq!(names.len(), FLOORS.len());
    let landed: Vec<&str> = FLOORS.iter().filter(|f| f.lands_with == 942).map(|f| f.name).collect();
    assert_eq!(
        landed,
        [
            "Text size",
            "Text contrast",
            "Mark contrast",
            "Role colours apart",
            "Focus ring"
        ]
    );
    assert!(
        FLOORS
            .iter()
            .all(|f| !f.reason.is_empty() && !f.binds.is_empty() && !f.bound.is_empty())
    );
}

/// The neutral surfaces are as decided and measured in the visual system
/// (Surfaces): the edge separates tiles at 3:1 or more, and the well, the
/// knob body, and the designer's dot are decoration.
#[test]
fn the_surfaces_are_as_measured() {
    let s = &DARK.surfaces;
    let near = |got: f32, want: f32| (got - want).abs() < 0.01;
    assert!(near(contrast_ratio(s.tile_edge, s.tile), 3.28));
    assert!(near(contrast_ratio(s.tile_edge, s.canvas), 4.03));
    assert!(near(contrast_ratio(s.face_well, s.tile), 1.13));
    assert!(near(contrast_ratio(s.knob_body, s.tile), 1.06));
    assert!(
        near(contrast_ratio(hex(0x262B32), s.canvas), 1.17),
        "the designer's dot, set by #943"
    );
    assert_eq!(s.header, s.tile, "the header is the tile's own fill");
    assert_eq!(s.canvas_dot, Color::rgba(1.0, 1.0, 1.0, 0.09), "today's dot until #943");
}

/// The role table's figures on the canvas and the tile are the ones the
/// visual system records, within 0.01.
#[test]
fn the_role_table_is_as_measured() {
    let r = &DARK.roles;
    let (canvas, tile) = (DARK.surfaces.canvas, DARK.surfaces.tile);
    for (name, colour, on_canvas, on_tile) in [
        ("audio", r.audio, 10.95, 8.93),
        ("modulation", r.modulation, 6.33, 5.16),
        ("pitch", r.pitch, 6.38, 5.20),
        ("gate", r.gate, 12.33, 10.05),
        ("phase", r.phase, 3.78, 3.08),
        ("phase_text", r.phase_text, 7.91, 6.45),
        ("value", r.value, 8.23, 6.71),
        ("assignment", r.assignment, 5.82, 4.74),
        ("focus", r.focus, 7.48, 6.10),
        ("selection", r.selection, 15.39, 12.55),
        ("warning", r.warning, 4.29, 3.50),
        ("warning_text", r.warning_text, 7.22, 5.89),
        ("light_on", r.light_on, 10.23, 8.34),
        ("light_off", r.light_off, 4.03, 3.28),
    ] {
        let (c, t) = (contrast_ratio(colour, canvas), contrast_ratio(colour, tile));
        assert!(
            (c - on_canvas).abs() < 0.01 && (t - on_tile).abs() < 0.01,
            "{name}: {c:.2} / {t:.2}"
        );
    }
}
