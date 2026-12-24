//! Bars and Bells against its specification.

use super::*;
use crate::acoustic::playing::{RATE, bend, brightness, held as gate_for, size};
use kudelma_core::testing::run;

/// The lists that hide a control name the instruments that lack it.
#[test]
fn hidden_controls_follow_the_instrument() {
    for (index, instrument) in Instrument::ALL.into_iter().enumerate() {
        let index = index as u32;
        assert_eq!(BARS.contains(&index), instrument.has_place(), "{instrument:?}");
        assert_eq!(TUBES.contains(&index), instrument.has_resonator(), "{instrument:?}");
        assert_eq!(PAIRS.contains(&index), instrument.beats(), "{instrument:?}");
    }
}

/// The defaults are the algorithm's usual playing.
#[test]
fn the_defaults_are_the_usual_playing() {
    let usual = Settings::usual(Instrument::Marimba, 440.0);
    let default = |i: usize| BARS_AND_BELLS.params[i].default;
    assert_eq!(default(Bars::HARDNESS), usual.hardness);
    assert_eq!(default(Bars::POSITION), usual.place);
    assert_eq!(default(Bars::RING), usual.ring);
    assert_eq!(default(Bars::DAMP), usual.damp);
    assert_eq!(default(Bars::RESONATOR), usual.resonator);
    assert_eq!(default(Bars::BEATS), usual.beats);
}

/// The module with these parameters set, and reset.
fn make(params: &[(usize, f32)]) -> Bars {
    let mut bars = Bars::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for &(index, value) in params {
        bars.set_param(index, value);
    }
    bars.reset();
    bars
}

/// Plays `pitch`, `gate`, and `velocity` in blocks of `block`.
fn play(bars: &mut Bars, block: usize, pitch: &[f32], gate: &[f32], velocity: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0; gate.len()];
    for start in (0..out.len()).step_by(block) {
        let end = (start + block).min(out.len());
        run(
            bars,
            RATE,
            &[&pitch[start..end], &gate[start..end], &velocity[start..end]],
            &[true; 3],
            &mut [&mut out[start..end]],
            &[],
        );
    }
    out
}

/// One note at middle C, held for `held` of `frames` samples.
fn note(bars: &mut Bars, velocity: f32, held: usize, frames: usize) -> Vec<f32> {
    play(
        bars,
        512,
        &vec![0.0; frames],
        &gate_for(held, frames),
        &vec![velocity; frames],
    )
}

/// A note rings out with Let ring on, and stops at the gate's end with it
/// off, on every instrument (bars-and-bells.md, Controls).
#[test]
fn let_ring_decides_at_the_end_of_the_gate() {
    for instrument in 0..8 {
        let with = |let_ring| {
            let mut bars = make(&[
                (Bars::INSTRUMENT, instrument as f32),
                (Bars::LET_RING, let_ring),
                (Bars::RING, 3.0),
            ]);
            size(&note(&mut bars, 1.0, 2400, 24_000)[19_200..])
        };
        let (on, off) = (with(1.0), with(0.0));
        assert!(on > 1e-3, "{instrument}: {on}");
        assert!(off < 0.05 * on, "{instrument}: {off} of {on}");
    }
}

/// Velocity makes a note louder and brighter, and no velocity makes none.
#[test]
fn velocity_is_loudness_and_brightness() {
    let bright = |velocity| brightness(&note(&mut make(&[]), velocity, 2400, 9600));
    assert!(bright(1.0) > 1.05 * bright(0.3), "{} {}", bright(1.0), bright(0.3));
    let level = |velocity| size(&note(&mut make(&[]), velocity, 2400, 9600));
    assert!(level(1.0) > 2.0 * level(0.3));
    assert!(level(0.3) > 0.0);
    assert_eq!(level(0.0), 0.0);
}

/// A pitch that moves after the strike changes nothing until the next one.
#[test]
fn pitch_is_read_at_the_strike() {
    let gate = vec![1.0; 9600];
    let (still, one) = (vec![0.0; 9600], vec![1.0; 9600]);
    let moved: Vec<f32> = (0..9600).map(|i| if i < 10 { 0.0 } else { 0.1 }).collect();
    assert_eq!(
        play(&mut make(&[]), 512, &still, &gate, &one),
        play(&mut make(&[]), 512, &moved, &gate, &one)
    );
}

/// A new Instrument, Hardness, or Position waits for the strike (rule 3).
#[test]
fn some_controls_wait_for_the_strike() {
    for (index, value) in [(Bars::INSTRUMENT, 4.0), (Bars::HARDNESS, 1.0), (Bars::POSITION, 0.1)] {
        let (mut same, mut other) = (make(&[]), make(&[]));
        let _ = note(&mut same, 1.0, 2400, 4800);
        let _ = note(&mut other, 1.0, 2400, 4800);
        other.set_param(index, value);
        let rest = [0.0; 4800];
        assert_eq!(
            play(&mut same, 512, &rest, &rest, &rest),
            play(&mut other, 512, &rest, &rest, &rest),
            "{index}"
        );
        assert_ne!(
            note(&mut same, 1.0, 2400, 4800),
            note(&mut other, 1.0, 2400, 4800),
            "{index}"
        );
    }
}

