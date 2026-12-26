//! Tests for the note picture as the scene fills it: its live line under an
//! assignment, the tempo, and the patch's scale (module-faces.md, The note
//! picture).

use super::Preview;
use crate::scene::{LiveScope, update_tempo_faces};
use kudelma_canvas::{FacePicture, NotesPicture};
use kudelma_core::{Tempo, param};
use kudelma_modules::note::{HOLD, STRUM};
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
