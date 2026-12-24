//! Unit tests for Strum that hand it values the harness refuses.

use super::{STRUM, Strum};
use kudelma_core::testing::{BundleLayout, run_bundles};
use kudelma_core::{Module, ModuleConfig, ProcessContext, Width, param_index};

/// Frames in [`starts`]: past the last start at the top `time`.
const FRAMES: usize = 30_000;

/// Output voices of [`starts`].
const VOICES: usize = 4;

/// The frames Strum starts a C E G chord, struck on frame 0, with `time`
/// handed straight to `set_param`, as a saved value or a modulation could
/// reach it without the controller's clamp.
fn starts(time: f32) -> Vec<usize> {
    let mut strum = Strum::new(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: FRAMES,
    });
    strum.set_param(param_index!(STRUM, "voices"), VOICES as f32);
    strum.set_param(Strum::TIME, time);
    let note = Width { voices: 3, sides: 1 };
    let inputs = BundleLayout::new(STRUM.inputs.iter().map(|_| note).collect());
    let mut channels = vec![vec![0.0; FRAMES]; inputs.channels()];
    for (voice, semitones) in [0.0, 4.0, 7.0].into_iter().enumerate() {
        channels[inputs.index(Strum::PITCH_IN, voice, 0)].fill(semitones / 120.0);
        channels[inputs.index(Strum::GATE_IN, voice, 0)].fill(1.0);
        channels[inputs.index(Strum::VELOCITY_IN, voice, 0)].fill(1.0);
    }
    let outputs = BundleLayout::new(vec![
        Width {
            voices: VOICES,
            sides: 1
        };
        STRUM.outputs.len()
    ]);
    let mut out = vec![vec![0.0; FRAMES]; outputs.channels()];
    run_bundles(
        &mut strum,
        &ProcessContext::new(48_000.0, FRAMES, &[]),
        &inputs,
        &channels.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        &vec![true; STRUM.inputs.len()],
        &outputs,
        &mut out.iter_mut().map(Vec::as_mut_slice).collect::<Vec<_>>(),
    );
    let mut starts: Vec<usize> = (0..VOICES)
        .flat_map(|voice| {
            let gate = &out[outputs.index(Strum::GATE_OUT, voice, 0)];
            (0..FRAMES).filter(move |&f| gate[f] > 0.5 && (f == 0 || gate[f - 1] <= 0.5))
        })
        .collect();
    starts.sort_unstable();
    starts
}

/// `time` goes through the parameter's own clamp: NaN reads as its default
/// of 0.03 s (1,440 frames), and +inf as its top of 0.25 s (12,000 frames).
#[test]
fn time_reads_nan_as_the_default_and_infinity_as_the_top() {
    assert_eq!(starts(f32::NAN), vec![0, 1_440, 2_880]);
    assert_eq!(starts(f32::INFINITY), vec![0, 12_000, 24_000]);
}
