use super::*;
use crate::face::contour::ContourPicture;
use crate::face::{Archetype, FaceView};
use kudelma_ui::paint::packed;

/// Every shown handle of the face, as it is while a player is on it.
pub(crate) fn lit_marks(layout: &FaceLayout, value: &FaceValue, style: &Style) -> Vec<Shape> {
    let handles = value.handles.iter().copied().enumerate();
    handles
        .flat_map(|handle| marks(layout, value, handle, true, style))
        .collect()
}

/// A contour face's layout, 400 by 160 world units.
fn layout() -> FaceLayout {
    let view = FaceView {
        archetype: Archetype::Contour { band: 0 },
        width: 20,
        height: 8,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 160.0)), &view)
}

/// A contour with a dot at the middle and, where `bar`, a level bar instead.
fn value(bar: bool, lifted: Option<Lift>) -> FaceValue {
    FaceValue {
        handles: vec![HandlePlace {
            x: 0.5,
            y: 0.5,
            shown: true,
            lifted,
        }],
        picture: FacePicture::Contour(ContourPicture {
            bar: bar.then_some(0),
            ..ContourPicture::default()
        }),
        ..FaceValue::default()
    }
}

/// A handle is solid with no edge, over a gap in the well's colour that
/// reaches 2 px past it all round; a bar as a dot. It is large and in the
/// value colour while it is lit, and otherwise small and in the colour of the
/// picture's line.
#[test]
fn a_handle_is_solid_with_a_gap_and_no_edge() {
    let handle = &DARK.faces.handle;
    let line = DARK.signal(ContourPicture::default().signal);
    for (bar, size) in [(false, [handle.size; 2]), (true, handle.bar)] {
        for (lit, share, colour) in [(true, 1.0, DARK.roles.value), (false, handle.quiet, line)] {
            let value = value(bar, None);
            let [under, solid] = marks(&layout(), &value, (0, value.handles[0]), lit, &DARK)[..] else {
                panic!("a gap and a solid part");
            };
            assert_eq!(solid.fill(), packed(colour));
            assert_eq!(under.fill(), packed(DARK.surfaces.face_well));
            assert_eq!([solid.border_width(), under.border_width()], [0.0, 0.0], "no edge");
            assert_eq!(solid.rect()[2..], size.map(|side| side * share));
            for (outer, inner) in under.rect()[2..].iter().zip(&solid.rect()[2..]) {
                assert!((outer - inner - 2.0 * handle.gap).abs() < 1e-4);
            }
        }
    }
}

/// The glow lies outside the gap, so it covers neither the handle nor the
/// gap, and it stays inside the margin a face keeps round its handles.
#[test]
fn the_glow_lies_outside_the_gap_and_inside_the_face() {
    let handle = &DARK.faces.handle;
    let (layout, value) = (layout(), value(false, None));
    let glow = glow(&layout, &value, 0, value.handles[0], &DARK).expect("a shown handle glows");
    assert_eq!(glow.border_width(), handle.glow);
    assert_eq!(glow.border(), packed(DARK.handle_glow()));
    assert_eq!(glow.fill()[3], 0.0, "empty inside");
    assert_eq!(glow.rect()[2], handle.size + 2.0 * (handle.gap + handle.glow));
    assert!(handle.size * 0.5 + handle.gap + handle.glow <= DARK.face_handle_margin());
    assert!(
        super::glow(&layout, &value, 0, HandlePlace::default(), &DARK).is_none(),
        "hidden"
    );
}

