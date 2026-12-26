//! The body form's picture (module-faces.md, The body form).

use super::*;
use crate::face::Archetype;

/// A body face's layout, 200 by 100 px with one row of readouts.
fn layout() -> FaceLayout {
    let face = crate::face::FaceView {
        archetype: Archetype::Body,
        width: 16,
        height: 7,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(10.0, 20.0), Size::new(200.0, 100.0)), &face)
}

/// The overlay's shapes of `shape` at `swing`.
fn drawn(shape: BodyShape, swing: f32, full: bool) -> Vec<Shape> {
    let value = FaceValue {
        picture: FacePicture::Body(BodyPicture {
            shape,
            place: 0.1,
            glow: 0.5,
            ..BodyPicture::default()
        }),
        ..FaceValue::default()
    };
    marks(
        &layout(),
        &value,
        &BodyLive {
            swing,
            ..BodyLive::default()
        },
        full,
        &kudelma_style::DARK,
    )
}

/// Every body that swings. A hand moves the others.
const SHAPES: [BodyShape; 7] = [
    BodyShape::Bar,
    BodyShape::Tube,
    BodyShape::Bowl,
    BodyShape::Tine,
    BodyShape::String,
    BodyShape::Skin { wires: false },
    BodyShape::Skin { wires: true },
];

/// A free bar stands still at its cords, and both modes are 1 at a free end.
#[test]
fn the_modes_stand_still_where_they_are_held() {
    assert!(free_bar(CORD).abs() < 2e-3);
    assert!(free_bar(1.0 - CORD).abs() < 2e-3);
    assert!((free_bar(0.0) - 1.0).abs() < 1e-6);
    assert!((free_bar(1.0).abs() - 1.0).abs() < 2e-3);
    assert_eq!(held_bar(0.0), 0.0);
    assert!((held_bar(1.0) - 1.0).abs() < 2e-3);
}

/// At rest there is no band, and a swing adds one.
#[test]
fn a_band_shows_only_while_it_swings() {
    for shape in SHAPES {
        assert!(drawn(shape, 0.0, true).is_empty(), "{shape:?}");
        assert!(drawn(shape, f32::NAN, true).is_empty(), "{shape:?}");
        let swings = drawn(shape, 0.5, true);
        let reduced = drawn(shape, 0.5, false);
        assert!(reduced.len() < swings.len() && reduced.len() > PIECES, "{shape:?}");
    }
}

/// The widest swing, and one past it, stay inside the well.
#[test]
fn a_swing_stays_in_the_well() {
    let layout = layout();
    let (well, plot) = (layout.area, layout.plot);
    for shape in SHAPES {
        for station in stations(plot, shape, 0.1) {
            for side in [-1.0, 1.0] {
                let at = moved(&station, side * widest(plot, shape) * station.share);
                assert!(at.x >= well.x && at.x <= well.x + well.width, "{shape:?}: {at:?}");
                assert!(
                    at.y >= plot.y - 2.0 && at.y <= plot.y + plot.height + 2.0,
                    "{shape:?}: {at:?}"
                );
            }
        }
        let shown = |swing| format!("{:?}", drawn(shape, swing, true));
        assert_eq!(shown(1.0), shown(3.0));
    }
}

/// A handle stands at its share of the body.
#[test]
fn a_handle_stands_at_its_share_of_the_body() {
    let layout = layout();
    let x = |position| layout.handle_centre(handle_place(BodyShape::Bar, position, true)).x;
    assert_eq!(x(0.0), layout.plot.x);
    assert_eq!(x(0.5), layout.plot.x + layout.plot.width * 0.5);
    assert_eq!(x(2.0), layout.plot.x + layout.plot.width);
}

/// On a skin the handle goes from the rim at 0 to the middle at a half, and the
/// rings spread from it, each inside the next, up to the rim.
#[test]
fn rings_spread_from_the_place_a_skin_is_struck() {
    let layout = layout();
    let shape = BodyShape::Skin { wires: false };
    let rim = stations(layout.plot, shape, 0.1);
    let at = |share| layout.handle_centre(handle_place(shape, share, true));
    let near = |a: Point, b: Point| (a.x - b.x).hypot(a.y - b.y) < 0.01;
    assert!(near(at(0.0), rim[0].at));
    assert!(near(
        at(0.5),
        Point::new((rim[0].at.x + rim[PIECES / 2].at.x) * 0.5, rim[0].at.y)
    ));
    let struck = at(0.2);
    let wide = |by| {
        let ring = spread(&rim, struck, by);
        ring[PIECES / 2].x - ring[0].x
    };
    assert!(wide(0.2) > 0.0 && wide(0.6) > wide(0.2));
    for (point, station) in spread(&rim, struck, 1.0).into_iter().zip(&rim) {
        assert!(near(point, station.at));
    }
    for by in [0.1, 0.5, 0.9] {
        for point in spread(&rim, struck, by) {
            let [x, y, across, down] = SKIN;
            let (dx, dy) = (
                (point.x - layout.plot.x) / layout.plot.width - x,
                (point.y - layout.plot.y) / layout.plot.height - y,
            );
            assert!((dx / across).hypot(dy / down) < 1.0 + 1e-3, "{by}: {point:?}");
        }
    }
}

