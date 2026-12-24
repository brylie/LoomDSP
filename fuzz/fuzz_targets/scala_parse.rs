//! Fuzzes the Scala file reader (`kudelma_theory::scala`): any bytes must give
//! an error or a tuning, never a panic, and every tuning it gives must be
//! one a patch can hold again from its own pitches.

#![no_main]

use libfuzzer_sys::fuzz_target;
use kudelma_theory::scala;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = scala::decode(data) else {
        return;
    };
    let Ok(file) = scala::parse(&text) else {
        return;
    };
    let tuning = file.tuning();
    assert!((1..=64).contains(&tuning.count()), "1 to 64 classes");
    assert!(tuning.period_cents().is_finite(), "a finite period");
    // The pitches as written build the same tuning, as a patch reads them.
    let again: Vec<scala::Pitch> = file
        .pitches()
        .iter()
        .map(|pitch| scala::parse_pitch(pitch.token()).expect("a pitch read once reads again"))
        .collect();
    assert_eq!(scala::tuning_of(&again).as_ref(), Ok(tuning), "the same tuning");
});
