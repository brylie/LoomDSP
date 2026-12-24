//! Unit tests for Note hold's list of sounding notes.

use super::{HELD, HOLD, Held, Hold};
use kudelma_core::testing::{BundleLayout, run_bundles};
use kudelma_core::{Module, ModuleConfig, ProcessContext, Width, param_index};
use kudelma_dsp::voice::NoteId;

/// A sounding note of id `id` that rose on frame `rise`.
fn held(id: u64, rise: u64) -> Held {
    Held {
        id: NoteId(id),
        input: None,
        rise,
        end: None,
        factor: 1.0,
        waiting: false,
        latched: false,
        serial: 0,
    }
}

/// A full list makes room for a new pitch by ending the note that started
/// first; a pitch that already sounds keeps its own place.
#[test]
fn a_full_list_ends_the_note_that_started_first() {
    let mut hold = Hold::new(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 64,
    });
    // Slot 5 rose first.
    for (slot, note) in hold.notes.iter_mut().enumerate() {
        let rise = if slot == 5 { 1 } else { 100 + slot as u64 };
        *note = Some(held(1_000 + slot as u64, rise));
    }
    assert_eq!(hold.notes.len(), HELD);
    assert_eq!(hold.slot_for(NoteId(1_007)), 7);
    assert!(hold.notes[5].is_some());
    assert_eq!(hold.slot_for(NoteId(9_999)), 5);
    assert!(hold.notes[5].is_none());
}

/// Frames in each call of [`call`].
const FRAMES: usize = 4;

/// Output voices of [`call`].
const VOICES: usize = 4;

/// Runs `hold` for [`FRAMES`] frames with `width` voices on every note input,
/// input voice `v` at pitch `v` / 120 with its gate from `gate(v, frame)`,
/// and gives the output gates and pitches on the last frame.
fn call(hold: &mut Hold, width: usize, gate: impl Fn(usize, usize) -> f32) -> Vec<(f32, f32)> {
    let note = Width {
        voices: width,
        sides: 1,
    };
    let widths: Vec<Width> = HOLD
        .inputs
        .iter()
        .map(|port| if port.name == "hold" { Width::MONO } else { note })
        .collect();
    let inputs = BundleLayout::new(widths);
    let mut channels = vec![vec![0.0; FRAMES]; inputs.channels()];
    for voice in 0..width {
        for frame in 0..FRAMES {
            channels[inputs.index(Hold::PITCH_IN, voice, 0)][frame] = voice as f32 / 120.0;
            channels[inputs.index(Hold::GATE_IN, voice, 0)][frame] = gate(voice, frame);
            channels[inputs.index(Hold::VELOCITY_IN, voice, 0)][frame] = 1.0;
        }
    }
    let outputs = BundleLayout::new(vec![
        Width {
            voices: VOICES,
            sides: 1
        };
        HOLD.outputs.len()
    ]);
    let mut out = vec![vec![0.0; FRAMES]; outputs.channels()];
    run_bundles(
        hold,
        &ProcessContext::new(48_000.0, FRAMES, &[]),
        &inputs,
        &channels.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        &vec![true; HOLD.inputs.len()],
        &outputs,
        &mut out.iter_mut().map(Vec::as_mut_slice).collect::<Vec<_>>(),
    );
    (0..VOICES)
        .map(|voice| {
            (
                out[outputs.index(Hold::GATE_OUT, voice, 0)][FRAMES - 1],
                out[outputs.index(Hold::PITCH_OUT, voice, 0)][FRAMES - 1],
            )
        })
        .collect()
}

/// A key held on a voice the cable no longer carries does not count as down:
/// with `latch` on, a press after the cable narrows lets go of the latched
/// notes, so only the new note sounds.
#[test]
fn a_key_past_a_narrowed_cable_does_not_keep_the_latch() {
    let mut hold = Hold::new(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 64,
    });
    hold.set_param(param_index!(HOLD, "latch"), 1.0);
    hold.set_param(param_index!(HOLD, "voices"), VOICES as f32);
    // Two voices: voice 0 rises and falls, voice 1 stays down.
    let first = call(
        &mut hold,
        2,
        |voice, frame| if voice == 1 || frame < 2 { 1.0 } else { 0.0 },
    );
    assert_eq!(first.iter().filter(|(gate, _)| *gate > 0.5).count(), 2, "{first:?}");
    // One voice: voice 0 rises again on frame 0.
    let second = call(&mut hold, 1, |_, _| 1.0);
    let sounding: Vec<f32> = second
        .iter()
        .filter(|(gate, _)| *gate > 0.5)
        .map(|&(_, pitch)| pitch)
        .collect();
    assert_eq!(sounding, vec![0.0], "{second:?}");
}
