use super::*;
use loom_core::testing::{BundleLayout, run_bundles};
use loom_core::{ProcessContext, Width};

const RATE: f32 = 48_000.0;
const FRAMES: usize = 64;

/// Note values after one block with `pitches` held (each gate high when its
/// flag is set). Returns `count` and the 12 name gates, read on the last
/// frame.
fn play(values: &mut NoteValues, pitches: &[f32], held: &[bool]) -> (f32, [f32; 12]) {
    let width = Width {
        voices: pitches.len(),
        sides: 1,
    };
    let inputs = BundleLayout::new(vec![width, width]);
    let outputs = BundleLayout::new(vec![Width::MONO; 13]);
    let pitch: Vec<Vec<f32>> = pitches.iter().map(|&p| vec![p; FRAMES]).collect();
    let gate: Vec<Vec<f32>> = held.iter().map(|&h| vec![if h { 1.0 } else { 0.0 }; FRAMES]).collect();
    // The layout puts each port's first voice first, then the rest.
    let mut channels: Vec<&[f32]> = vec![&[]; 2 * pitches.len()];
    for voice in 0..pitches.len() {
        channels[inputs.index(NoteValues::PITCH, voice, 0)] = &pitch[voice];
        channels[inputs.index(NoteValues::GATE, voice, 0)] = &gate[voice];
    }
    let mut out = vec![vec![0.0; FRAMES]; 13];
    let mut refs: Vec<&mut [f32]> = out.iter_mut().map(Vec::as_mut_slice).collect();
    run_bundles(
        values,
        &ProcessContext::new(RATE, FRAMES, &[]),
        &inputs,
        &channels,
        &[true, true],
        &outputs,
        &mut refs,
    );
    let mut names = [0.0; 12];
    for (class, name) in names.iter_mut().enumerate() {
        *name = out[NoteValues::FIRST_NAME + class][FRAMES - 1];
    }
    (out[NoteValues::COUNT][FRAMES - 1], names)
}

/// A fresh module with nothing held.
fn fresh() -> NoteValues {
    NoteValues::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    })
}

/// The classes whose gate is high.
fn lit(names: [f32; 12]) -> Vec<usize> {
    (0..12).filter(|&c| names[c] == 1.0).collect()
}

/// A held C major triad counts 3 and lights C, E, and G only; the display
/// words read the same (rules 2 and 3).
#[test]
fn a_c_major_triad_counts_three_and_lights_c_e_g() {
    let mut values = fresh();
    let semitone = 1.0 / 120.0;
    let (count, names) = play(&mut values, &[0.0, 4.0 * semitone, 0.1 + 7.0 * semitone], &[true; 3]);
    assert_eq!(count, 3.0);
    assert_eq!(lit(names), [0, 4, 7]);
    let mut displays = [0.0; 2];
    values.displays(&mut displays);
    assert_eq!(names_of(displays[0], " "), "C E G");
    assert_eq!(displays[1], 3.0);
}

/// A voice whose gate is low neither counts nor lights its name, and two
/// voices on one name light it once.
#[test]
fn only_held_voices_count() {
    let mut values = fresh();
    let (count, names) = play(&mut values, &[0.0, 0.1, 2.0 / 120.0], &[true, true, false]);
    assert_eq!(count, 2.0);
    assert_eq!(lit(names), [0]);
    let (count, names) = play(&mut values, &[0.0, 0.1, 2.0 / 120.0], &[false; 3]);
    assert_eq!((count, lit(names)), (0.0, vec![]));
}

/// In 19-note equal temperament, step 6 (378.9 cents) lights E, the nearest
/// name (rule 3).
#[test]
fn a_note_in_another_tuning_lights_the_nearest_name() {
    let mut values = fresh();
    let step6 = 6.0 / 19.0 * 0.1;
    let (_, names) = play(&mut values, &[step6], &[true]);
    assert_eq!(lit(names), [4]);
}

/// A non-finite pitch reads as C (rule 4).
#[test]
fn a_non_finite_pitch_lights_c() {
    let (_, names) = play(&mut fresh(), &[f32::NAN], &[true]);
    assert_eq!(lit(names), [0]);
}

