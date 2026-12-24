use super::*;
use crate::acoustic::playing::{RATE, held, make, play, size};

/// Strikes once at the start with the pedal at `pedal` and gives `frames`.
fn stroke(params: &[(usize, f32)], pedal: Option<&[f32]>, frames: usize) -> Vec<f32> {
    let mut module = make(&CYMBAL, params);
    let gate = held(100, frames);
    let velocity = vec![1.0; frames];
    match pedal {
        Some(pedal) => play(module.as_mut(), 256, &[&gate, &velocity, pedal], 1),
        None => play_default_pedal(module.as_mut(), &gate, &velocity),
    }
}

/// Plays with nothing patched into Pedal.
fn play_default_pedal(module: &mut dyn kudelma_core::Module, gate: &[f32], velocity: &[f32]) -> Vec<f32> {
    let frames = gate.len();
    let pedal = vec![1.0; frames];
    let mut out = vec![0.0; frames];
    for start in (0..frames).step_by(256) {
        let end = (start + 256).min(frames);
        let parts: [&[f32]; 3] = [&gate[start..end], &velocity[start..end], &pedal[start..end]];
        let mut outs: [&mut [f32]; 1] = [&mut out[start..end]];
        kudelma_core::testing::run(module, RATE, &parts, &[true, true, false], &mut outs, &[]);
    }
    out
}

/// The parameter list matches the instruments of the algorithm.
#[test]
fn lists_every_cymbal() {
    assert_eq!(
        CYMBAL.params[Cymbal::INSTRUMENT].max as usize + 1,
        Instrument::ALL.len()
    );
}

/// With nothing in Pedal, the knob is the foot: closed by default, open at 0.
#[test]
fn pedal_knob_is_the_foot_when_unpatched() {
    let frames = RATE as usize;
    let closed = stroke(&[(Cymbal::VARIATION, 0.0)], None, frames);
    let open = stroke(&[(Cymbal::VARIATION, 0.0), (Cymbal::PEDAL, 0.0)], None, frames);
    let tail = (0.4 * RATE) as usize..(0.5 * RATE) as usize;
    assert!(size(&open[tail.clone()]) > 10.0 * size(&closed[tail]));
}

/// A cable in Pedal takes the knob's place.
#[test]
fn pedal_cable_replaces_the_knob() {
    let frames = RATE as usize;
    let open = vec![0.0; frames];
    let cabled = stroke(&[(Cymbal::VARIATION, 0.0)], Some(&open), frames);
    let knob = stroke(&[(Cymbal::VARIATION, 0.0), (Cymbal::PEDAL, 0.0)], None, frames);
    assert_eq!(cabled, knob);
}

/// Above Variation 0 the strokes differ, and the same seed repeats them.
#[test]
fn variation_repeats_with_its_seed() {
    let frames = (0.6 * RATE) as usize;
    let gate: Vec<f32> = (0..frames).map(|i| f32::from(u8::from(i % 7200 < 100))).collect();
    let velocity = vec![0.8; frames];
    let first = |variation: f32| {
        let mut module = make(&CYMBAL, &[(Cymbal::VARIATION, variation)]);
        play_default_pedal(module.as_mut(), &gate, &velocity)
    };
    // Each stroke's loudness: a peak would ride on the contact's hiss, whose
    // noise differs from stroke to stroke at Variation 0 too.
    let levels = |out: &[f32]| -> Vec<f32> {
        out.chunks(7200)
            .map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt())
            .collect()
    };
    let moved = first(1.0);
    assert_eq!(moved, first(1.0));
    let moved = levels(&moved);
    let still = levels(&first(0.0));
    let spread = |p: &[f32]| p.iter().fold(0.0f32, |a, &x| a.max(x)) / p.iter().fold(1.0f32, |a, &x| a.min(x));
    assert!(spread(&moved) > spread(&still), "{moved:?} against {still:?}");
}

/// Output is the same for every block size, including sizes that do not
/// divide the pedal's and the wash's looks every 32 samples.
#[test]
fn block_size_does_not_matter() {
    let frames = 9000;
    let gate: Vec<f32> = (0..frames).map(|i| f32::from(u8::from(i % 3000 < 50))).collect();
    let velocity = vec![0.9; frames];
    let pedal: Vec<f32> = (0..frames).map(|i| if i < 4000 { 0.0 } else { 1.0 }).collect();
    let mut one = make(&CYMBAL, &[]);
    let a = play(one.as_mut(), 1, &[&gate, &velocity, &pedal], 1);
    for size in [7, 33, 512] {
        let mut many = make(&CYMBAL, &[]);
        let b = play(many.as_mut(), size, &[&gate, &velocity, &pedal], 1);
        assert_eq!(a, b, "block size {size}");
    }
}

/// At Variation 0 the hand moves nothing.
#[test]
fn no_variation_moves_nothing() {
    let mut hand = Hand::new(7);
    for _ in 0..100 {
        let aimed = Stroke {
            velocity: 0.7,
            place: 0.3,
            hardness: 0.5,
        };
        assert_eq!(hand.stroke(0.0, aimed), aimed);
    }
}
