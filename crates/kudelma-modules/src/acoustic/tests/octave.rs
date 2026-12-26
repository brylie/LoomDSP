//! Octave on the pitched instruments: whole octaves on the note, as the Pitch
//! input moves it (bars-and-bells.md, plucked-string.md, bowed-string.md, and
//! drum.md).

use super::super::playing::{RATE, make};
use super::super::{BARS, BELLS, BOWED_STRING, DRUM, PLUCKED_STRING, STRING_SECTION};
use kudelma_analysis::tone;
use kudelma_core::signal::pitch;
use kudelma_core::testing::run;
use kudelma_core::{Module, ModuleDescriptor, PortDefault, param_index};

/// Every module with Octave.
const PITCHED: [&ModuleDescriptor; 6] = [&BARS, &BELLS, &PLUCKED_STRING, &DRUM, &BOWED_STRING, &STRING_SECTION];

/// Each module's Octave, in the order of [`PITCHED`].
const OCTAVES: [usize; 6] = [
    param_index!(BARS, "octave"),
    param_index!(BELLS, "octave"),
    param_index!(PLUCKED_STRING, "octave"),
    param_index!(DRUM, "octave"),
    param_index!(BOWED_STRING, "octave"),
    param_index!(STRING_SECTION, "octave"),
];

/// How long each test plays: half a second.
const FRAMES: usize = 24_000;

/// `descriptor`'s Octave.
fn octave(descriptor: &ModuleDescriptor) -> usize {
    let place = PITCHED.iter().position(|pitched| core::ptr::eq(*pitched, descriptor));
    OCTAVES[place.expect("a module with Octave")]
}

/// What `descriptor`'s module plays on `pitch`, a value or a curve as long as
/// the test, in blocks of `block`: a note held for three quarters of the
/// test at velocity 0.8. Pitch has a cable when `cabled` is true; the other
/// inputs but Gate and Velocity have none. `change` sets a parameter before
/// the frame it names.
fn render(
    module: &mut dyn Module,
    descriptor: &ModuleDescriptor,
    pitch: &[f32],
    (block, cabled): (usize, bool),
    change: Option<(usize, usize, f32)>,
) -> Vec<f32> {
    let gate: Vec<f32> = (0..FRAMES)
        .map(|i| if i < FRAMES * 3 / 4 { 1.0 } else { 0.0 })
        .collect();
    let velocity = vec![0.8; FRAMES];
    let rests: Vec<Vec<f32>> = descriptor
        .inputs
        .iter()
        .map(|port| match port.default {
            PortDefault::Value(value) => vec![value; FRAMES],
            _ => vec![0.0; FRAMES],
        })
        .collect();
    let mut inputs: Vec<&[f32]> = Vec::new();
    let mut connected = Vec::new();
    for (index, port) in descriptor.inputs.iter().enumerate() {
        let (signal, cable): (&[f32], bool) = match port.name {
            "pitch" => (pitch, cabled),
            "gate" => (&gate, true),
            "velocity" => (&velocity, true),
            _ => (&rests[index], false),
        };
        inputs.push(signal);
        connected.push(cable);
    }
    let mut out = vec![vec![0.0; FRAMES]; descriptor.outputs.len()];
    let mut start = 0;
    while start < FRAMES {
        let mut end = (start + block).min(FRAMES);
        if let Some((frame, index, value)) = change {
            if frame == start {
                module.set_param(index, value);
            } else if (start..end).contains(&frame) {
                end = frame;
            }
        }
        let parts: Vec<&[f32]> = inputs.iter().map(|input| &input[start..end]).collect();
        let mut outs: Vec<&mut [f32]> = out.iter_mut().map(|out| &mut out[start..end]).collect();
        run(module, RATE, &parts, &connected, &mut outs, &[]);
        start = end;
    }
    out.swap_remove(0)
}

/// What `descriptor` plays at `octaves` on a steady `pitch` with a cable.
fn played(descriptor: &ModuleDescriptor, octaves: f32, pitch: f32) -> Vec<f32> {
    let mut module = make(descriptor, &[(octave(descriptor), octaves)]);
    render(&mut *module, descriptor, &vec![pitch; FRAMES], (512, true), None)
}