/// The readout and the spoken line name what is held.
#[test]
fn the_words_name_the_notes() {
    assert_eq!(names_of(0.0, " "), "None");
    assert_eq!(names_of(f32::from(1_u16 | 1 << 11), " "), "C B");
    assert_eq!(
        names_of(4095.0, " "),
        "C C# D D# E F F# G G# A A# B",
        "all 12, spelled with sharps as the app's note readouts are"
    );
    let panel = |displays: &[f32], text: fn(&PanelRead<'_>) -> String| {
        text(&PanelRead {
            displays,
            params: &[],
            tempo: 120.0,
            quarters_per_bar: 4.0,
        })
    };
    let read = |displays: &[f32]| panel(displays, spoken_line);
    assert_eq!(panel(&[4095.0, 12.0], count_text), "12", "the count readout");
    assert_eq!(read(&[0.0, 0.0]), "Note values. No notes.");
    assert_eq!(read(&[1.0, 1.0]), "Note values. 1 note: C.");
    assert_eq!(
        read(&[f32::from(1_u16 | 1 << 4 | 1 << 7), 3.0]),
        "Note values. 3 notes: C, E, G."
    );
    assert_eq!(
        read(&[4095.0, 12.0]),
        "Note values. 12 notes: C, C#, D, D#, E, F, F#, G, G#, A, A#, B."
    );
}

/// A stereo gate cable holds a voice while either side is high, so a gate
/// on the right side alone still counts.
#[test]
fn a_stereo_gate_holds_on_either_side() {
    let inputs = BundleLayout::new(vec![Width::MONO, Width::STEREO]);
    let outputs = BundleLayout::new(vec![Width::MONO; 13]);
    let pitch = vec![4.0 / 120.0; FRAMES];
    let (left, right) = (vec![0.0; FRAMES], vec![1.0; FRAMES]);
    let mut channels: Vec<&[f32]> = vec![&[]; 3];
    channels[inputs.index(NoteValues::PITCH, 0, 0)] = &pitch;
    channels[inputs.index(NoteValues::GATE, 0, 0)] = &left;
    channels[inputs.index(NoteValues::GATE, 0, 1)] = &right;
    let mut out = vec![vec![0.0; FRAMES]; 13];
    let mut refs: Vec<&mut [f32]> = out.iter_mut().map(Vec::as_mut_slice).collect();
    run_bundles(
        &mut fresh(),
        &ProcessContext::new(RATE, FRAMES, &[]),
        &inputs,
        &channels,
        &[true, true],
        &outputs,
        &mut refs,
    );
    assert_eq!(out[NoteValues::COUNT][FRAMES - 1], 1.0, "one voice held");
    assert_eq!(out[NoteValues::FIRST_NAME + 4][FRAMES - 1], 1.0, "E lit");
}

/// A display value that is not finite reads as nothing held, never a panic.
#[test]
fn a_non_finite_display_reads_as_nothing() {
    assert_eq!(names_of(f32::NAN, " "), "None");
    let line = spoken_line(&PanelRead {
        displays: &[f32::NAN, f32::INFINITY],
        params: &[],
        tempo: 120.0,
        quarters_per_bar: 4.0,
    });
    assert_eq!(line, "Note values. No notes.");
}

/// One mono gate under a three-voice pitch cable holds all three notes: a
/// mono cable feeds every voice (rule 1; polyphony.md, rule 6).
#[test]
fn a_mono_gate_holds_every_voice_of_a_wider_pitch() {
    let inputs = BundleLayout::new(vec![Width { voices: 3, sides: 1 }, Width::MONO]);
    let outputs = BundleLayout::new(vec![Width::MONO; 13]);
    let semitone = 1.0 / 120.0;
    let pitches: Vec<Vec<f32>> = [0.0, 4.0 * semitone, 7.0 * semitone]
        .iter()
        .map(|&p| vec![p; FRAMES])
        .collect();
    let gate = vec![1.0; FRAMES];
    let mut channels: Vec<&[f32]> = vec![&[]; 4];
    for (voice, pitch) in pitches.iter().enumerate() {
        channels[inputs.index(NoteValues::PITCH, voice, 0)] = pitch;
    }
    channels[inputs.index(NoteValues::GATE, 0, 0)] = &gate;
    let mut out = vec![vec![0.0; FRAMES]; 13];
    let mut refs: Vec<&mut [f32]> = out.iter_mut().map(Vec::as_mut_slice).collect();
    run_bundles(
        &mut fresh(),
        &ProcessContext::new(RATE, FRAMES, &[]),
        &inputs,
        &channels,
        &[true, true],
        &outputs,
        &mut refs,
    );
    assert_eq!(out[NoteValues::COUNT][FRAMES - 1], 3.0);
    let mut names = [0.0; 12];
    for (class, name) in names.iter_mut().enumerate() {
        *name = out[NoteValues::FIRST_NAME + class][FRAMES - 1];
    }
    assert_eq!(lit(names), [0, 4, 7]);
}
