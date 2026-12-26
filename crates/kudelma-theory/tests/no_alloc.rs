//! Reading a tuning or a scale never allocates or frees (ADR-0067), so a host
//! can do it on its audio thread. Building one does not either, though a host
//! does that on its control thread.
//!
//! This test binary installs an allocator that aborts if any allocation or
//! deallocation happens inside `assert_no_alloc`. It is active in debug
//! builds, which is how `cargo test` runs. `assert_no_alloc` has no
//! `AllocDisabler` in release builds, so this file is empty there.

#![cfg(debug_assertions)]

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use kudelma_theory::chord::{self, Root, Shape, Voicing};
use kudelma_theory::scale::{Scale, ScaleSet};
use kudelma_theory::tuning::{BuiltIn, JUST_5_LIMIT, Tuning, cents, pitch_of_cents};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// Building every built-in tuning and a set of scales, then reading every
/// step's pitch, allocates nothing.
#[test]
fn tunings_and_scales_never_allocate() {
    let mut total = 0.0f32;
    assert_no_alloc(|| {
        let major = Scale::from_classes(0, &[0, 2, 4, 5, 7, 9, 11]);
        let set = ScaleSet::new(&[major, Scale::new(9, major.bits()), Scale::CHROMATIC]).unwrap_or_default();
        for built_in in BuiltIn::ALL {
            let tuning = built_in.tuning();
            for index in 0..10 {
                let scale = set.get(index);
                for n in -20..20 {
                    if let Some((class, octave)) = scale.step(n, tuning.count()) {
                        total += tuning.pitch_of(class, octave);
                    }
                }
            }
        }
        let built = [
            Tuning::equal(31, 1_200.0),
            Tuning::from_cents(&[0.0, 386.3, 701.9], 1_200.0),
            Tuning::just(&JUST_5_LIMIT),
        ];
        for tuning in built.into_iter().flatten() {
            total += tuning.pitch_of(tuning.count() - 1, 2);
        }
        total += pitch_of_cents(cents(1.5));
    });
    assert!(total.is_finite());
}

/// Resolving a chord of every shape, voiced every way, from a name or a
/// root pitch, allocates nothing.
#[test]
fn chords_never_allocate() {
    let major = Scale::from_classes(0, &[0, 2, 4, 5, 7, 9, 11]);
    let tuning = BuiltIn::Equal12.tuning();
    let mut total = 0.0f32;
    assert_no_alloc(|| {
        let shapes = chord::intervals::ALL.map(Shape::Intervals);
        let stacks = [Shape::ScaleStack { notes: 3 }, Shape::ScaleStack { notes: 4 }];
        for shape in shapes.into_iter().chain(stacks) {
            for root in [Root::Name { semitone: 10 }, Root::Degree(5)] {
                for (spread, drop) in (0..4).zip(chord::Drop::ALL) {
                    let voicing = Voicing {
                        octave: 1,
                        inversion: 1,
                        spread,
                        drop,
                    };
                    total += chord::resolve(root, shape, voicing, &tuning, major)
                        .as_slice()
                        .iter()
                        .sum::<f32>();
                    // Chord's root cable: a pitch between two keys.
                    total += chord::resolve_from_pitch(0.0123, shape, voicing, &tuning)
                        .as_slice()
                        .iter()
                        .sum::<f32>();
                }
            }
        }
    });
    assert!(total.is_finite());
}
