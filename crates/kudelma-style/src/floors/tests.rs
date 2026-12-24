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

/// No text size of the type scale is under 12 px; a smaller one fails, and
/// the line height, a ratio, is not a size.
#[test]
fn the_type_scale_holds() {
    assert_eq!(text_size(&DARK), Vec::<String>::new());
    assert_eq!(DARK.type_scale.small, TEXT_SIZE);
    let mut small = DARK;
    small.type_scale.small = 10.0;
    assert_eq!(text_size(&small), ["type_scale.small: 10 px, under 12"]);
    let mut label = DARK;
    label.canvas.text.label = 9.0;
    assert_eq!(text_size(&label), ["canvas.text.label: 9 px, under 12"]);
}

/// A port row is at least 26 px, and a shorter one fails.
#[test]
fn a_port_row_holds_its_floor() {
    assert_eq!(port_row(&DARK), Vec::<String>::new());
    let mut short = DARK;
    short.canvas.tile.row = 16.0;
    assert_eq!(port_row(&short), ["canvas.tile.row: 16 px, under 26"]);
}

/// A face handle's target is at least 24 px, and a smaller one fails.
#[test]
fn a_handle_target_holds_its_floor() {
    assert_eq!(handle_target(&DARK), Vec::<String>::new());
    let mut small = DARK;
    small.faces.handle.target = 20.0;
    assert_eq!(handle_target(&small), ["faces.handle.target: 20 px, under 24"]);
}

/// Each face kind's minimum size holds its floor, and a smaller one fails.
#[test]
fn a_face_size_holds_its_floor() {
    assert_eq!(face_size(&DARK), Vec::<String>::new());
    let mut small = DARK;
    small.faces.min.response_curve[1] = 40.0;
    small.faces.min.phase_ring_two = 60.0;
    assert_eq!(
        face_size(&small),
        [
            "faces.min.response_curve.1: 40 px, under 48",
            "faces.min.phase_ring_two: 60 px, under 72"
        ]
    );
}

/// A face's band ends in a line of the full assignment colour, a mark at
/// 3:1 or more on the face's well, where the band's fill at its opacity is
/// not (module-faces.md, The band).
#[test]
fn a_bands_edge_is_a_mark_on_the_well() {
    let ratio = crate::measure::contrast_ratio(DARK.roles.assignment, DARK.surfaces.face_well);
    assert!(ratio >= 3.0, "{ratio}");
    // The edge is a Stroke, so the mark width floor holds it at 1.5 px.
    assert!(mark_width(&DARK).iter().all(|broken| !broken.contains("band_edge")));
}

/// A port label at rest reads on the tile: the board's `#C5CBD3`, 8.3:1.
#[test]
fn a_port_label_reads_on_the_tile() {
    let ratio = crate::measure::contrast_ratio(DARK.canvas.port_label, DARK.surfaces.tile);
    assert!(ratio >= TEXT_CONTRAST, "{ratio}");
}

/// `check` runs every landed floor: the dark theme passes all, and a copy
/// that breaks two fails with both, the thin focus ring twice, since it is
/// a mark as well as a ring.
#[test]
fn the_dark_theme_holds_every_landed_floor() {
    assert_eq!(check(&DARK), Vec::<String>::new());
    let mut broken = DARK;
    broken.chrome.focus.width = 1.0;
    broken.type_scale.body = 9.0;
    let found = check(&broken);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found.contains(&"chrome.focus.width: 1 px, under 2".to_owned()));
}