/// Only a skin with wires draws them, and they grow with the rattle without
/// meeting each other.
#[test]
fn wires_show_their_rattle() {
    let layout = layout();
    let count = |wires, rattle| {
        let value = FaceValue {
            picture: FacePicture::Body(BodyPicture {
                shape: BodyShape::Skin { wires },
                ..BodyPicture::default()
            }),
            ..FaceValue::default()
        };
        marks(
            &layout,
            &value,
            &BodyLive {
                swing: 0.5,
                rattle,
                ..BodyLive::default()
            },
            true,
            &kudelma_style::DARK,
        )
        .len()
    };
    assert_eq!(count(true, 0.0), count(false, 0.0));
    assert_eq!(count(true, 1.0), count(true, 0.0) + WIRES.len());
    let rest = |wires| {
        let mut shapes = Vec::new();
        let picture = BodyPicture {
            place: 0.1,
            shape: BodyShape::Skin { wires },
            ..BodyPicture::default()
        };
        build(&layout, &picture, true, &kudelma_style::DARK, &mut shapes);
        shapes.len()
    };
    assert_eq!(rest(true), rest(false) + WIRES.len());
}

/// Only a string has a body behind it, which is fuller with a larger share, and
/// which the overlay does not draw again.
#[test]
fn a_body_glows_behind_a_string() {
    let built = |shape, glow| {
        let mut shapes = Vec::new();
        let picture = BodyPicture {
            place: 0.1,
            shape,
            glow,
            ..BodyPicture::default()
        };
        build(&layout(), &picture, true, &kudelma_style::DARK, &mut shapes);
        shapes
    };
    let fill = |glow| built(BodyShape::String, glow)[0].fill()[3];
    assert_eq!(fill(0.0), 0.0);
    assert!(fill(1.0) > fill(0.5) && fill(0.5) > 0.0);
    assert_eq!(
        format!("{:?}", built(BodyShape::Bar, 0.0)),
        format!("{:?}", built(BodyShape::Bar, 1.0))
    );
    let back = format!("{:?}", built(BodyShape::String, 0.5)[0]);
    assert!(
        !drawn(BodyShape::String, 0.5, true)
            .iter()
            .any(|shape| format!("{shape:?}") == back)
    );
}

/// The middle of a shape.
fn centre(shape: &Shape) -> Point {
    let [x, y, width, height] = shape.rect();
    Point::new(x + width * 0.5, y + height * 0.5)
}

/// The overlay's shapes of `shape` with the hand at `place`.
fn played(shape: BodyShape, place: f32, swing: f32) -> Vec<Shape> {
    let live = BodyLive {
        swing,
        moves: Some(place),
        ..BodyLive::default()
    };
    moved_marks(layout().plot, shape, &live, &kudelma_style::DARK)
}

/// A shell shows at rest too, goes from side to side with the hand, and stays in the
/// well.
#[test]
fn what_a_hand_moves_goes_with_it() {
    let layout = layout();
    let plot = layout.plot;
    for shape in [BodyShape::Shell { beads: 8 }, BodyShape::Shell { beads: 40 }] {
        assert!(!drawn(shape, 0.0, true).is_empty(), "{shape:?} is gone at rest");
        assert!(!drawn(shape, 0.0, false).is_empty(), "{shape:?} is gone when small");
        let middle = |place: f32| centre(&played(shape, place, 0.0)[0]).x;
        assert!(middle(0.0) < middle(0.5) && middle(0.5) < middle(1.0), "{shape:?}");
        for place in [0.0, 0.5, 1.0, 7.0, -3.0] {
            for swing in [0.0, 1.0, f32::NAN] {
                for part in played(shape, place, swing) {
                    let Point { x, y } = centre(&part);
                    assert!((plot.x..=plot.x + plot.width).contains(&x), "{shape:?}: {x}");
                    assert!((plot.y..=plot.y + plot.height).contains(&y), "{shape:?}: {y}");
                }
            }
        }
    }
}

