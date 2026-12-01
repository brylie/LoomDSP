//! Tests for an icon's coverage, with no GPU.

/// An icon's coverage: its fill by the even-odd rule leaves a hole where
/// a closed shape sits inside another; it lies inside its square; and its
/// stroke is as wide in physical pixels at 12 px as at 16 px.
#[test]
fn an_icon_fills_even_odd_strokes_round_and_stays_in_its_box() {
    let ring = super::super::VectorIcon {
        stroke: "",
        fill: "M2 2H14V14H2ZM6 6H10V10H6Z",
    };
    let side = 16;
    let cover = super::icon_coverage(ring, 16.0, side, 1.5, 0);
    let at = |x: u32, y: u32| cover[(y * side + x) as usize];
    assert_eq!(at(8, 8), 0, "the inner square is a hole");
    assert!(at(3, 3) > 200, "the ring is filled");
    // Drawn with a margin, nothing falls outside the 16 by 16 square.
    let line = super::super::VectorIcon {
        stroke: "M2 8H14",
        fill: "",
    };
    let margin = 4;
    let across = side + 2 * margin;
    let wide = super::icon_coverage(line, 16.0, side, 1.5, margin);
    for y in 0..across {
        for x in 0..across {
            let inside = (margin..margin + side).contains(&x) && (margin..margin + side).contains(&y);
            if !inside {
                assert_eq!(wide[(y * across + x) as usize], 0, "({x}, {y}) is outside");
            }
        }
    }
    // The stroke's width does not scale with the icon: a column across a
    // horizontal line covers about 1.5 pixels at either size.
    for side in [12, 16] {
        let cover = super::icon_coverage(line, 16.0, side, 1.5, 0);
        let column: u32 = (0..side)
            .map(|y| u32::from(cover[(y * side + side / 2) as usize]))
            .sum();
        let width = column as f32 / 255.0;
        assert!((width - 1.5).abs() < 0.2, "{side} px: {width}");
    }
}

/// A coverage with nothing sound to draw is empty, before anything is
/// allocated: a side of 0, a canvas larger than the largest icon, an
/// overflowing margin, or a grid or stroke that is not a positive finite
/// number.
#[test]
fn an_unsound_icon_has_no_coverage() {
    let line = super::super::VectorIcon {
        stroke: "M2 8H14",
        fill: "",
    };
    assert!(super::icon_coverage(line, 16.0, 0, 1.5, 0).is_empty());
    assert!(super::icon_coverage(line, 16.0, super::MAX_ICON_SIDE + 1, 1.5, 0).is_empty());
    assert!(super::icon_coverage(line, 16.0, 16, 1.5, u32::MAX).is_empty());
    for grid in [0.0, -16.0, f32::NAN, f32::INFINITY] {
        assert!(super::icon_coverage(line, grid, 16, 1.5, 0).is_empty(), "grid {grid}");
    }
    for stroke in [-1.0, f32::NAN, f32::INFINITY] {
        assert!(
            super::icon_coverage(line, 16.0, 16, stroke, 0).is_empty(),
            "stroke {stroke}"
        );
    }
    assert_eq!(
        super::icon_coverage(line, 16.0, super::MAX_ICON_SIDE, 1.5, 0).len(),
        1024 * 1024
    );
}
