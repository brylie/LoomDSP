//! Bars and Bells against their specification.

use super::*;
use crate::acoustic::playing::{RATE, bend, brightness, held as gate_for, size};
use kudelma_core::testing::run;

/// Bars.
type Bar = Struck<false>;
/// Bells.
type Bell = Struck<true>;

/// The two modules share the eight instruments, each on one of them.
#[test]
fn every_instrument_is_on_one_module() {
    for instrument in Instrument::ALL {
        let on = [BAR_INSTRUMENTS, BELL_INSTRUMENTS]
            .iter()
            .map(|list| list.iter().filter(|&&own| own == instrument).count())
            .sum::<usize>();
        assert_eq!(on, 1, "{instrument:?}");
    }
    assert_eq!(BAR_INSTRUMENTS.len() + BELL_INSTRUMENTS.len(), Instrument::ALL.len());
}

/// Each module's list of choices names its instruments, in order.
#[test]
fn the_choices_are_the_instruments() {
    for (descriptor, instruments, index) in [
        (&BARS, BAR_INSTRUMENTS, Bar::INSTRUMENT),
        (&BELLS, BELL_INSTRUMENTS, Bell::INSTRUMENT),
    ] {
        let spec = &descriptor.params[index];
        assert_eq!(spec.max as usize + 1, instruments.len(), "{}", descriptor.id);
        let labels = spec.options.choices;
        assert_eq!(labels.len(), instruments.len(), "{}", descriptor.id);
        for (label, instrument) in labels.iter().zip(instruments) {
            let named = format!("{instrument:?}").to_lowercase();
            assert_eq!(label.replace(' ', "").to_lowercase(), named, "{}", descriptor.id);
        }
        assert_eq!(choice(instruments, spec.default), instruments[0], "{}", descriptor.id);
    }
}

/// Bells holds the instruments whose modes beat, and Bars the rest. The lists
/// that hide a control on Bars name the instruments that lack it, and Bells has
/// no instrument that would use Position or Resonator.
#[test]
fn hidden_controls_follow_the_instrument() {
    for (index, &instrument) in BAR_INSTRUMENTS.iter().enumerate() {
        let index = index as u32;
        assert!(!instrument.beats(), "{instrument:?}");
        assert_eq!(FREE.contains(&index), instrument.has_place(), "{instrument:?}");
        assert_eq!(TUBES.contains(&index), instrument.has_resonator(), "{instrument:?}");
    }
    for &instrument in BELL_INSTRUMENTS {
        assert!(instrument.beats(), "{instrument:?}");
        assert!(!instrument.has_place() && !instrument.has_resonator(), "{instrument:?}");
    }
    let names = |descriptor: &ModuleDescriptor| descriptor.params.iter().map(|p| p.name).collect::<Vec<_>>();
    assert!(!names(&BARS).contains(&"beats"));
    assert!(!names(&BELLS).contains(&"position") && !names(&BELLS).contains(&"resonator"));
}

/// The defaults are the algorithm's usual playing, and a setting a module
/// lacks is played at the usual one.
#[test]
fn the_defaults_are_the_usual_playing() {
    let usual = Settings::usual(Instrument::Marimba, 440.0);
    let bar = |i: usize| BARS.params[i].default;
    assert_eq!(bar(Bar::HARDNESS), usual.hardness);
    assert_eq!(bar(Bar::POSITION), usual.place);
    assert_eq!(bar(Bar::RING), usual.ring);
    assert_eq!(bar(Bar::DAMP), usual.damp);
    assert_eq!(bar(Bar::THIRD), usual.resonator);
    let bell = |i: usize| BELLS.params[i].default;
    assert_eq!(bell(Bell::HARDNESS), usual.hardness);
    assert_eq!(bell(Bell::RING), usual.ring);
    assert_eq!(bell(Bell::DAMP), usual.damp);
    assert_eq!(bell(Bell::THIRD), usual.beats);
    assert_eq!(
        (NO_PLACE, NO_TUBE, NO_BEATS),
        (usual.place, usual.resonator, usual.beats)
    );
}