/// Octave `k` on a pitch `p` plays bit for bit as the pitch `p + k × 0.1` at
/// Octave 0, low and high, so a note pushed past an instrument's range does what
/// the same pitch on the cable does.
#[test]
fn octave_moves_the_note_as_the_pitch_input_does() {
    for descriptor in PITCHED {
        for (p, k) in [(0.0f32, -1.0f32), (0.0, 1.0), (0.05, 2.0), (0.3, 4.0), (-0.3, -4.0)] {
            let moved = played(descriptor, k, p);
            let cabled = played(descriptor, 0.0, p + k * pitch::PER_OCTAVE);
            // At the ends a note can be past what the instrument sounds, and
            // both are silent alike.
            if k.abs() < 4.0 {
                assert!(moved.iter().any(|&x| x != 0.0), "{} plays", descriptor.id);
            }
            assert!(moved == cabled, "{} at {p} and Octave {k}", descriptor.id);
        }
    }
}

/// Octave 0 is the default and plays as no Octave set, bit for bit, also after
/// another value.
#[test]
fn octave_zero_changes_nothing() {
    for descriptor in PITCHED {
        let index = octave(descriptor);
        assert_eq!(descriptor.params[index].default, 0.0);
        let plain = make(descriptor, &[]);
        let back = make(descriptor, &[(index, 3.0), (index, 0.0)]);
        let pitch = vec![0.07; FRAMES];
        let [mut plain, mut back] = [plain, back];
        let a = render(&mut *plain, descriptor, &pitch, (512, true), None);
        let b = render(&mut *back, descriptor, &pitch, (512, true), None);
        assert!(a == b, "{}", descriptor.id);
    }
}

/// A new Octave while a note rings moves it at once on the strings and the
/// drum, as a step on Pitch does; on Bars and Bells it waits for the strike, as
/// Pitch does there.
#[test]
fn a_new_octave_moves_a_ringing_note_as_pitch_does() {
    let half = FRAMES / 2;
    let step: Vec<f32> = (0..FRAMES).map(|i| if i < half { 0.0 } else { 0.1 }).collect();
    for descriptor in PITCHED {
        let index = octave(descriptor);
        let mut module = make(descriptor, &[]);
        let moved = render(
            &mut *module,
            descriptor,
            &vec![0.0; FRAMES],
            (512, true),
            Some((half, index, 1.0)),
        );
        let mut module = make(descriptor, &[]);
        let stepped = render(&mut *module, descriptor, &step, (512, true), None);
        assert!(moved == stepped, "{}", descriptor.id);
    }
}

/// The same at any block size.
#[test]
fn octave_plays_the_same_at_any_block_size() {
    for descriptor in PITCHED {
        let pitch = vec![0.02; FRAMES];
        let at = |block: usize| {
            let mut module = make(descriptor, &[(octave(descriptor), -2.0)]);
            render(&mut *module, descriptor, &pitch, (block, true), None)
        };
        let whole = at(512);
        assert!(at(1) == whole, "{} by 1", descriptor.id);
        assert!(at(77) == whole, "{} by 77", descriptor.id);
    }
}

/// The pitch `sound` holds from 0.15 s to 0.35 s, in hertz.
fn heard(sound: &[f32]) -> f64 {
    let rate = f64::from(RATE);
    let window = &sound[(0.15 * rate) as usize..(0.35 * rate) as usize];
    tone::pitch(window, rate, 40.0, 2000.0).expect("a pitch").hz
}

/// On a string in tune, Octave −1 on middle C sounds an octave lower, within a
/// cent: the theory of the pitch scale, 0.1 to the octave, not the code's own
/// output.
#[test]
fn octave_down_halves_the_note() {
    for descriptor in [&PLUCKED_STRING, &BOWED_STRING] {
        let up = heard(&played(descriptor, 0.0, 0.0));
        let down = heard(&played(descriptor, -1.0, 0.0));
        let off = tone::cents(down, up / 2.0);
        assert!(off.abs() < 1.0, "{}: {up} Hz and {down} Hz, {off} cents", descriptor.id);
    }
}

/// With no cable in Pitch, the drum's usual note moves: Octave 1 sounds an
/// octave above it (drum.md, rule 14).
#[test]
fn a_drum_with_no_cable_moves_its_usual_note() {
    let usual = |octaves: f32| {
        let mut module = make(&DRUM, &[(octave(&DRUM), octaves)]);
        heard(&render(&mut *module, &DRUM, &vec![0.0; FRAMES], (512, false), None))
    };
    let (home, up) = (usual(0.0), usual(1.0));
    let off = tone::cents(up, 2.0 * home);
    assert!(off.abs() < 5.0, "{home} Hz and {up} Hz, {off} cents");
}
