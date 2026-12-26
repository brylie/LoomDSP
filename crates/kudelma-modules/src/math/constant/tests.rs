//! Tests for the Constant (p1-modules.md, Constant family).

use super::*;
use kudelma_core::testing::run;

/// The sample rate the tests run at, in Hz.
const RATE: f32 = 48_000.0;

/// The frames a change of unit fades over at [`RATE`].
const FADE: usize = 240;

/// A Constant settled at these settings.
fn settled(unit: u32, value: f32, level: f32) -> Constant {
    let mut m = Constant::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    m.set_param(Constant::UNIT, unit as f32);
    m.set_param(Constant::VALUE, value);
    m.set_param(Constant::LEVEL, level);
    m.reset();
    m
}

/// The next `frames` of `m`, in blocks of `block`.
fn render(m: &mut Constant, frames: usize, block: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames];
    for part in out.chunks_mut(block) {
        run(m, RATE, &[], &[], &mut [part], &[]);
    }
    out
}

/// On Decibels the output is the level as a factor: 1.0 at 0 dB and 0.5012
/// at -6 dB, and Value does nothing.
#[test]
fn a_level_in_decibels_is_a_factor() {
    for (db, expected) in [(0.0, 1.0), (-6.0, 0.5012), (12.0, 3.981), (-60.0, 0.001)] {
        let out = render(&mut settled(DECIBELS, 7.0, db), 4, 4);
        assert!(
            out.iter().all(|v| (v - expected).abs() < expected * 1e-3),
            "{db} dB: {out:?}"
        );
    }
}

/// On Number the output is exactly Value, and Level does nothing.
#[test]
fn a_number_is_the_value_itself() {
    for value in [-10.0, 0.0, 0.3, 10.0] {
        assert_eq!(render(&mut settled(NUMBER, value, -6.0), 4, 4), [value; 4]);
    }
}

/// A change of Unit moves from one result to the other on a straight line in
/// 5 ms, with no jump, and gives the same frames at any block size.
#[test]
fn a_change_of_unit_fades() {
    let changed = |block: usize| {
        let mut m = settled(NUMBER, 0.0, 0.0);
        m.set_param(Constant::UNIT, DECIBELS as f32);
        render(&mut m, 480, block)
    };
    let out = changed(512);
    assert_eq!(out[0], 0.0);
    assert!(out[FADE..].iter().all(|&y| y == 1.0), "the fade ends on 0 dB");
    for (i, pair) in out.windows(2).enumerate() {
        let step = pair[1] - pair[0];
        assert!(
            (0.0..=1.01 / FADE as f32).contains(&step),
            "a step of {step} at frame {i}"
        );
    }
    for block in [1, 77] {
        assert_eq!(changed(block), out, "block {block}");
    }
}

/// A hidden setting keeps its number: it is there when its unit comes back.
#[test]
fn a_hidden_setting_keeps_its_number() {
    let mut m = settled(NUMBER, 0.3, 0.0);
    m.set_param(Constant::UNIT, DECIBELS as f32);
    render(&mut m, 480, 480);
    m.set_param(Constant::LEVEL, -60.0);
    m.set_param(Constant::UNIT, NUMBER as f32);
    let out = render(&mut m, 480, 480);
    assert_eq!(out[479], 0.3);
}

/// A unit that is not a number is Number, and one past the list is held to
/// it.
#[test]
fn an_odd_unit_is_held_to_the_list() {
    assert_eq!([f32::NAN, -3.0, 0.4, 0.6, 9.0].map(unit_number), [0, 0, 0, 1, 1]);
}
