use super::*;

/// The steps a voice takes at 48 kHz, one look every 32 samples.
const STEP: f32 = 32.0 / 48_000.0;

/// The swing in cents of a hand at `cents`, over `seconds` after a note lands.
fn swings(seed: u32, cents: f32, seconds: f32, step: f32) -> Vec<f32> {
    let mut hand = Hand::new(seed);
    hand.lands();
    (0..(seconds / step) as usize)
        .map(|_| 1200.0 * hand.moves(cents, step).log2())
        .collect()
}

/// A still hand leaves the note exactly as it is.
#[test]
fn a_still_hand_leaves_the_note() {
    let mut hand = Hand::new(7);
    hand.lands();
    for _ in 0..10_000 {
        assert_eq!(hand.moves(0.0, STEP), 1.0);
    }
}

/// The finger lands before it rocks: in the first moments only the small
/// wander moves the pitch.
#[test]
fn the_swing_waits_for_the_finger() {
    for seed in 1..20 {
        let early = swings(seed, 15.0, WAITS, STEP);
        let most = early.iter().fold(0.0f32, |most, c| most.max(c.abs()));
        assert!(most <= WANDERS * 15.0 + 0.01, "seed {seed}: {most} cents");
    }
}

/// Once grown, the hand rocks about 5.8 times a second, by about its width.
#[test]
fn the_hand_rocks_as_a_players_does() {
    for seed in 1..20 {
        let held = swings(seed, 15.0, 4.0, STEP);
        let held = &held[((WAITS + RISES) / STEP) as usize..];
        // Rocks counted as rising crossings of the middle.
        let mean = held.iter().sum::<f32>() / held.len() as f32;
        let rises = held.windows(2).filter(|w| w[0] < mean && w[1] >= mean).count();
        let rate = rises as f32 / (held.len() as f32 * STEP);
        assert!(
            (rate - RATE).abs() < RATE * (PACES + PACE_DRIFTS) + 0.3,
            "seed {seed}: {rate} Hz"
        );
        let most = held.iter().fold(0.0f32, |most, c| most.max((c - mean).abs()));
        assert!(
            most > 15.0 * (1.0 - WIDTH_DRIFTS) && most < 15.0 * (1.0 + WIDTH_DRIFTS + 2.0 * WANDERS) + 0.5,
            "seed {seed}: {most} cents"
        );
    }
}

/// Each seed has its own hand, and the same seed the same one.
#[test]
fn a_seed_picks_the_hand() {
    assert_eq!(swings(3, 15.0, 1.0, STEP), swings(3, 15.0, 1.0, STEP));
    assert_ne!(swings(3, 15.0, 1.0, STEP), swings(4, 15.0, 1.0, STEP));
}

/// The hand keeps time in seconds, so it rocks alike at every rate.
#[test]
fn the_hand_rocks_alike_at_every_rate() {
    let slow = swings(9, 15.0, 2.0, 32.0 / 48_000.0);
    let fast = swings(9, 15.0, 2.0, 32.0 / 96_000.0);
    for (k, cents) in slow.iter().enumerate() {
        let other = fast[2 * k + 1];
        assert!((cents - other).abs() < 0.5, "at {k}: {cents} against {other}");
    }
}

/// The short sine and the short power of two are near enough to the exact ones.
#[test]
fn the_short_curves_are_near_enough() {
    for k in 0..1000 {
        let turn = k as f32 / 997.0 - 0.3;
        let exact = (std::f32::consts::TAU * turn).sin();
        assert!(
            (wave(turn) - exact).abs() < 2e-4,
            "{turn}: {} against {exact}",
            wave(turn)
        );
        let x = (k as f32 / 1000.0 - 0.5) * 0.12;
        assert!((rise(x) / x.exp2() - 1.0).abs() < 1e-6, "{x}");
    }
}

/// A new Seed while playing takes that seed's own pace, as a hand opened with it
/// has, and the rocking goes on from where it was (rule 18).
#[test]
fn a_new_seed_takes_its_own_pace() {
    let mut hand = Hand::new(1);
    for _ in 0..1_000 {
        let _ = hand.moves(12.0, 0.001);
    }
    let phase = hand.phase;
    hand.reseed(2);
    assert_eq!(hand.pace, Hand::new(2).pace);
    assert_ne!(hand.pace, Hand::new(1).pace);
    assert_eq!(hand.phase, phase);
}
