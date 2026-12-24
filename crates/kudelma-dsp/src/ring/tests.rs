//! The ring and the mallet against what theory says of them.

use super::*;

const RATE: f32 = 48_000.0;

/// The sound of one mode for `seconds`, after a push of 1 in one sample.
fn rung(hz: f32, decay: f32, rate: f32, seconds: f32) -> Vec<f32> {
    let mut ring: Ring<2> = Ring::new(rate);
    ring.set(0, hz, decay, 0.5);
    (0..(seconds * rate) as usize)
        .map(|i| ring.tick(if i == 0 { 1.0 } else { 0.0 }, 1.0))
        .collect()
}

/// A mode is a decaying sine at its pitch and gain that falls by 60 dB in its
/// time, at low and high notes and at every rate.
#[test]
fn a_mode_rings_as_set() {
    for rate in [44_100.0f32, 48_000.0, 96_000.0, 192_000.0] {
        for hz in [32.7f32, 440.0, 8000.0] {
            let sound = rung(hz, 0.8, rate, 0.5);
            for (i, x) in sound.iter().enumerate() {
                let t = i as f64 / f64::from(rate);
                let said = 0.5 * (core::f64::consts::TAU * f64::from(hz) * t).sin() * 10f64.powf(-3.0 * t / 0.8);
                assert!((f64::from(*x) - said).abs() < 2e-3, "{hz} Hz at {t} s: {x}, not {said}");
            }
        }
    }
}

/// The first modes alone sound as the whole ring does when the rest are silent.
#[test]
fn the_first_modes_are_the_ring() {
    let mut whole: Ring<4> = Ring::new(RATE);
    whole.set(0, 300.0, 1.0, 0.4);
    whole.set(1, 900.0, 0.5, 0.3);
    let mut part = whole;
    for i in 0..1000 {
        let push = if i == 0 { 1.0 } else { 0.0 };
        assert_eq!(whole.tick(push, 1.0), part.tick_first::<2>(push, 1.0));
    }
}

/// A mode that is tuned while it rings keeps its height and makes no jump.
#[test]
fn a_moving_pitch_keeps_its_height() {
    let mut ring: Ring<1> = Ring::new(RATE);
    ring.set(0, 100.0, 1000.0, 1.0);
    let mut last = ring.tick(1.0, 1.0);
    let (mut top, mut step) = (0.0f32, 0.0f32);
    for i in 0..48_000 {
        ring.set(0, 100.0 + i as f32 / 48_000.0 * 300.0, 1000.0, 1.0);
        let now = ring.tick(0.0, 1.0);
        top = if i > 40_000 { top.max(now.abs()) } else { top };
        step = step.max((now - last).abs());
        last = now;
    }
    assert!((top - 1.0).abs() < 0.01, "{top}");
    assert!(step < TAU * 400.0 / RATE * 1.02, "{step}");
}

/// A mode too high for the rate is silent, and a stopped ring is at rest.
#[test]
fn silence_is_silent() {
    let mut ring: Ring<2> = Ring::new(RATE);
    ring.set(0, 23_000.0, 1.0, 1.0);
    ring.set(1, 400.0, 1.0, 1.0);
    ring.take(1, 0.0);
    assert!((0..100).all(|_| ring.tick(1.0, 1.0) == 0.0));
    ring.hit(1, 1.0);
    assert!(ring.tick(0.0, 1.0) != 0.0);
    ring.stop();
    assert_eq!(ring.tick(0.0, 1.0), 0.0);
    ring.hit(1, 1e-12);
    ring.rest();
    assert_eq!((ring.re[1], ring.im[1]), (0.0, 0.0));
}

/// One touch adds up to its strength at any rate, and takes half of what rang.
#[test]
fn a_touch_adds_up_to_its_strength() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        for seconds in [0.0002, 0.001, 0.007] {
            let mut mallet = Mallet::new();
            assert_eq!(mallet.tick(), (0.0, 1.0));
            mallet.strike(seconds, 0.7, rate);
            let (mut sum, mut kept) = (0.0, 1.0);
            for _ in 0..4000 {
                let (push, keep) = mallet.tick();
                sum += push;
                kept *= keep;
            }
            assert!((sum - 0.7).abs() < 0.03, "{rate} {seconds}: {sum}");
            assert!((kept / LEFT - 1.0).abs() < 0.1, "{kept}");
        }
    }
}