/// A lifted dot stands a lift away from its point: over it, or beside it
/// where the plot has no room above, clear of what is there. Its press
/// target goes with it, and a line in the value colour ties the two.
#[test]
fn a_lifted_handle_is_tied_to_its_point() {
    let layout = layout();
    let lift = DARK.faces.handle.lift;
    for (side, y, off) in [
        (Lift::Swing, 0.5, [0.0, -lift]),
        (Lift::Swing, 1.0, [lift, 0.0]),
        (Lift::Upright, 0.5, [0.0, -lift]),
        (Lift::Upright, 1.0, [0.0, lift]),
        (Lift::Above, 0.5, [0.0, -lift]),
        (Lift::Below, 0.5, [0.0, lift]),
        (Lift::Below, 1.0, [0.0, lift]),
        (Lift::BelowTwice, 1.0, [0.0, 2.0 * lift]),
    ] {
        let mut value = value(false, Some(side));
        value.handles[0].y = y;
        let place = value.handles[0];
        let (point, centre) = (layout.handle_point(place), layout.handle_centre(place));
        assert!((centre.x - point.x - off[0]).abs() < 1e-3 && (centre.y - point.y - off[1]).abs() < 1e-3);
        let clear = lift - DARK.faces.handle.size * 0.5 - DARK.faces.handle.gap;
        assert!(clear > 4.0, "the point shows: {clear}");
        let target = layout.handle_target(place);
        assert_eq!((target.center_x(), target.center_y()), (centre.x, centre.y));
        let [tie, _, dot] = lit_marks(&layout, &value, &DARK)[..] else {
            panic!("a tie, a gap, and a dot");
        };
        assert_eq!(tie.fill(), dot.fill());
        let [left, top, long, wide] = tie.rect();
        assert!((long - off[0].hypot(off[1])).abs() < 1e-3);
        let middle = [left + long * 0.5, top + wide * 0.5];
        assert!((middle[0] - (point.x + centre.x) * 0.5).abs() < 1e-3);
        assert!((middle[1] - (point.y + centre.y) * 0.5).abs() < 1e-3);
    }
}

/// A point that moves by a small step moves its lifted dot by a small step,
/// everywhere in the plot: no limit makes the dot change sides, so a drag
/// held at one cannot make it jump to and fro.
#[test]
fn a_lifted_dot_never_jumps() {
    let layout = layout();
    let plot = layout.plot;
    let step = 0.1;
    let (across, up) = ((plot.width / step) as usize, (plot.height / step) as usize);
    let mut most = 0.0_f32;
    let mut moved = |from: Point, to: Point, side| {
        let along = lifted(from, plot, side) - lifted(to, plot, side);
        most = most.max(along.x.hypot(along.y));
    };
    for side in [Lift::Swing, Lift::Above, Lift::Below, Lift::BelowTwice] {
        for column in 0..=20 {
            let x = plot.x + plot.width * column as f32 / 20.0;
            for row in 0..up {
                let y = plot.y + row as f32 * step;
                moved(Point::new(x, y), Point::new(x, y + step), side);
            }
        }
        for row in 0..=20 {
            let y = plot.y + plot.height * row as f32 / 20.0;
            for column in 0..across {
                let x = plot.x + column as f32 * step;
                moved(Point::new(x, y), Point::new(x + step, y), side);
            }
        }
    }
    assert!(most <= 2.0 * step, "a step of {step} px moves the dot {most} px");
}

/// Lifted dots stay inside the well with their gap, their glow, and the
/// focus ring's room, whatever their points: at each edge and corner, on a
/// low plot, and two near each other, whose centres then stay as far apart
/// as their points where both stand on one side.
#[test]
fn lifted_handles_stay_inside_the_well() {
    let place = |x, y, side| HandlePlace {
        x,
        y,
        shown: true,
        lifted: Some(side),
    };
    let full = layout();
    let low = FaceLayout {
        area: Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 50.0)),
        plot: Rect::new(Point::new(14.0, 14.0), Size::new(372.0, 22.0)),
        ..full
    };
    for layout in [full, low] {
        for x in [0.0, 0.5, 1.0] {
            for step in 0..=20 {
                let y = step as f32 / 20.0;
                for side in [Lift::Swing, Lift::Upright, Lift::Above, Lift::Below, Lift::BelowTwice] {
                    let centre = layout.handle_centre(place(x, y, side));
                    assert!(
                        layout.plot.expand(0.01).contains(centre),
                        "({x}, {y}) stands at {centre:?}, {side:?}"
                    );
                }
            }
        }
    }
    let (a, b) = (place(0.5, 0.5, Lift::Swing), place(0.51, 0.5, Lift::Swing));
    let apart = full.handle_centre(b).x - full.handle_centre(a).x;
    assert_eq!(full.handle_centre(a).y, full.handle_centre(b).y);
    assert!((apart - (full.handle_point(b).x - full.handle_point(a).x)).abs() < 1e-3);
}