/// The module with these parameters set, and reset.
fn make<const BELL: bool>(params: &[(usize, f32)]) -> Struck<BELL> {
    let mut module = Struck::<BELL>::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// Plays `pitch`, `gate`, and `velocity` in blocks of `block`.
fn play<const BELL: bool>(
    module: &mut Struck<BELL>,
    block: usize,
    pitch: &[f32],
    gate: &[f32],
    velocity: &[f32],
) -> Vec<f32> {
    let mut out = vec![0.0; gate.len()];
    for start in (0..out.len()).step_by(block) {
        let end = (start + block).min(out.len());
        run(
            module,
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
fn note<const BELL: bool>(module: &mut Struck<BELL>, velocity: f32, held: usize, frames: usize) -> Vec<f32> {
    play(
        module,
        512,
        &vec![0.0; frames],
        &gate_for(held, frames),
        &vec![velocity; frames],
    )
}

/// A note rings out with Let ring on, and stops at the gate's end with it
/// off, on every instrument of one module (bars-and-bells.md, Controls).
fn let_ring_decides<const BELL: bool>() {
    for instrument in 0..Struck::<BELL>::INSTRUMENTS.len() {
        let with = |let_ring| {
            let mut module = make::<BELL>(&[
                (Struck::<BELL>::INSTRUMENT, instrument as f32),
                (Struck::<BELL>::LET_RING, let_ring),
                (Struck::<BELL>::RING, 3.0),
            ]);
            size(&note(&mut module, 1.0, 2400, 24_000)[19_200..])
        };
        let (on, off) = (with(1.0), with(0.0));
        assert!(on > 1e-3, "{BELL} {instrument}: {on}");
        assert!(off < 0.05 * on, "{BELL} {instrument}: {off} of {on}");
    }
}

/// Let ring decides at the end of the gate, on both modules.
#[test]
fn let_ring_decides_at_the_end_of_the_gate() {
    let_ring_decides::<false>();
    let_ring_decides::<true>();
}

/// Velocity makes a note louder and brighter, and no velocity makes none.
#[test]
fn velocity_is_loudness_and_brightness() {
    let bright = |velocity| brightness(&note(&mut make::<false>(&[]), velocity, 2400, 9600));
    assert!(bright(1.0) > 1.05 * bright(0.3), "{} {}", bright(1.0), bright(0.3));
    let level = |velocity| size(&note(&mut make::<false>(&[]), velocity, 2400, 9600));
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
        play(&mut make::<false>(&[]), 512, &still, &gate, &one),
        play(&mut make::<false>(&[]), 512, &moved, &gate, &one)
    );
}

/// A new value of each of `changes` waits for the strike (rule 3).
fn waits_for_the_strike<const BELL: bool>(changes: &[(usize, f32)]) {
    for &(index, value) in changes {
        let (mut same, mut other) = (make::<BELL>(&[]), make::<BELL>(&[]));
        let _ = note(&mut same, 1.0, 2400, 4800);
        let _ = note(&mut other, 1.0, 2400, 4800);
        other.set_param(index, value);
        let rest = [0.0; 4800];
        assert_eq!(
            play(&mut same, 512, &rest, &rest, &rest),
            play(&mut other, 512, &rest, &rest, &rest),
            "{BELL} {index}"
        );
        assert_ne!(
            note(&mut same, 1.0, 2400, 4800),
            note(&mut other, 1.0, 2400, 4800),
            "{BELL} {index}"
        );
    }
}

/// A new Instrument, Hardness, or Position waits for the strike (rule 3).
#[test]
fn some_controls_wait_for_the_strike() {
    waits_for_the_strike::<false>(&[(Bar::INSTRUMENT, 4.0), (Bar::HARDNESS, 1.0), (Bar::POSITION, 0.1)]);
    waits_for_the_strike::<true>(&[(Bell::INSTRUMENT, 1.0), (Bell::HARDNESS, 1.0)]);
}

/// A control that acts at once makes no click when it jumps while the note
/// rings, on every instrument of one module (rule 3).
fn no_click<const BELL: bool>() {
    for instrument in 0..Struck::<BELL>::INSTRUMENTS.len() {
        for index in Struck::<BELL>::GLIDING {
            let spec = &Struck::<BELL>::DESCRIPTOR.params[index];
            for (from, to) in [(spec.min, spec.max), (spec.max, spec.min)] {
                let jumps = |moves: bool| {
                    let mut module = make::<BELL>(&[(Struck::<BELL>::INSTRUMENT, instrument as f32), (index, from)]);
                    let _ = note(&mut module, 1.0, 2400, 4800);
                    if moves {
                        module.set_param(index, to);
                    }
                    let rest = [0.0; 4800];
                    bend(&play(&mut module, 512, &rest, &rest, &rest))
                };
                let (still, moved) = (jumps(false), jumps(true));
                assert!(
                    moved < 1.5 * still + 1e-3,
                    "{BELL} {instrument} {} {from}: {moved}, not {still}",
                    spec.name
                );
            }
        }
    }
}

/// A jump makes no click, on both modules.
#[test]
fn a_jump_makes_no_click() {
    no_click::<false>();
    no_click::<true>();
}

/// The same notes give the same samples in any block size and on any run, on
/// every instrument of one module.
fn same_in_any_block<const BELL: bool>() {
    let frames = 9600;
    let gate: Vec<f32> = (0..frames).map(|i| f32::from(u8::from(i % 1500 < 700))).collect();
    let pitch: Vec<f32> = (0..frames).map(|i| (i / 1500) as f32 * 0.03).collect();
    let velocity = vec![0.8; frames];
    for instrument in 0..Struck::<BELL>::INSTRUMENTS.len() {
        let with = |block| {
            let mut module = make::<BELL>(&[
                (Struck::<BELL>::INSTRUMENT, instrument as f32),
                (Struck::<BELL>::LET_RING, 0.0),
            ]);
            play(&mut module, block, &pitch, &gate, &velocity)
        };
        let whole = with(512);
        assert_eq!(whole, with(1), "{BELL} {instrument}");
        assert_eq!(whole, with(77), "{BELL} {instrument}");
    }
}

/// Any block size plays the same, on both modules.
#[test]
fn any_block_size_plays_the_same() {
    same_in_any_block::<false>();
    same_in_any_block::<true>();
}

/// A bar and a bell are two types, so neither takes the other's state.
#[test]
fn a_bar_never_takes_a_bell() {
    let (mut bar, bell) = (make::<false>(&[]), make::<true>(&[]));
    assert!(!bar.copy_state_from(&bell));
    assert!(bar.copy_state_from(&make::<false>(&[])));
}

/// Inputs that are no numbers leave the sound finite, and the next good note
/// plays.
#[test]
fn bad_inputs_do_not_stay() {
    let mut bars = make::<false>(&[]);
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
    let mut bars = make::<false>(&[(Bar::RING, 2.0)]);
    let read = |bars: &Bar| {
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
    fn told<const BELL: bool>(params: &[(usize, f32)]) -> f32 {
        let mut module = make::<BELL>(params);
        let _ = note(&mut module, 1.0, 2400, 2400);
        let mut values = [0.0; 2];
        module.displays(&mut values);
        values[1]
    }
    let open = told::<false>(&[]);
    assert!(told::<false>(&[(Bar::THIRD, 0.0)]) > 1.2 * open);
    assert!(told::<false>(&[(Bar::DAMP, 1.0)]) < 0.05);
    let bowl = [(Bell::INSTRUMENT, 1.0), (Bell::RING, BELLS.params[Bell::RING].max)];
    assert!(told::<true>(&bowl) <= LONGEST);
}

/// At rest the ring time is that of the instrument chosen, before it is struck.
#[test]
fn a_chosen_instrument_tells_its_ring_time() {
    let bowl = BELL_INSTRUMENTS
        .iter()
        .position(|i| *i == Instrument::SingingBowl)
        .unwrap();
    let mut bells = make::<true>(&[(Bell::INSTRUMENT, bowl as f32)]);
    let _ = play(&mut bells, 512, &[0.0; 512], &[0.0; 512], &[0.0; 512]);
    let mut values = [9.0; 2];
    bells.displays(&mut values);
    assert_eq!(values[0], 0.0);
    let real = Instrument::SingingBowl.rings_for(pitch::to_hz(0.0));
    assert!((values[1] - real).abs() < 1e-3, "{}", values[1]);
}