/// The beads lie low at rest, fly higher the more energy they have, and never
/// leave the shell.
#[test]
fn beads_fly_inside_the_shell() {
    let rect = shell(layout().plot, 0.5);
    let radius = kudelma_style::DARK.faces.body.line;
    let mean = |swing| beads(rect, 40, swing, radius).map(|bead| bead.y).sum::<f32>() / 40.0;
    assert!(mean(0.0) > rect.y + rect.height * 0.7);
    assert!(mean(1.0) < mean(0.5) && mean(0.5) < mean(0.0));
    let round = rect.height * 0.5;
    for swing in [0.0, 0.5, 1.0] {
        for bead in beads(rect, 40, swing, radius) {
            let end = bead.x.clamp(rect.x + round, rect.x + rect.width - round);
            let from = (bead.x - end).hypot(bead.y - rect.y - round);
            assert!(from <= round - radius, "{bead:?} is {from} from the middle line");
        }
    }
}

/// Where a shape is.
fn area(shape: &Shape) -> Rect {
    let [x, y, width, height] = shape.rect();
    Rect::new(Point::new(x, y), Size::new(width, height))
}

/// The overlay's shapes of a string with `bows` bows that press at `weight`, with
/// `used` of them used.
fn bowed(bows: u8, weight: u8, turns: bool, (place, used, swing): (f32, f32, f32)) -> Vec<Shape> {
    let value = FaceValue {
        picture: FacePicture::Body(BodyPicture {
            shape: BodyShape::Bowed { bows, weight, turns },
            place,
            ..BodyPicture::default()
        }),
        ..FaceValue::default()
    };
    let live = BodyLive {
        swing,
        moves: Some(used),
        ..BodyLive::default()
    };
    marks(&layout(), &value, &live, true, &kudelma_style::DARK)
}

/// The bow shows at rest too. It touches the string with one end when none of it is
/// used and with the other when all is, and stays in the well with its string.
#[test]
fn a_bow_slides_over_its_string() {
    let plot = layout().plot;
    let y = plot.y + plot.height * 0.5;
    let bar = |used: f32| area(&bowed(1, 40, true, (0.1, used, 0.0)).remove(0));
    assert!((bar(0.0).y - y).abs() < 1e-3);
    let end = bar(1.0);
    assert!((end.y + end.height - y).abs() < 1e-3 && end.y > plot.y);
    let x = handle_place(
        BodyShape::Bowed {
            bows: 1,
            weight: 40,
            turns: true,
        },
        0.1,
        true,
    )
    .x;
    assert!((end.x + end.width * 0.5 - plot.x - x * plot.width).abs() < 1e-3);
    let endless = area(&bowed(1, 40, false, (0.1, 0.3, 0.0)).remove(0));
    assert!((endless.height - plot.height).abs() < 1e-3);
}

/// A bow that presses harder is wider, and grows teeth past what the string bears.
#[test]
fn a_heavy_bow_grows_teeth() {
    let at = |weight: u8| bowed(1, weight, true, (0.1, 0.5, 0.0));
    let (light, usual, growls) = (at(8), at(100), at(101));
    assert!(area(&light[0]).width < area(&usual[0]).width);
    assert_eq!(usual.len(), 1);
    assert_eq!(growls.len(), 1 + 2 * TEETH.len());
}

/// A section has a bow for each player, side by side, in the well at both ends of
/// where the place goes, and a plucked string has none.
#[test]
fn a_section_has_a_bow_for_each_player() {
    let plot = layout().plot;
    for bows in [2, 3, 4, 6, 8, 12] {
        for place in [0.04, 0.25] {
            let shapes = bowed(bows, 40, true, (place, 0.5, 0.0));
            assert_eq!(shapes.len(), usize::from(bows));
            for shape in &shapes {
                assert!(area(shape).x > plot.x && area(shape).x + area(shape).width < plot.x + plot.width);
            }
            assert!(
                shapes
                    .windows(2)
                    .all(|x| area(&x[0]).x + area(&x[0]).width < area(&x[1]).x)
            );
        }
    }
    assert!(bowed(0, 40, true, (0.1, 0.5, 0.0)).is_empty());
}

/// A bowed string's band opens from its bridge, and a plucked one's has its corner
/// where the string is plucked.
#[test]
fn a_string_opens_from_its_bridge() {
    assert_eq!(drawn_string(0.0, 0.1, true), 0.0);
    assert!((drawn_string(0.5, 0.1, true) - 1.0).abs() < 1e-6);
    assert!((drawn_string(0.1, 0.1, false) - 1.0).abs() < 1e-6);
    assert!(drawn_string(0.05, 0.1, false) < 0.6 && drawn_string(0.3, 0.1, false) < 1.0);
    let top = widest(
        layout().plot,
        BodyShape::Bowed {
            bows: 1,
            weight: 40,
            turns: true,
        },
    );
    assert!(top < layout().plot.height * 0.4);
}
