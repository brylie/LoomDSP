use super::*;
use crate::DARK;

/// The rings' sizes are the visual system's: the activity ring 19 px across
/// round a circle and the phase ring, 20 round a diamond, 21 round a pill,
/// and 22.6 round a square; the hover ring 7 px wider, so 26, 27, 28, and
/// 29.6 (the designer's 30, rounded).
#[test]
fn the_rings_are_the_sizes_the_spec_gives() {
    let near = |got: f32, want: f32| (got - want).abs() < 0.05;
    for (shape, activity, hover) in [
        (JackShape::Circle, 19.0, 26.0),
        (JackShape::PhaseRing, 19.0, 26.0),
        (JackShape::Diamond, 20.0, 27.0),
        (JackShape::Pill, 21.0, 28.0),
        (JackShape::Square, 22.56, 29.56),
    ] {
        assert!(
            near(DARK.activity_ring(shape), activity),
            "{shape:?}: {}",
            DARK.activity_ring(shape)
        );
        assert!(
            near(DARK.hover_ring(shape), hover),
            "{shape:?}: {}",
            DARK.hover_ring(shape)
        );
    }
}

/// The diamond is a square 9.8 px on a side with 1 px corners, turned so its
/// tips are 13 px apart.
#[test]
fn the_diamond_is_a_turned_square() {
    assert!((DARK.diamond_side() - 9.8).abs() < 0.05, "{}", DARK.diamond_side());
    assert_eq!(DARK.jack_reach(JackShape::Diamond), 6.5);
}

/// A restyle that grows a jack moves its rings with it, keeping the gap.
#[test]
fn a_larger_jack_moves_its_rings() {
    let mut big = DARK;
    big.canvas.jack.circle = 16.0;
    assert_eq!(
        big.activity_ring(JackShape::Circle),
        DARK.activity_ring(JackShape::Circle) + 4.0
    );
    assert_eq!(
        big.hover_ring(JackShape::Circle),
        DARK.hover_ring(JackShape::Circle) + 4.0
    );
}