/// What [`wakes`] says is what a mode does after the touch.
#[test]
fn a_touch_wakes_what_its_spectrum_says() {
    for (hz, seconds) in [
        (100.0, 0.003),
        (440.0, 0.002),
        (500.0, 0.002),
        (1000.0, 0.0015),
        (3000.0, 0.0002),
    ] {
        let mut ring: Ring<1> = Ring::new(RATE);
        ring.set(0, hz, 1000.0, 1.0);
        let mut mallet = Mallet::new();
        mallet.strike(seconds, 1.0, RATE);
        let mut top = 0.0f32;
        for i in 0..4800 {
            let out = ring.tick(mallet.tick().0, 1.0);
            top = if i > 1000 { top.max(out.abs()) } else { top };
        }
        let said = wakes(hz, seconds);
        assert!((top - said).abs() < 0.02, "{hz} Hz, {seconds} s: {top}, not {said}");
    }
    assert_eq!(wakes(0.01, 0.001), 1.0);
}

/// The wide tick plays the same modes as the plain one, apart from the order
/// of the adds.
#[test]
fn the_wide_tick_is_the_same_sound() {
    let mut plain = Ring::<37>::new(48_000.0);
    for k in 0..37 {
        plain.set(k, 200.0 + 150.0 * k as f32, 0.5 + 0.01 * k as f32, 1.0 / (k + 1) as f32);
    }
    let mut wide = plain;
    for i in 0..4800 {
        let push = if i == 0 { 1.0 } else { 0.0 };
        // Half the time the solid is untouched, which takes the wide tick's
        // other way.
        let keep = if i % 2 == 0 { 0.9999 } else { 1.0 };
        let (a, b) = (plain.tick(push, keep), wide.tick_wide(push, keep));
        assert!((a - b).abs() <= 1e-5 * (1.0 + a.abs()), "sample {i}: {a} against {b}");
    }
}

/// A wide ring whose dead blocks of modes sleep plays the same bits as one
/// that turns every block, through a second stroke that wakes them, a single
/// mode struck alone, and a solid held while asleep.
#[test]
fn sleeping_blocks_change_no_bit() {
    let mut awake = Ring::<64>::new(48_000.0);
    for k in 0..64 {
        // The first block rings for seconds and the rest die within a tenth,
        // so some blocks sleep while another still sounds.
        let decay = if k < 16 { 3.0 } else { 0.05 + 0.001 * k as f32 };
        awake.set(k, 300.0 + 170.0 * k as f32, decay, 1.0 / (k + 1) as f32);
    }
    let mut sleepy = awake;
    let mut slept = false;
    for i in 0..48_000 {
        let push = if i == 0 || i == 24_000 { 1.0 } else { 0.0 };
        if i == 44_000 {
            assert_ne!(
                sleepy.asleep & 1 << (40 / 16),
                0,
                "the lone mode's block sleeps before it is struck"
            );
            awake.hit(40, 0.5);
            sleepy.hit(40, 0.5);
        }
        // The solid is held while the short blocks sleep and the first rings.
        let held = (41_000..42_000).contains(&i);
        if i == 41_000 {
            assert_ne!(sleepy.asleep, 0, "blocks sleep while the solid is held");
        }
        let keep = if held { 0.999 } else { 1.0 };
        let (a, b) = (awake.tick_wide(push, keep), sleepy.tick_wide(push, keep));
        assert_eq!(a.to_bits(), b.to_bits(), "sample {i}: {a} against {b}");
        if i % 32 == 31 {
            awake.rest();
            sleepy.rest_wide();
            slept |= sleepy.asleep != 0;
        }
    }
    assert!(slept, "no block ever slept, so the test checks nothing");
}
