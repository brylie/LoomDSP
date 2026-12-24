//! The string's losses, and its state. The lab measures its pitch, its stiffness,
//! and how long its partials ring.

use super::*;

/// A nylon string near `hz`.
fn nylon(hz: f32, stiffness: f32) -> Make {
    Make {
        hz,
        ring: 4.0,
        middle_ring: 3.0,
        high_ring: 0.8,
        middle_hz: 900.0,
        high_hz: 2500.0,
        stiffness,
    }
}

/// On a string without stiffness the loss changes a little when the pitch does:
/// nothing steps as a note slides.
#[test]
fn the_loss_follows_a_slide() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        // What the filter leaves of a wave at 6 kHz in one turn.
        let left = |hz: f32| {
            let (loss, keep) = nylon(hz, 0.0).losses(rate, &|_| 0.0);
            keep * loss.does(TAU * 6000.0 / rate).0
        };
        let mut hz = 100.0;
        while hz < 5000.0 {
            let next = hz * 1.0005;
            let change = (left(next) / left(hz)).ln().abs();
            assert!(change < 0.002, "{hz} Hz at {rate}: {change}");
            hz = next;
        }
    }
}

/// A string that was reset is a new one, and a copy goes on as the first does. A
/// longer string takes nothing.
#[test]
fn a_reset_string_is_new_and_a_copy_goes_on() {
    let rate = 48_000.0;
    let play = |wire: &mut Wire, push: f32| -> Vec<f32> {
        (0..2000)
            .map(|i| wire.tick(if i == 0 { push } else { 0.0 }, 1.0))
            .collect()
    };
    let mut wire = Wire::new(30.0, rate);
    wire.set(Loop::new(nylon(200.0, 1e-4), rate), true);
    let first = play(&mut wire, 1.0);
    wire.set(Loop::new(nylon(210.0, 1e-4), rate), false);
    let mut copy = Wire::new(30.0, rate);
    assert!(copy.copy_from(&wire));
    assert_eq!(play(&mut copy, 0.0), play(&mut wire, 0.0));
    wire.reset();
    assert_eq!(wire, Wire::new(30.0, rate));
    wire.set(Loop::new(nylon(200.0, 1e-4), rate), true);
    assert_eq!(play(&mut wire, 1.0), first);
    let mut longer = Wire::new(5.0, rate);
    assert!(!longer.copy_from(&wire));
    assert_eq!(longer, Wire::new(5.0, rate));
}

/// A wave in a string that changes all the time never outgrows the push that made it.
/// The pitch, the losses, and the stiffness jump to new places at random, so it goes
/// through every glide in between.
#[test]
fn a_changing_string_stays_bounded() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let mut highest = 0.0f32;
        for seed in 1..=100u32 {
            let mut word = seed.wrapping_mul(0x9E37_79B9);
            let mut random = || {
                word ^= word << 13;
                word ^= word >> 17;
                word ^= word << 5;
                (word >> 8) as f32 / 16_777_216.0
            };
            let mut wire = Wire::new(30.0, rate);
            wire.set(Loop::new(nylon(200.0, 1e-4), rate), true);
            let (mut wait, mut push) = (0, 1.0);
            for _ in 0..24_000 {
                if wait == 0 {
                    wait = 16 + (random() * 600.0) as u32;
                    let hz = 31.0 * 150f32.powf(random());
                    let ring = 0.02 * 3000f32.powf(random());
                    let make = Make {
                        ring,
                        middle_ring: ring * random().max(0.05),
                        high_ring: ring * random().max(0.01),
                        ..nylon(hz, 1e-4 * random())
                    };
                    wire.set(Loop::new(make, rate), false);
                }
                wait -= 1;
                highest = highest.max(wire.tick(push, 1.0).abs());
                push = 0.0;
            }
        }
        assert!(highest < 1.01, "{highest} at {rate} from a push of 1");
    }
}
