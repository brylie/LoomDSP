//! Tests for the reader of the four basic shapes and its blend.

use super::*;
use crate::blend::{Law, MemberFade};
use crate::oscillator;
use crate::phase::Phasor;

/// One shape alone at `width`, as with no fade running.
fn alone(shape: Basic, width: f32) -> Blended {
    Blended::new(MemberFade::new(1, shape as usize).tick(shape as usize), width)
}

/// A phase that speeds up, turns back, and jumps, so the step takes every
/// kind of value, and a width that moves.
fn bent(n: usize) -> (f32, f32) {
    let x = n as f32;
    let phase = 0.01 * x + 0.4 * (0.013 * x).sin() + if n > 900 { 0.37 } else { 0.0 };
    (phase, 0.5 + 0.48 * (0.021 * x).sin())
}

/// Each shape gives the same bits as the reader made for it alone, from a
/// reset, on a phase that bends and with a width that moves.
#[test]
fn each_shape_matches_its_own_reader_bit_for_bit() {
    let table = SawTable::new();
    for shape in Basic::ALL {
        let (mut saw, mut pulse, mut tri) = (
            oscillator::Saw::new(),
            oscillator::Pulse::new(),
            oscillator::Triangle::new(),
        );
        pulse.reset(0.3);
        let mut shaped = Shaped::new();
        shaped.reset(0.3);
        for n in 0..2_000 {
            let (phase, width) = bent(n);
            let own = match shape {
                Basic::Sine => oscillator::sine(phase),
                Basic::Triangle => tri.tick(phase),
                Basic::Saw => saw.tick(&table, phase),
                Basic::Pulse => pulse.tick(&table, phase, width),
            };
            let read = shaped.tick(&table, &alone(shape, width), phase);
            assert_eq!(read.to_bits(), own.to_bits(), "{shape:?} at {n}");
        }
    }
}

/// A shape that came in through a fade plays the same bits, once the fade is
/// over, as one that played from the start.
#[test]
fn after_a_fade_the_new_shape_is_as_if_it_had_always_played() {
    let table = SawTable::new();
    for from in Basic::ALL {
        for to in Basic::ALL.into_iter().filter(|&to| to != from) {
            let mut fade = MemberFade::new(240, from as usize);
            let (mut changed, mut always) = (Shaped::new(), Shaped::new());
            for n in 0..1_500 {
                let (phase, width) = bent(n);
                let target = if n < 500 { from } else { to };
                let blend = fade.tick_with(target as usize, Law::Linear);
                let a = changed.tick(&table, &Blended::new(blend, width), phase);
                let b = always.tick(&table, &alone(to, width), phase);
                if n >= 740 {
                    assert_eq!(a.to_bits(), b.to_bits(), "{from:?} to {to:?} at {n}");
                }
            }
        }
    }
}

/// In a fade the sample lies between the two shapes, so it is never louder
/// than the louder one.
#[test]
fn a_fade_stays_between_the_two_shapes() {
    let table = SawTable::new();
    let step = Phasor::step_for(440.0, 48_000.0);
    for from in Basic::ALL {
        for to in Basic::ALL {
            let mut fade = MemberFade::new(240, from as usize);
            let mut phasor = Phasor::new();
            let (mut mixed, mut a, mut b) = (Shaped::new(), Shaped::new(), Shaped::new());
            for n in 0..240 {
                let phase = phasor.tick(step);
                let blend = fade.tick_with(to as usize, Law::Linear);
                let y = mixed.tick(&table, &Blended::new(blend, 0.3), phase);
                let a = a.tick(&table, &alone(from, 0.3), phase);
                let b = b.tick(&table, &alone(to, 0.3), phase);
                let (low, high) = (a.min(b) - 1e-5, a.max(b) + 1e-5);
                assert!(
                    (low..=high).contains(&y),
                    "{from:?} to {to:?} at {n}: {y} not in {low}..{high}"
                );
            }
        }
    }
}

/// For hard sync a blend is the weighted sum of its shapes, and it jumps
/// where either of them does.
#[test]
fn a_synced_blend_is_the_sum_and_jumps_where_either_does() {
    let blend = Blend {
        from: Basic::Sine as usize,
        to: Basic::Pulse as usize,
        gain_from: 0.25,
        gain_to: 0.75,
    };
    let wave = Blended::new(blend, 0.4);
    let sum = 0.25 * Shape::Sine.value(0.1) + 0.75;
    assert!((wave.value(0.1) - sum).abs() < 1e-12);
    assert!(wave.jumps(0.39, 0.41), "the pulse falls");
    assert!(!wave.jumps(0.5, 0.6));
    let back = Blended::new(
        Blend {
            from: blend.to,
            to: blend.from,
            ..blend
        },
        0.4,
    );
    assert!(back.jumps(0.39, 0.41), "the pulse going out falls too");
    assert!(!alone(Basic::Sine, 0.4).jumps(0.9, 1.1));
}

/// A number past the list gives the last shape, so no number can panic.
#[test]
fn a_number_past_the_list_is_the_last_shape() {
    for (n, shape) in Basic::ALL.into_iter().enumerate() {
        assert_eq!(Basic::from_index(n), shape);
        assert_eq!(shape as usize, n);
    }
    assert_eq!(Basic::from_index(9), Basic::Pulse);
}
