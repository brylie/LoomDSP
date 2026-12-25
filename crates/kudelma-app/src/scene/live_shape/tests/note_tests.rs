//! Tests for the note picture as the scene fills it: its live line under an
//! assignment, the tempo, and the patch's scale (module-faces.md, The note
//! picture).

use super::Preview;
use crate::scene::{LiveScope, update_tempo_faces};
use kudelma_canvas::{FacePicture, NotesPicture};
use kudelma_core::{MidiEvent, Tempo, input, output, param};
use kudelma_modules::midi::NOTE_IN;
use kudelma_modules::note::{ARPEGGIATOR, HOLD, STRUM};
use kudelma_patch::Hierarchy;

/// The note picture that the panel values hold.
fn picture(p: &Preview) -> NotesPicture {
    let (index, _) = p.node().descriptor.face().expect("a face");
    let value = p.values.get(p.id.0, index).expect("a face value");
    match value.face.as_ref().map(|face| &face.picture) {
        Some(FacePicture::Notes(picture)) => picture.clone(),
        _ => panic!("not a note picture"),
    }
}

/// The spoken description that the panel values hold.
fn words(p: &Preview) -> String {
    let (index, _) = p.node().descriptor.face().expect("a face");
    p.values.face_text(p.id.0, index).expect("a description").to_string()
}

/// Under an assignment on Strum's Time the bars keep their places, and the
/// live line stands at the Time the engine plays, which the description
/// says. A refresh keeps the line, and taking the assignment away takes it.
#[test]
fn an_assignment_moves_the_live_line_and_not_the_bars() {
    let mut p = Preview::of(&STRUM);
    p.play();
    let still = picture(&p);
    assert!(still.live.is_empty());
    assert!(!words(&p).contains("now."));
    let time = param!(STRUM, "time");
    let assignment = p.modulate(time, 0.4);
    p.play();
    p.frame(LiveScope::All);
    let moved = picture(&p);
    assert_eq!(moved.notes_out, still.notes_out);
    let played = p.played(time);
    assert_eq!(moved.live.len(), 1);
    assert!((moved.live[0][0] - played).abs() < 1e-4, "{} s", moved.live[0][0]);
    assert!(
        words(&p).contains("Time is ") && words(&p).contains(" now."),
        "{}",
        words(&p)
    );
    p.refresh();
    assert_eq!(picture(&p).live, moved.live, "a refresh keeps the line");
    p.parts.controller.remove_assignment(assignment).unwrap();
    p.play();
    assert_eq!(picture(&p), still);
}

/// Note Hold's note follows the tempo while Note sets its length, and a step
/// of the faces' tempo leaves the picture alone in the other modes.
#[test]
fn a_note_length_follows_the_faces_tempo() {
    let mut p = Preview::of(&HOLD);
    let step = |p: &mut Preview| {
        let slow = Tempo {
            bpm: 60.0,
            quarters_per_bar: 4.0,
        };
        update_tempo_faces(
            &mut p.values,
            &p.parts.controller,
            &Hierarchy::flat(),
            (&|_, _| None, slow, None),
            None,
        );
    };
    p.set(param!(HOLD, "length_mode"), 3.0);
    p.play();
    let scaled = picture(&p);
    step(&mut p);
    assert_eq!(picture(&p), scaled, "Scaled reads no tempo");
    p.set(param!(HOLD, "length_mode"), 2.0);
    p.play();
    let length = |picture: &NotesPicture| picture.notes_out[0].to.unwrap() * picture.seconds;
    let before = length(&picture(&p));
    step(&mut p);
    assert!((length(&picture(&p)) - 1.0).abs() < 1e-3, "a quarter note at 60");
    assert!(before < 1.0);
}

/// The picture is the same while the module plays: a frame changes nothing,
/// so the canvas builds nothing again.
#[test]
fn playing_changes_nothing() {
    let mut p = Preview::of(&STRUM);
    p.play();
    let before = p.values.generation();
    for _ in 0..4 {
        p.frame(LiveScope::All);
        p.refresh();
    }
    assert_eq!(p.values.generation(), before);
}

/// While keys are down the Arpeggiator draws and names them, with the step
/// that plays, and it goes back to its example when they come up. A second
/// refresh with nothing new keeps what is drawn, and all of it is a live
/// value.
#[test]
fn the_arpeggiator_follows_the_keys() {
    let mut p = Preview::of(&ARPEGGIATOR);
    let c = &mut p.parts.controller;
    let keys = c.add_module(&NOTE_IN).unwrap();
    // Room for both keys: it starts with one voice.
    c.set(keys, param!(NOTE_IN, "voices"), 4.0).unwrap();
    c.connect_ports(keys, output!(NOTE_IN, "pitch"), p.id, input!(ARPEGGIATOR, "pitch"))
        .unwrap();
    c.connect_ports(keys, output!(NOTE_IN, "gate"), p.id, input!(ARPEGGIATOR, "gate"))
        .unwrap();
    c.set_running(true).unwrap();
    p.play();
    let rest = picture(&p);
    assert_eq!(rest.readout, "Example: 8 steps shown");
    assert_eq!(rest.notes_in.len(), 3);
    for key in [62, 65] {
        p.parts.midi.send(MidiEvent::note_on(0, 0, key, 100));
    }
    p.play();
    let playing = picture(&p);
    assert_eq!(playing.readout, "8 steps shown");
    assert_eq!(playing.notes_in.len(), 2);
    assert!(playing.steps.expect("steps").now.is_some());
    assert!(words(&p).contains("Held: D4, F4. Plays "), "{}", words(&p));
    let drawn = p.values.generation();
    p.refresh();
    assert_eq!(picture(&p), playing, "nothing new, so nothing moves");
    assert_eq!(p.values.generation(), drawn);
    for key in [62, 65] {
        p.parts.midi.send(MidiEvent::note_off(0, 0, key));
    }
    p.play();
    assert_eq!(picture(&p), rest);
}
