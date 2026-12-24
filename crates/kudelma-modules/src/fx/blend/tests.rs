use super::*;

/// The frames of a blend.
const LENGTH: u32 = 1440;

/// The share of the choice now rises from 0 to 1 over `length + 1` frames,
/// and then the blend ends.
#[test]
fn a_blend_rises_from_0_to_1_and_ends() {
    let mut blend = Blend::new(0);
    assert!(blend.change(1, LENGTH));
    assert_eq!(blend.level(LENGTH), Some((0, 0.0)));
    let mut last = 0.0;
    for _ in 0..LENGTH {
        blend.advance(LENGTH);
        let (from, share) = blend.level(LENGTH).unwrap();
        assert_eq!(from, 0);
        assert!(share >= last, "{share} after {last}");
        last = share;
    }
    assert_eq!(last, 1.0);
    blend.advance(LENGTH);
    assert_eq!(blend.level(LENGTH), None);
    assert_eq!(blend.now(), 1);
}

/// Back to the choice fading out, the blend turns round from its share,
/// so the outgoing share is what the incoming one was, and nothing is
/// cleared.
#[test]
fn a_change_back_turns_the_blend_round() {
    let mut blend = Blend::new(0);
    blend.change(1, LENGTH);
    for _ in 0..400 {
        blend.advance(LENGTH);
    }
    let (_, share) = blend.level(LENGTH).unwrap();
    assert!(!blend.change(0, LENGTH), "a turn back clears nothing");
    let (from, back) = blend.level(LENGTH).unwrap();
    assert_eq!((from, blend.now()), (1, 0));
    assert!((back - (1.0 - share)).abs() < 1e-6, "{back} against {share}");
}

/// A third choice drops the one with the smaller share and takes its place
/// at the same share, and comes in afresh.
#[test]
fn a_third_choice_drops_the_smaller_share() {
    // Early on, the choice fading out has the larger share and stays.
    let mut early = Blend::new(0);
    early.change(1, LENGTH);
    for _ in 0..300 {
        early.advance(LENGTH);
    }
    let (_, share) = early.level(LENGTH).unwrap();
    assert!(early.change(2, LENGTH));
    assert_eq!(early.level(LENGTH), Some((0, share)));
    // Late, the choice now has the larger share and goes out in its turn.
    let mut late = Blend::new(0);
    late.change(1, LENGTH);
    for _ in 0..1000 {
        late.advance(LENGTH);
    }
    let (_, share) = late.level(LENGTH).unwrap();
    assert!(late.change(2, LENGTH));
    let (from, now) = late.level(LENGTH).unwrap();
    assert_eq!((from, late.now()), (1, 2));
    assert!((now - (1.0 - share)).abs() < 1e-6, "{now} against {share}");
}

/// A change to the choice now does nothing.
#[test]
fn the_same_choice_starts_no_blend() {
    let mut blend = Blend::new(3);
    assert!(!blend.change(3, LENGTH));
    assert_eq!(blend.level(LENGTH), None);
}
