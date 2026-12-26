//! Tests for the part cells: each held note's name in its own cell, spelled
//! as chords are, a released part dark, and each cell held long enough to
//! read (module-faces.md, The part cells).

use super::*;
use kudelma_modules::voice::PARTS;

/// A pitch `semitones` above middle C.
fn semis(semitones: f32) -> f32 {
    semitones / 120.0
}

/// Parts holding `pitches`, Bass first, with `notes` held in all, each a
/// first note.
fn holding(pitches: &[f32], notes: usize) -> PartCells {
    let mut cells = PartCells {
        notes,
        ..PartCells::default()
    };
    for (part, &pitch) in cells.parts.iter_mut().zip(pitches) {
        *part = VoiceCell {
            held: true,
            starts: 1,
            pitch: Some(pitch),
        };
    }
    cells
}

/// Chord Parts' face.
fn face() -> &'static FaceSpec {
    PARTS.face().expect("Chord Parts has a face").1
}

/// Names take a chord's spelling, with no cents, and a low octave takes
/// the true minus sign.
#[test]
fn names_are_spelled_as_chords_are() {
    assert_eq!(cell_name(semis(3.0)), "Eb4");
    assert_eq!(cell_name(semis(8.0)), "Ab4");
    assert_eq!(cell_name(semis(10.0)), "Bb4");
    assert_eq!(cell_name(semis(1.0)), "C#4");
    assert_eq!(cell_name(semis(-50.0)), "Bb\u{2212}1");
    assert_eq!(cell_name(semis(4.12)), "E4", "no cents in a cell");
    assert_eq!(spoken_name(semis(4.12)), "E4 +12¢", "the spoken line says them");
    assert_eq!(spoken_name(semis(4.04)), "E4", "up to 5 cents is the note");
}

/// One held note lights the bottom cell alone, with its name.
#[test]
fn one_note_is_the_bass() {
    let live = live(&Shown::first(holding(&[semis(1.0)], 1)));
    assert_eq!(live.names, [None, None, None, Some("C#4".to_string())], "top first");
}

/// Four notes fill the four cells, Bass at the bottom and Part 4 at the top.
#[test]
fn four_notes_fill_the_cells_from_the_bottom() {
    let chord = [semis(0.0), semis(4.0), semis(7.0), semis(10.0)];
    let live = live(&Shown::first(holding(&chord, 4)));
    let names: Vec<_> = live.names.iter().map(|name| name.as_deref()).collect();
    assert_eq!(names, [Some("Bb4"), Some("G4"), Some("E4"), Some("C4")]);
}

/// Six notes fill the four cells with the lowest four, and the spoken line
/// counts the two not sent.
#[test]
fn six_notes_say_two_more() {
    let chord = [semis(-12.0), semis(-5.0), semis(0.0), semis(4.0)];
    let cells = holding(&chord, 6);
    let names: Vec<_> = live(&Shown::first(cells)).names.into_iter().collect();
    assert_eq!(
        names,
        [
            Some("E4".into()),
            Some("C4".into()),
            Some("G3".into()),
            Some("C3".into())
        ]
    );
    assert_eq!(
        live_words(&PARTS, face(), &cells),
        "Bass C3, Part 2 G3, Part 3 C4, Part 4 E4. 2 more notes not sent."
    );
}

/// The spoken line names each part by its output, and says which have no
/// note.
#[test]
fn the_spoken_line_names_the_parts() {
    let cells = holding(&[semis(0.0), semis(4.0), semis(7.0)], 3);
    assert_eq!(
        live_words(&PARTS, face(), &cells),
        "Bass C4, Part 2 E4, Part 3 G4, Part 4 no note."
    );
    let one = holding(&[semis(0.0)], 7 - 2);
    assert!(live_words(&PARTS, face(), &one).ends_with(" 1 more note not sent."));
}

/// A released part's cell goes dark, though the part keeps its pitch.
#[test]
fn a_released_part_goes_dark() {
    let start = Instant::now();
    let mut shown = Shown::first(holding(&[semis(0.0), semis(7.0)], 2));
    let mut released = holding(&[semis(0.0), semis(7.0)], 1);
    released.parts[1].held = false;
    shown.step(released, start + LEAST_HOLD, LEAST_HOLD, false);
    assert_eq!(live(&shown).names[2], None, "Part 2 is dark");
    assert_eq!(live(&shown).names[3].as_deref(), Some("C4"), "the bass stays");
}

/// A cell keeps a new state for at least the hold, then takes the newest:
/// at once when the light thread says nothing more moved.
#[test]
fn a_cell_holds_at_least_100_ms() {
    let start = Instant::now();
    let mut shown = Shown::first(PartCells::default());
    shown.step(holding(&[semis(0.0)], 1), start, LEAST_HOLD, false);
    assert_eq!(live(&shown).names[3].as_deref(), Some("C4"), "the note shows at once");
    let gone = PartCells {
        parts: [VoiceCell {
            held: false,
            starts: 1,
            pitch: Some(semis(0.0)),
        }; MAX_PARTS],
        notes: 0,
    };
    shown.step(gone, start + Duration::from_millis(50), LEAST_HOLD, false);
    assert_eq!(live(&shown).names[3].as_deref(), Some("C4"), "held at 50 ms");
    shown.step(gone, start + Duration::from_millis(100), LEAST_HOLD, false);
    assert_eq!(live(&shown).names[3], None, "dark at 100 ms");
    // A settled wake shows the newest state whatever the clock says.
    shown.step(
        holding(&[semis(2.0)], 1),
        start + Duration::from_millis(110),
        LEAST_HOLD,
        false,
    );
    shown.step(gone, start + Duration::from_millis(120), LEAST_HOLD, true);
    assert_eq!(live(&shown).names[3], None, "a settled wake takes the newest");
}

/// With reduced motion a cell holds 250 ms.
#[test]
fn a_cell_holds_250_ms_with_reduced_motion() {
    let start = Instant::now();
    let step = crate::motion::STEP;
    assert_eq!(step, Duration::from_millis(250));
    let mut shown = Shown::first(PartCells::default());
    shown.step(holding(&[semis(0.0)], 1), start, step, false);
    shown.step(
        holding(&[semis(2.0)], 1),
        start + Duration::from_millis(200),
        step,
        false,
    );
    assert_eq!(live(&shown).names[3].as_deref(), Some("C4"), "held at 200 ms");
    shown.step(holding(&[semis(2.0)], 1), start + step, step, false);
    assert_eq!(live(&shown).names[3].as_deref(), Some("D4"), "the newest at 250 ms");
}

/// A note that starts and ends between two reads still shows, held, until
/// the hold has passed.
#[test]
fn a_short_note_still_shows() {
    let start = Instant::now();
    let mut shown = Shown::first(PartCells::default());
    let short = PartCells {
        parts: [VoiceCell {
            held: false,
            starts: 1,
            pitch: Some(semis(9.0)),
        }; MAX_PARTS],
        notes: 0,
    };
    shown.step(short, start, LEAST_HOLD, false);
    assert_eq!(live(&shown).names[3].as_deref(), Some("A4"), "seen though let go");
    shown.step(short, start + LEAST_HOLD, LEAST_HOLD, false);
    assert_eq!(live(&shown).names[3], None, "then dark");
}