/// The floors' table names each floor once, and the five whose checks land
/// with #942 are the ones `check` runs.
#[test]
fn the_floors_table_names_each_floor_once() {
    let names: std::collections::BTreeSet<&str> = FLOORS.iter().map(|f| f.name).collect();
    assert_eq!(names.len(), FLOORS.len());
    let landed: Vec<&str> = FLOORS
        .iter()
        .filter(|f| matches!(f.lands_with, 942 | 943 | 945 | 946))
        .map(|f| f.name)
        .collect();
    assert_eq!(
        landed,
        [
            "Text size",
            "Text contrast",
            "Mark contrast",
            "Role colours apart",
            "Focus ring",
            "Mark width",
            "Jack",
            "Activity ring gap",
            "Port row",
            "Handle target",
            "A face's size"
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
    assert!(near(contrast_ratio(s.face_well, s.tile), 1.20));
    assert!(near(contrast_ratio(s.knob_body, s.tile), 1.06));
    assert!(near(contrast_ratio(s.canvas_dot, s.canvas), 1.17), "the designer's dot");
    assert_eq!(s.canvas_dot, hex(0x262B32));
    assert_eq!(s.header, s.tile, "the header is the tile's own fill");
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
        ("modulation_text", r.modulation_text, 9.47, 7.72),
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

/// Every jack is at least its floor at its outside edge: the circle 12 px
/// across, the diamond 13 tip to tip, the pill 8 by 14, the square 11; a
/// copy with smaller ones fails, though its rings follow it.
#[test]
fn every_jack_holds_its_floor() {
    assert_eq!(jacks(&DARK), Vec::<String>::new());
    let mut small = DARK;
    small.canvas.jack.diamond = 12.0;
    small.canvas.jack.pill = [8.0, 13.0];
    assert_eq!(jacks(&small).len(), 2, "{:?}", jacks(&small));
}

/// The activity ring is 2 px from every jack where the gap is smallest, and
/// 1.5 px wide; a copy with a smaller gap fails.
#[test]
fn the_activity_ring_keeps_its_gap() {
    assert_eq!(ring_gap(&DARK), Vec::<String>::new());
    for shape in crate::JackShape::ALL {
        let gap = DARK.activity_ring(shape) * 0.5 - DARK.canvas.ring.width - DARK.jack_reach(shape);
        assert!((gap - RING_GAP).abs() < 1e-4, "{shape:?}: {gap}");
    }
    assert_eq!(
        mark_width(&DARK),
        Vec::<String>::new(),
        "the ring is a mark, at least 1.5 px"
    );
    let mut close = DARK;
    close.canvas.ring.gap = 1.0;
    assert_eq!(ring_gap(&close).len(), 1);
}

/// Every line that is a mark, every token of kind Stroke, is at least 1.5 px
/// wide; a copy with a thinner one fails.
#[test]
fn every_mark_is_at_least_its_width() {
    assert_eq!(mark_width(&DARK), Vec::<String>::new());
    let mut thin = DARK;
    thin.canvas.knob.ring = 1.0;
    assert_eq!(mark_width(&thin), ["canvas.knob.ring: 1 px, under 1.5"]);
}

/// A hollow jack is its outline on the tile, so every signal colour, and the
/// dim text of an unknown module's port, is at least 3:1 on the tile; so is
/// a filled Phase jack's hand, the tile's colour on the Phase colour.
#[test]
fn every_jack_outline_reads_on_the_tile() {
    let tile = DARK.surfaces.tile;
    for role in crate::SignalRole::ALL {
        let ratio = contrast_ratio(DARK.signal(role), tile);
        assert!(ratio >= MARK_CONTRAST, "{role:?}: {ratio:.2}");
    }
    assert!(contrast_ratio(DARK.surfaces.text_dim, tile) >= MARK_CONTRAST);
    assert!(
        contrast_ratio(tile, DARK.roles.phase) >= MARK_CONTRAST,
        "the hand on a filled Phase jack"
    );
}

/// Every mark a face draws on its well reads at 3:1 or better: each
/// signal colour a dot, an arrow, a ring, or a hand takes, the
/// Modulation tint of a second input, the orange of a handle or an offset,
/// the warning red of Divide's guard line, the hands' white, and the dim
/// text of a tick and a hollow rest; and the tick labels, dim text, at
/// 4.5:1 (WCAG 2.2, SC 1.4.11 and 1.4.3; #947 fixes, item 15). Phase
/// Trigger's lamp when off is not among them: SC 1.4.11 exempts an
/// inactive state, and an unlit lamp, like a light's off state, says only
/// that nothing fired (#947 Checkpoint B review, item 17).
#[test]
fn every_face_mark_reads_on_the_well() {
    let well = DARK.surfaces.face_well;
    let r = &DARK.roles;
    for (name, colour) in [
        ("audio", r.audio),
        ("modulation", r.modulation),
        ("pitch", r.pitch),
        ("gate", r.gate),
        ("phase", r.phase),
        ("phase_text", r.phase_text),
        ("value", r.value),
        ("modulation_text", r.modulation_text),
        ("warning", r.warning),
        ("now", DARK.faces.now),
        ("text_dim", DARK.surfaces.text_dim),
        ("handle_edge", DARK.canvas.controls.handle_edge),
    ] {
        let ratio = contrast_ratio(well, colour);
        assert!(ratio >= MARK_CONTRAST, "{name}: {ratio:.2}:1 on the well");
    }
    let labels = contrast_ratio(well, DARK.surfaces.text_dim);
    assert!(labels >= TEXT_CONTRAST, "tick labels: {labels:.2}:1 on the well");
}

/// The fill under a crowded curve's line shows the depth of its teeth alone,
/// so it reads on the well, and the line reads on it (module-faces.md, A curve
/// with many teeth; WCAG 2.2, SC 1.4.11).
#[test]
fn a_crowded_curves_fill_reads_on_the_well_and_under_its_line() {
    for style in [&DARK, crate::more_contrast()] {
        let (well, line) = (style.surfaces.face_well, style.roles.audio);
        let fill = crate::colours::mix(well, line, style.faces.curve.fill_alpha);
        for (name, ground) in [("the well", well), ("its line", line)] {
            let ratio = contrast_ratio(fill, ground);
            assert!(ratio >= MARK_CONTRAST, "the fill is {ratio:.2}:1 with {name}");
        }
    }
}

/// The body of a level bar reads on the well on its own, so a bar's height
/// does not hang on its top edge, and with more contrast the whole bar takes
/// the value colour (panel-widgets.md, Step grid, The bars layout, Look;
/// WCAG 2.2, SC 1.4.11).
#[test]
fn a_level_bar_reads_on_the_well() {
    let more = crate::more_contrast();
    for style in [&DARK, more] {
        let ratio = contrast_ratio(style.faces.levels.body, style.surfaces.face_well);
        assert!(ratio >= MARK_CONTRAST, "{ratio:.2}:1 on the well");
    }
    assert_ne!(DARK.faces.levels.body, DARK.roles.value);
    assert_eq!(more.faces.levels.body, more.roles.value);
}

/// Every floor of the table is a test over the definition: a copy of the
/// theme that breaks it, and only it, fails `check` (visual-system.md, The
/// style definition, the floors' table).
#[test]
fn every_floor_fails_a_copy_that_breaks_it() {
    type Break = fn(&mut crate::Style);
    let breaks: [(&str, Break); 11] = [
        ("Text size", |s| s.type_scale.small = 10.0),
        ("Text contrast", |s| s.roles.phase_text = s.surfaces.tile),
        ("Mark contrast", |s| s.roles.audio = s.surfaces.tile),
        ("Role colours apart", |s| s.roles.pitch = s.roles.value),
        ("Focus ring", |s| s.chrome.focus.gap = 1.0),
        ("Mark width", |s| s.canvas.knob.ring = 1.0),
        ("Jack", |s| s.canvas.jack.circle = 8.0),
        ("Activity ring gap", |s| s.canvas.ring.gap = 1.0),
        ("Port row", |s| s.canvas.tile.row = 16.0),
        ("Handle target", |s| s.faces.handle.target = 20.0),
        ("A face's size", |s| s.faces.min.phase_ring_one = 30.0),
    ];
    let names: Vec<&str> = FLOORS.iter().map(|f| f.name).collect();
    let broken_names: Vec<&str> = breaks.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, broken_names, "one break for every floor, in the table's order");
    assert!(check(&DARK).is_empty());
    for (name, brk) in breaks {
        let mut copy = DARK;
        brk(&mut copy);
        assert!(!check(&copy).is_empty(), "{name}: a copy that breaks it fails");
    }
}

#[test]
/// The three outlines of a panel's items in Edit read on the panel, and a
/// frame has the panel's own fill (visual-system.md, Selection and focus).
fn the_marks_of_a_panels_items_read_on_it() {
    let style = crate::DARK;
    for (name, colour) in [
        ("the dashed outline", style.surfaces.control_edge),
        ("the selected edge", style.roles.selection),
        ("the focus ring", style.roles.focus),
        ("a grip", style.canvas.grip),
    ] {
        let ratio = contrast_ratio(colour, style.surfaces.tile);
        assert!(ratio >= MARK_CONTRAST, "{name}: {ratio:.2}:1");
    }
}

/// A step grid's selected-cell mark meets the mark floor on the tile and is
/// as wide as a mark, and its colour stands apart from the playing step's
/// outline, which it never sits on (it is inside the cell's edge, the
/// outline round the cell or column). A chord cell's text, in tile colour
/// on the value fill, meets the text floor (p2-modules.md, The chord
/// picker).
#[test]
fn the_selected_cell_and_the_chord_text_meet_their_floors() {
    let mark = contrast_ratio(DARK.roles.selection, DARK.surfaces.tile);
    assert!(mark >= MARK_CONTRAST, "{mark:.2}");
    const { assert!(DARK.canvas.selection.edge >= MARK_WIDTH) };
    let apart = contrast_ratio(DARK.roles.selection, DARK.roles.light_on);
    assert!(apart >= CLOSE_PAIR, "{apart:.2}");
    let text = contrast_ratio(DARK.surfaces.tile, DARK.roles.value);
    assert!(text >= TEXT_CONTRAST, "{text:.2}");
}

/// A taps face's first repeat, in the audio role, and its later repeats,
/// in the face dim token, are told apart by at least [`ROLES_APART`] in
/// every vision, on top of their heights and the spoken line
/// (module-faces.md, The taps face, Colour).
#[test]
fn the_taps_stems_are_told_apart_in_every_vision() {
    use crate::measure::Vision;
    let first = DARK.roles.audio;
    let faded = DARK.surfaces.text_dim;
    for vision in Vision::ALL {
        let d = vision.delta_e(first, faded);
        assert!(d >= ROLES_APART, "{vision:?}: ΔE {d:.1}");
    }
}

/// What identifies a control holds 3:1 or more (WCAG 2.2, SC 1.4.11;
/// ADR-0093): a knob's pointer on its body, the rest of a knob's arc and
/// of a fader's or a range's track on the tile, the value on the tile, an
/// empty step's dot on its slot, and a list's down mark and a number's
/// arrows on their box.
#[test]
fn what_identifies_a_control_holds_three_to_one() {
    let ratio = crate::measure::contrast_ratio;
    let s = &DARK.surfaces;
    let marks = [
        ("knob pointer on its body", ratio(s.text, s.cap)),
        (
            "rest of a knob's arc or a track, on the tile",
            ratio(s.tile_edge, s.tile),
        ),
        ("value on the tile", ratio(DARK.roles.value, s.tile)),
        ("an empty step's dot on its slot", ratio(s.control_edge, s.slot)),
        ("down mark and arrows on their box", ratio(s.text_dim, s.well)),
    ];
    for (mark, ratio) in marks {
        assert!(ratio >= 3.0, "{mark}: {ratio}");
    }
}
