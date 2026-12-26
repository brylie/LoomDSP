use super::*;
use crate::fx::delay::tests::{displays_after, note, params};
use kudelma_core::{Module, ModuleConfig};

/// The rate the Delay's tests run at.
const RATE: f64 = 48_000.0;

/// A tempo in 4/4.
fn tempo(bpm: f64) -> Tempo {
    Tempo {
        bpm,
        quarters_per_bar: 4.0,
    }
}

/// The face's time is the module's own: for every case the taps face
/// draws, `taps_time` gives the `time_now` and `held` the module shows
/// after running (module-faces.md, The taps face, Acceptance criteria).
#[test]
fn the_faces_time_is_time_now() {
    let notes = 1.0;
    let cases: [(&[(usize, f32)], f64); 7] = [
        (&[], 120.0),
        (&[(Delay::TIME_MODE, notes)], 120.0),
        (&[(Delay::TIME_MODE, notes), (Delay::TIME_NOTE, note("2 bars"))], 20.0),
        (&[(Delay::MODE, 2.0), (Delay::TAPS, 4.0), (Delay::TIME, 0.010)], 120.0),
        (&[(Delay::MODE, 4.0), (Delay::TIME, 6.0)], 120.0),
        (&[(Delay::MODE, 5.0), (Delay::TIME, 0.001)], 120.0),
        (&[(Delay::TAPS, 4.0), (Delay::TIME, 0.0001)], 120.0),
    ];
    for (changes, bpm) in cases {
        let [time_now, held_now] = displays_after(changes, bpm, 64);
        let (time, held) = taps_time(&params(changes), tempo(bpm), RATE);
        assert_eq!(time as f32, time_now, "{changes:?} at {bpm} BPM");
        assert_eq!(held, held_now == 1.0, "{changes:?} at {bpm} BPM");
    }
}

/// The holds the face draws: "2 bars" at 20 BPM is 24 s, held at 16 s, and
/// at 8 s in Reverse; Reverse plays the whole Time knob; a dotted eighth at 120 BPM is
/// 0.375 s and free (delay-effect.md, rules 5 to 8).
#[test]
fn the_time_holds_at_its_limits() {
    let notes = 1.0;
    let mut bars = params(&[(Delay::TIME_MODE, notes), (Delay::TIME_NOTE, note("2 bars"))]);
    assert_eq!(taps_time(&bars, tempo(20.0), RATE), (16.0, true));
    bars[Delay::MODE] = 4.0;
    assert_eq!(taps_time(&bars, tempo(20.0), RATE), (8.0, true));
    let reverse = params(&[(Delay::MODE, 4.0), (Delay::TIME, 8.0)]);
    assert_eq!(taps_time(&reverse, tempo(120.0), RATE), (8.0, false));
    let dotted = params(&[(Delay::TIME_MODE, notes), (Delay::TIME_NOTE, note("1/8 dotted"))]);
    assert_eq!(taps_time(&dotted, tempo(120.0), RATE), (0.375, false));
    let three_four = Tempo {
        bpm: 120.0,
        quarters_per_bar: 3.0,
    };
    let bar = params(&[(Delay::TIME_MODE, notes), (Delay::TIME_NOTE, note("1 bar"))]);
    assert_eq!(taps_time(&bar, three_four, RATE), (1.5, false), "a bar of 3/4");
}

/// The long notes are exact down to the tempo that makes them 16 s, and
/// held below it: 4 bars at 60 BPM, 4 bars dotted at 90, and 2 bars dotted
/// at 45 (delay-effect.md, rule 6).
#[test]
fn long_notes_reach_16_seconds() {
    for (name, bpm) in [("4 bars", 60.0), ("4 bars dotted", 90.0), ("2 bars dotted", 45.0)] {
        let long = params(&[(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note(name))]);
        assert_eq!(taps_time(&long, tempo(bpm), RATE), (16.0, false), "{name} at {bpm}");
        assert_eq!(
            taps_time(&long, tempo(bpm - 1.0), RATE),
            (16.0, true),
            "{name} below {bpm}"
        );
        let (faster, held) = taps_time(&long, tempo(bpm * 2.0), RATE);
        assert_eq!((faster, held), (8.0, false), "{name} at {}", bpm * 2.0);
    }
}

/// The floors worked out from the rate alone are those the module builds,
/// at every common rate, so the face's floors are the module's own.
#[test]
fn the_floors_are_the_modules_own() {
    for rate in [22_050.0_f32, 44_100.0, 48_000.0, 96_000.0] {
        let mut delay = Delay::new(&ModuleConfig {
            sample_rate: rate,
            max_block: 64,
        });
        delay.reset();
        let floors = Floors::at(f64::from(rate));
        assert_eq!(floors.chain, delay.sides[1].chain, "{rate} Hz");
        assert_eq!(floors.shimmer, delay.shimmer_shift, "{rate} Hz");
        let intervals = &delay.memory[0].intervals;
        assert_eq!(floors.shimmer, intervals.mean().round(), "{rate} Hz");
    }
}