/// An upright dot is never beside its point, at both ends of the axis too. It
/// stands under a point with less than a lift of room above, and on a plot too
/// low for a lift either way, on the side with more room.
#[test]
fn an_upright_handle_is_never_beside_its_point() {
    let layout = layout();
    let (plot, lift) = (layout.plot, DARK.faces.handle.lift);
    for x in [plot.x, plot.x + 0.3 * plot.width, plot.x + plot.width] {
        for (down, off) in [(lift + 0.1, -lift), (lift - 0.1, lift), (0.0, lift)] {
            let point = Point::new(x, plot.y + down);
            let centre = lifted(point, plot, Lift::Upright);
            assert_eq!(centre.x, point.x);
            assert!(
                (centre.y - point.y - off).abs() < 1e-3,
                "{down} below the top: {centre:?}"
            );
        }
    }
    let low = Rect::new(Point::new(0.0, 0.0), Size::new(100.0, lift));
    assert_eq!(side(Point::new(0.0, lift), low, Lift::Upright), Lift::Above);
    assert_eq!(side(Point::new(0.0, 1.0), low, Lift::Upright), Lift::Below);
}

/// The focus ring follows the handle's outline, as far outside a bar as
/// outside a dot, all round: a circle round a dot, a rounded box round a bar
/// that touches neither end.
#[test]
fn the_focus_ring_follows_the_outline() {
    let layout = layout();
    let reach = DARK.chrome.focus.gap + DARK.chrome.focus.width;
    for bar in [false, true] {
        let value = value(bar, None);
        let shape = outline(&layout, &value, 0, value.handles[0], &DARK);
        let ring = shape.ring(reach);
        assert!((ring.rect.width - shape.rect.width - 2.0 * reach).abs() < 1e-4);
        assert!((ring.rect.height - shape.rect.height - 2.0 * reach).abs() < 1e-4);
        assert!((ring.radius - shape.radius - reach).abs() < 1e-4);
        let round = (ring.radius - ring.rect.width * 0.5).abs() < 1e-4;
        assert_eq!(round, !bar, "a circle round a dot alone");
    }
}

/// Handles on one point stand apart: the first keeps it, the second hangs one
/// lift below, and the third two, so no dot touches another. Ones with room
/// between them stay on their points (module-faces.md, The look of a handle,
/// Handles that would touch).
#[test]
fn handles_that_would_touch_stand_apart() {
    let layout = layout();
    let at = |places: &[[f32; 2]], bar| {
        let place = |&[x, y]: &[f32; 2]| HandlePlace {
            x,
            y,
            shown: true,
            lifted: None,
        };
        let mut handles: Vec<HandlePlace> = places.iter().map(place).collect();
        stand_apart(&mut handles, bar, &layout);
        let centres: Vec<Point> = handles.iter().map(|handle| layout.handle_centre(*handle)).collect();
        let clear = DARK.faces.handle.size + DARK.faces.handle.gap;
        for (i, a) in centres.iter().enumerate() {
            for b in &centres[..i] {
                assert!(a.distance(*b) >= clear, "{places:?}: {a:?} touches {b:?}");
            }
        }
        handles.iter().map(|handle| handle.lifted).collect::<Vec<_>>()
    };
    let (once, twice) = (Some(Lift::Below), Some(Lift::BelowTwice));
    assert_eq!(at(&[[0.3, 1.0]; 3], None), [None, once, twice], "three on the peak");
    assert_eq!(at(&[[0.3, 1.0], [0.6, 1.0]], None), [None, None], "room between");
    // The third's own point is where the second one hangs.
    let under = 1.0 - DARK.faces.handle.lift / layout.plot.height;
    assert_eq!(
        at(&[[0.3, 1.0], [0.3, 1.0], [0.3, under]], None),
        [None, once, once],
        "clear of a hanging dot too"
    );
    // On the plot's floor nothing hangs, so the later one swings.
    assert_eq!(at(&[[0.3, 0.0]; 2], None), [None, Some(Lift::Swing)], "no room below");
}

/// A level's bar never leaves its point, and a hidden handle takes no place
/// (module-faces.md, The look of a handle, Handles that would touch).
#[test]
fn a_bar_and_a_hidden_handle_do_not_stand_apart() {
    let layout = layout();
    let place = |shown| HandlePlace {
        x: 0.3,
        y: 1.0,
        shown,
        lifted: None,
    };
    let mut handles = [place(true), place(true)];
    stand_apart(&mut handles, Some(1), &layout);
    assert_eq!(handles[1].lifted, None, "the bar");
    let mut handles = [place(false), place(true)];
    stand_apart(&mut handles, None, &layout);
    assert_eq!(handles[1].lifted, None, "the hidden one is not there");
}
