use super::*;

/// The sequence the 13, 17, 5 shifts give from a state of 1.
#[test]
fn xorshift_follows_its_shifts() {
    let mut state = 1;
    assert_eq!(xorshift32(&mut state), 270_369);
    assert_eq!(xorshift32(&mut state), 67_634_689);
    assert_eq!(state, 67_634_689);
}

/// The finaliser gives MurmurHash3's known value for 1, and its only zero is
/// moved off 0, so the stream cannot stick.
#[test]
fn the_start_is_the_murmur3_finaliser() {
    assert_eq!(Rng::new(1).0, 0x514E_28B7);
    assert_eq!(Rng::new(0).0, 1);
}

/// Words next to each other start far apart: about half of the 32 bits differ.
#[test]
fn similar_words_start_far_apart() {
    let total: u32 = (1..=1_000u32)
        .map(|word| (Rng::new(word).0 ^ Rng::new(word + 1).0).count_ones())
        .sum();
    let mean = f64::from(total) / 1_000.0;
    assert!((14.0..18.0).contains(&mean), "{mean}");
}

/// Draws stay below 1, because a draw keeps only 24 bits. The largest of those
/// is exact in an `f32`. All 32 bits would round up to 1, and a chance of 1
/// could fail.
#[test]
fn a_draw_never_reaches_one() {
    let mut most = 0.0f32;
    for word in 0..1_000 {
        let mut rng = Rng::new(word);
        for _ in 0..1_000 {
            most = most.max(rng.draw());
        }
    }
    assert!(most < 1.0, "{most}");
    assert_eq!((u32::MAX >> 8) as f32 / (1u32 << 24) as f32, 1.0 - f32::EPSILON / 2.0);
}

/// Each tenth of the range gets a tenth of the draws, within half a point.
#[test]
fn draws_are_uniform() {
    let mut counts = [0u32; 10];
    let mut rng = Rng::new(7);
    for _ in 0..1_000_000 {
        counts[(rng.draw() * 10.0) as usize] += 1;
    }
    for (bin, &count) in counts.iter().enumerate() {
        let share = f64::from(count) / 1_000_000.0;
        assert!((share - 0.1).abs() < 0.005, "bin {bin}: {share}");
    }
}

/// The same word replays the same numbers, and another word gives others.
#[test]
fn the_same_word_replays() {
    let take = |word: u32| {
        let mut rng = Rng::new(word);
        [rng.draw(), rng.draw(), rng.draw()]
    };
    assert_eq!(take(5), take(5));
    assert_ne!(take(5), take(6));
}

/// A drift stays within -1 to 1, reaches each drawn value exactly at the end
/// of its period, with a period of 0.5 s at 48 kHz every 24 000 frames, and
/// starts again the same after a reset.
#[test]
fn a_drift_joins_its_values_once_a_period() {
    let mut drift = Drift::new(5, 0.5, 48_000.0);
    let mut rng = Rng::new(5);
    let mut draw = || f64::from(rng.draw()) * 2.0 - 1.0;
    let mut values = [draw(), draw()];
    let first: Vec<f64> = (0..10).map(|_| drift.tick()).collect();
    assert_eq!(first[0], values[0]);
    let mut drift = Drift::new(5, 0.5, 48_000.0);
    for n in 0..240_000 {
        let value = drift.tick();
        assert!((-1.0..=1.0).contains(&value), "frame {n}: {value}");
        if n > 0 && n % 24_000 == 0 {
            values = [values[1], draw()];
            // The period's start, within the rounding of 24 000 steps.
            assert!(
                (value - values[0]).abs() < 1e-9,
                "frame {n}: {value} against {}",
                values[0]
            );
        }
    }
    drift.reset();
    let again: Vec<f64> = (0..10).map(|_| drift.tick()).collect();
    assert_eq!(first, again);
}

/// `fmix64` gives the values its five steps give by hand: 0 stays 0, and
/// the shifts and multipliers of MurmurHash3's `fmix64` turn 1 and the
/// all-ones word into these.
#[test]
fn fmix64_follows_its_steps() {
    assert_eq!(fmix64(0), 0);
    assert_eq!(fmix64(1), 0xB456_BCFC_34C2_CB2C);
    assert_eq!(fmix64(u64::MAX), 0x64B5_720B_4B82_5F21);
}

/// The fold XORs the top half of the mix into the bottom half, and a
/// stream from a wide word is the stream from its fold.
#[test]
fn a_wide_word_folds_to_32_bits() {
    assert_eq!(fold_wide(1), 0xB456_BCFC_u32 ^ 0x34C2_CB2C);
    let (mut a, mut b) = (Rng::from_wide(1), Rng::new(fold_wide(1)));
    assert_eq!(a.draw(), b.draw());
}

/// Words that differ only in their top half, as keyed streams do, fold to
/// different words: no two of the first thousand tops meet.
#[test]
fn the_top_half_reaches_the_fold() {
    let mut folds: Vec<u32> = (0..1000_u64).map(|top| fold_wide(top << 32 | 1)).collect();
    folds.sort_unstable();
    folds.dedup();
    assert_eq!(folds.len(), 1000);
}

/// A word is the whole xorshift step: its top 24 bits are what `draw` gives,
/// so a chance far below 1 / 2^24 still has its place.
#[test]
fn a_word_is_a_draw_with_all_its_bits() {
    let (mut words, mut draws) = (Rng::new(9), Rng::new(9));
    let mut low_bits = 0;
    for _ in 0..1000 {
        let word = words.word();
        assert_eq!((word >> 8) as f32 / (1u32 << 24) as f32, draws.draw());
        low_bits |= word & 0xFF;
    }
    assert_eq!(low_bits, 0xFF, "every low bit is used");
}

/// A new seed keeps a drift's place: it goes on to the value it was moving
/// to, frame for frame as without the change, and takes the values after
/// that from the new seed. A reset then starts from the new seed.
#[test]
fn a_new_seed_keeps_the_drifts_place() {
    let (mut changed, mut old) = (Drift::new(5, 1.0, 1_000.0), Drift::new(5, 1.0, 1_000.0));
    for n in 0..1_000 {
        if n == 400 {
            changed.reseed(6);
        }
        assert_eq!(changed.tick(), old.tick(), "frame {n}");
    }
    let mut rng = Rng::new(6);
    let next = f64::from(rng.draw()) * 2.0 - 1.0;
    let last = (0..1_000).map(|_| changed.tick()).last().unwrap();
    assert!((last - next).abs() < 1e-4, "{last}, the new seed's first value {next}");
    changed.reset();
    assert_eq!(changed, Drift::new(6, 1.0, 1_000.0));
}
