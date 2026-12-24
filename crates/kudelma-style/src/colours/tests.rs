use super::*;
use crate::DARK;
use crate::measure::{Vision, contrast_ratio, delta_e};

/// Each signal role takes its colour from the role table, and the five are
/// different.
#[test]
fn each_signal_role_takes_its_colour() {
    let s = &DARK;
    let colours: Vec<Color> = SignalRole::ALL.iter().map(|r| s.signal(*r)).collect();
    assert_eq!(
        colours,
        [
            s.roles.audio,
            s.roles.modulation,
            s.roles.pitch,
            s.roles.gate,
            s.roles.phase
        ]
    );
    for (i, a) in colours.iter().enumerate() {
        for b in &colours[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

/// The colours made from tokens keep today's values: each is its mix or
/// its alpha, read from the tokens it names.
#[test]
fn derived_colours_keep_todays_values() {
    let s = &DARK;
    assert_eq!(
        s.card_fill(),
        Color {
            a: 0.5,
            ..s.chrome.raised
        }
    );
    assert_eq!(
        s.veil(),
        Color {
            a: 0.6,
            ..s.surfaces.tile
        }
    );
    assert_eq!(s.light(0.0), s.roles.light_off);
    assert_eq!(s.light(1.0), s.roles.light_on);
    assert_eq!(s.meter(MeterZone::Low), s.roles.light_on);
    assert_eq!(s.meter(MeterZone::Middle), s.roles.value);
    assert_eq!(s.meter(MeterZone::High), s.roles.warning);
    assert_eq!(s.assignment_off().a, 0.4);
    assert_eq!(s.signal_level(SignalRole::Gate, 0.0), s.roles.light_off);
    assert_eq!(s.signal_level(SignalRole::Gate, 1.0), s.roles.gate);
    assert_eq!(s.trace_bright(), mix(s.roles.light_on, s.surfaces.text, 0.5));
    assert_eq!(s.trace_dim(), mix(s.roles.light_off, s.roles.light_on, 0.7));
    assert_eq!(s.lamp_fill(0.0).a, 0.0);
    assert_eq!(s.lamp_fill(1.0), s.roles.light_on);
    assert_eq!(s.trace_fade(SignalRole::Pitch, 0.0), s.surfaces.canvas);
    assert_eq!(s.trace_fade(SignalRole::Pitch, 1.0), s.roles.pitch);
}

/// A cable at rest is quieter than one in focus, and every signal's colour
/// still reads at 3:1 on the canvas there (WCAG 2.2, SC 1.4.11). A style
/// whose colours read at `cable_dim` uses that for all of them.
#[test]
fn a_cable_at_rest_reads_on_the_canvas() {
    for role in SignalRole::ALL {
        let rest = DARK.cable_rest(role);
        assert!((DARK.canvas.cable_dim..1.0).contains(&rest), "{role:?} rests at {rest}");
        let drawn = mix(DARK.surfaces.canvas, DARK.signal(role), rest);
        let ratio = contrast_ratio(drawn, DARK.surfaces.canvas);
        assert!(ratio >= 3.0, "{role:?} at {rest}: {ratio}");
    }
    assert_eq!(DARK.cable_rest(SignalRole::Gate), DARK.canvas.cable_dim);
    let mut strong = DARK;
    strong.canvas.cable_dim = 0.9;
    for role in SignalRole::ALL {
        assert_eq!(strong.cable_rest(role), 0.9);
    }
}

/// The swatches are the eight colours, then each mixed halfway to white.
#[test]
fn a_tint_is_its_swatch_halfway_to_white() {
    let all = DARK.swatches();
    for i in 0..8 {
        assert_eq!(all[i], DARK.swatch(i));
        let c = DARK.swatch(i);
        assert_eq!(
            all[i + 8],
            Color::rgb(
                c.r + (1.0 - c.r) * 0.5,
                c.g + (1.0 - c.g) * 0.5,
                c.b + (1.0 - c.b) * 0.5
            )
        );
    }
}

/// Swatch colours take the canvas's light text and tints its dark
/// background, each at 4.5:1 or more (visual-system.md, What stays of the
/// family colours).
#[test]
fn swatches_meet_text_contrast() {
    for (i, colour) in DARK.swatches().iter().enumerate() {
        let text = if i < 8 {
            DARK.surfaces.text
        } else {
            DARK.surfaces.canvas
        };
        let ratio = contrast_ratio(text, *colour);
        assert!(ratio >= crate::floors::TEXT_CONTRAST, "swatch {i}: {ratio:.2}:1");
    }
}

/// The eight swatches stay at least ΔE 14 apart in normal vision and three
/// colour-vision simulations, and no swatch or tint is within ΔE 15 of a
/// reserved colour (ADR-0029, visual-system.md, Module families).
#[test]
fn swatches_stay_apart_for_colour_blind_viewers() {
    let base = DARK.swatches.base.all();
    for vision in Vision::ALL {
        for (i, a) in base.iter().enumerate() {
            for (j, b) in base.iter().enumerate().skip(i + 1) {
                let d = vision.delta_e(*a, *b);
                assert!(d >= 14.0, "{vision:?}: swatches {i} and {j} are ΔE {d:.1} apart");
            }
        }
    }
    for (i, swatch) in DARK.swatches().iter().enumerate() {
        for reserved in DARK.reserved() {
            let d = delta_e(*swatch, reserved);
            assert!(d >= 15.0, "swatch {i} is ΔE {d:.1} from a reserved colour");
        }
    }
}

/// Every text colour the canvas draws meets 4.5:1 on the fill under it.
#[test]
fn canvas_text_meets_wcag_minimum_contrast() {
    let s = &DARK;
    for (name, text, fill) in [
        ("title text on a tile", s.surfaces.text, s.surfaces.tile),
        ("port label text on a tile", s.surfaces.text_dim, s.surfaces.tile),
        ("text on a control's track", s.surfaces.text, s.surfaces.control_track),
        ("a badge's number on its fill", s.surfaces.canvas, s.roles.assignment),
    ] {
        let ratio = contrast_ratio(text, fill);
        assert!(ratio >= crate::floors::TEXT_CONTRAST, "{name}: {ratio:.2}:1");
    }
}

/// The ghost over the panel is the ghost's fill laid over the panel's fill
/// at its alpha, as the window draws it, and it is opaque.
#[test]
fn the_ghost_on_the_tile_is_its_fill_over_the_tile() {
    let s = &DARK;
    let under = s.surfaces.tile;
    let ghost = s.ghost_fill();
    let over = |c: f32, u: f32| c * ghost.a + u * (1.0 - ghost.a);
    let made = s.ghost_on_tile();
    for (got, want) in [
        (made.r, over(ghost.r, under.r)),
        (made.g, over(ghost.g, under.g)),
        (made.b, over(ghost.b, under.b)),
        (made.a, 1.0),
    ] {
        assert!((got - want).abs() < 1e-6, "{got} against {want}");
    }
}

/// Every role's time trace input line keeps 3:1 on the face's well, at the
/// lowest share the theme gives it (module-faces.md, The time trace).
#[test]
fn every_trace_input_line_keeps_three_to_one() {
    for role in SignalRole::ALL {
        let ratio = contrast_ratio(DARK.trace_faint(role), DARK.surfaces.face_well);
        assert!(ratio >= 3.0, "{role:?} input line: {ratio:.2}:1");
    }
}