/// A control that acts at once makes no click when it jumps while the note
/// rings (rule 3).
#[test]
fn a_jump_makes_no_click() {
    for instrument in 0..8 {
        for index in Bars::GLIDING {
            let spec = &BARS_AND_BELLS.params[index];
            for (from, to) in [(spec.min, spec.max), (spec.max, spec.min)] {
                let jumps = |moves: bool| {
                    let mut bars = make(&[(Bars::INSTRUMENT, instrument as f32), (index, from)]);
                    let _ = note(&mut bars, 1.0, 2400, 4800);
                    if moves {
                        bars.set_param(index, to);
                    }
                    let rest = [0.0; 4800];
                    bend(&play(&mut bars, 512, &rest, &rest, &rest))
                };
                let (still, moved) = (jumps(false), jumps(true));
                assert!(
                    moved < 1.5 * still + 1e-3,
                    "{instrument} {} {from}: {moved}, not {still}",
                    spec.name
                );
            }
        }
    }
}

/// The same notes give the same samples in any block size and on any run.
#[test]
fn any_block_size_plays_the_same() {
    let frames = 9600;
    let gate: Vec<f32> = (0..frames).map(|i| f32::from(u8::from(i % 1500 < 700))).collect();
    let pitch: Vec<f32> = (0..frames).map(|i| (i / 1500) as f32 * 0.03).collect();
    let velocity = vec![0.8; frames];
    for instrument in 0..8 {
        let with = |block| {
            let mut bars = make(&[(Bars::INSTRUMENT, instrument as f32), (Bars::LET_RING, 0.0)]);
            play(&mut bars, block, &pitch, &gate, &velocity)
        };
        let whole = with(512);
        assert_eq!(whole, with(1));
        assert_eq!(whole, with(77));
    }
}

/// Inputs that are no numbers leave the sound finite, and the next good note
/// plays.
#[test]
fn bad_inputs_do_not_stay() {
    let mut bars = make(&[]);
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN];
    let gate = [0.0, 1.0, 0.0, 1.0];
    assert!(play(&mut bars, 4, &bad, &gate, &bad).iter().all(|x| x.is_finite()));
    let _ = play(&mut bars, 4, &[0.0; 4], &[0.0; 4], &[0.0; 4]);
    let after = note(&mut bars, 1.0, 2400, 4800);
    assert!(after.iter().all(|x| x.is_finite()) && size(&after) > 1e-3);
}

/// The lights: at rest 0, then a swing that falls and the time it rings.
#[test]
fn the_displays_tell_the_note() {
    let mut bars = make(&[(Bars::RING, 2.0)]);
    let read = |bars: &Bars| {
        let mut values = [9.0; 2];
        bars.displays(&mut values);
        values
    };
    assert_eq!(read(&bars), [0.0, 0.0]);
    let _ = note(&mut bars, 1.0, 2400, 2400);
    let [early, rings] = read(&bars);
    assert!((0.05..=1.0).contains(&early), "{early}");
    let real = Instrument::Marimba.rings_for(pitch::to_hz(0.0));
    assert!((rings - 2.0 * real).abs() < 1e-3, "{rings}");
    let _ = play(&mut bars, 512, &[0.0; 4800], &[0.0; 4800], &[0.0; 4800]);
    assert!(read(&bars)[0] < early);
}

/// The ring time that the face tells is the one that is heard, with Damp and the tube
/// counted in, and a ring too long for the display stays at its end.
#[test]
fn the_ring_time_counts_damp_and_the_tube() {
    let told = |params: &[(usize, f32)]| {
        let mut bars = make(params);
        let _ = note(&mut bars, 1.0, 2400, 2400);
        let mut values = [0.0; 2];
        bars.displays(&mut values);
        values[1]
    };
    let open = told(&[]);
    assert!(told(&[(Bars::RESONATOR, 0.0)]) > 1.2 * open);
    assert!(told(&[(Bars::DAMP, 1.0)]) < 0.05);
    let bell = [
        (Bars::INSTRUMENT, 5.0),
        (Bars::RING, BARS_AND_BELLS.params[Bars::RING].max),
    ];
    assert!(told(&bell) <= LONGEST);
}

/// At rest the ring time is that of the instrument chosen, before it is struck.
#[test]
fn a_chosen_instrument_tells_its_ring_time() {
    let bowl = Instrument::ALL
        .iter()
        .position(|i| *i == Instrument::SingingBowl)
        .unwrap();
    let mut bars = make(&[(Bars::INSTRUMENT, bowl as f32)]);
    let _ = play(&mut bars, 512, &[0.0; 512], &[0.0; 512], &[0.0; 512]);
    let mut values = [9.0; 2];
    bars.displays(&mut values);
    assert_eq!(values[0], 0.0);
    let real = Instrument::SingingBowl.rings_for(pitch::to_hz(0.0));
    assert!((values[1] - real).abs() < 1e-3, "{}", values[1]);
}
