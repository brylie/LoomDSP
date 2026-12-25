//! A shaken shell: larger with Size, its beads one size, and the handle at
//! its edge (module-faces.md, The body form, A shaken shell).

use super::super::*;
use super::layout;
use kudelma_style::DARK;

/// The shell's outline with the hand at `place`, `size` percent of the largest.
fn outline(size: u8, place: f32) -> Rect {
    shell(layout().plot, place, size)
}

/// The shell grows about its middle: the smallest is 55% of the largest
/// across and down, with the same middle.
#[test]
fn a_shell_grows_about_its_middle() {
    let (small, large) = (outline(55, 0.5), outline(100, 0.5));
    let middle = |at: Rect| (at.x + at.width * 0.5, at.y + at.height * 0.5);
    let ((sx, sy), (lx, ly)) = (middle(small), middle(large));
    assert!((sx - lx).abs() < 1e-3 && (sy - ly).abs() < 1e-3, "{small:?} {large:?}");
    assert!((small.width / large.width - 0.55).abs() < 1e-3);
    assert!((small.height / large.height - 0.55).abs() < 1e-3);
}

/// Forty beads at the smallest size lie inside the shell, at rest and in
/// flight, each one bead's radius from its outline at least.
#[test]
fn the_smallest_shell_holds_every_bead() {
    let radius = DARK.faces.body.bead;
    for place in [0.0, 0.5, 1.0] {
        let at = outline(55, place);
        for swing in [0.0, 0.5, 1.0] {
            for bead in beads(at, 40, swing, radius) {
                let (x, y) = (bead.x - (at.x + at.width * 0.5), bead.y - (at.y + at.height * 0.5));
                // Inside the round box: its straight middle and its round ends.
                let (half, high) = (at.width * 0.5 - radius, at.height * 0.5 - radius);
                let past = (x.abs() - (half - high).max(0.0)).max(0.0);
                assert!(
                    past * past + y * y <= high * high + 1e-3,
                    "{place} {swing}: {bead:?} in {at:?}"
                );
            }
        }
    }
}

/// The handle stands at the shell's right edge with the hand in the middle,
/// at the shell's middle height, for each size.
#[test]
fn the_handle_stands_at_the_shells_edge() {
    let layout = layout();
    for size in [55, 73, 100] {
        let shape = BodyShape::Shell { beads: 20, size };
        let at = outline(size, 0.5);
        let dot = layout.handle_point(handle_place(shape, f32::from(size) / 100.0, true));
        assert!((dot.x - (at.x + at.width)).abs() < 1e-2, "{size}: {dot:?} by {at:?}");
        assert!(
            (dot.y - (at.y + at.height * 0.5)).abs() < 1e-2,
            "{size}: {dot:?} by {at:?}"
        );
    }
}

/// The shell's handle has no dashed line: the edge marks its place, and a line
/// would cross the corner words. A bar's handle keeps its line.
#[test]
fn a_shells_handle_has_no_dashed_line() {
    let layout = layout();
    let dashes = |shape: BodyShape| {
        let value = FaceValue {
            handles: vec![handle_place(shape, 0.73, true)],
            picture: FacePicture::Body(BodyPicture {
                shape,
                ..BodyPicture::default()
            }),
            ..FaceValue::default()
        };
        let line = DARK.faces.cutoff_line.width;
        crate::face::handle_marks(&layout, &value, &DARK)
            .iter()
            .filter(|mark| (mark.rect()[2] - line).abs() < 1e-4 && mark.rect()[3] > mark.rect()[2])
            .count()
    };
    assert_eq!(dashes(BodyShape::Shell { beads: 20, size: 73 }), 0);
    assert!(
        dashes(BodyShape::Bar) > 0,
        "a bar's line is gone, so this tests nothing"
    );
}

/// While the hand moves the shell, the overlay draws the Size handle over it,
/// at its still place, so the filled shell never hides it; at the reduced
/// zoom the handle is dropped, as on every body.
#[test]
fn the_handle_is_drawn_over_the_moving_shell() {
    let layout = layout();
    let shape = BodyShape::Shell { beads: 20, size: 73 };
    let place = handle_place(shape, 0.73, true);
    let value = FaceValue {
        handles: vec![place],
        picture: FacePicture::Body(BodyPicture {
            shape,
            ..BodyPicture::default()
        }),
        ..FaceValue::default()
    };
    let dot = layout.handle_centre(place);
    let at_dot = |shapes: &[Shape]| {
        shapes.iter().position(|mark| {
            let [x, y, width, height] = mark.rect();
            (x + width * 0.5 - dot.x).abs() < 0.5 && (y + height * 0.5 - dot.y).abs() < 0.5 && width < 40.0
        })
    };
    for hand in [0.0, 0.5, 1.0] {
        let live = BodyLive {
            swing: 0.5,
            moves: Some(hand),
            ..BodyLive::default()
        };
        let shapes = marks(&layout, &value, &live, true, &DARK);
        let handle = at_dot(&shapes).unwrap_or_else(|| panic!("no handle with the hand at {hand}"));
        // After the shell, its first shape, so on top of it.
        assert!(handle > 0, "the handle is under the shell");
        assert!(
            at_dot(&marks(&layout, &value, &live, false, &DARK)).is_none(),
            "a handle at the reduced zoom"
        );
    }
}

/// The overlay draws the shell at the size it plays, when its Size is
/// modulated, and at the set size otherwise.
#[test]
fn a_modulated_shell_is_drawn_at_its_played_size() {
    let shape = BodyShape::Shell { beads: 20, size: 55 };
    let width = |size: Option<u8>| {
        let live = BodyLive {
            moves: Some(0.5),
            size,
            ..BodyLive::default()
        };
        moved_marks(layout().plot, shape, &live, &DARK)[0].rect()[2]
    };
    assert!((width(None) - outline(55, 0.5).width).abs() < 1e-3);
    assert!((width(Some(100)) - outline(100, 0.5).width).abs() < 1e-3);
}
