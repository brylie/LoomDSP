use super::*;
use kudelma_core::{Lane, NoteName};

/// A chord on root `root` with no voicing of its own.
fn chord(root: ChordRoot, shape: ChordShape) -> Chord {
    Chord {
        root,
        shape,
        inversion: None,
        octave_spread: None,
    }
}

/// The note `name`, as a root.
fn named(name: &str) -> ChordRoot {
    ChordRoot::Name(NoteName::parse(name).unwrap())
}

/// A chord with the inversion `inversion`.
fn inverted(mut chord: Chord, inversion: Option<u8>) -> Chord {
    chord.inversion = inversion;
    chord
}

/// A cell reads as the three lists show it, as the spec's examples do: a
/// name reads with its shape as one name, a degree is a list, and the
/// inversion always follows (p2-modules.md, The chord picker).
#[test]
fn a_cell_reads_as_its_three_lists() {
    let written = |chord: Chord| chord_words(&chord, Form::Written);
    assert_eq!(
        written(inverted(chord(named("A"), ChordShape::Minor), Some(1))),
        "A minor, first inversion"
    );
    assert_eq!(
        written(chord(named("C"), ChordShape::Seventh)),
        "C dominant 7, module setting"
    );
    assert_eq!(
        written(inverted(chord(ChordRoot::Degree(4), ChordShape::Scale3), Some(0))),
        "scale step 4, scale triad, root position"
    );
    assert_eq!(
        written(chord(named("D"), ChordShape::Scale7)),
        "D scale seventh, module setting"
    );
    assert_eq!(
        written(chord(named("F#"), ChordShape::Min7b5)),
        "F# minor 7 flat 5, module setting"
    );
    assert_eq!(entry_words(&ChordEntry::Rest, Form::Written), "Rest");
}

/// The spread comes last, and only when it is above 0.
#[test]
fn the_spread_comes_last() {
    let mut voiced = inverted(chord(named("A"), ChordShape::Minor), Some(1));
    voiced.octave_spread = Some(2);
    assert_eq!(
        chord_words(&voiced, Form::Written),
        "A minor, first inversion, spread 2 octaves"
    );
    voiced.octave_spread = Some(1);
    assert_eq!(
        chord_words(&voiced, Form::Written),
        "A minor, first inversion, spread 1 octave"
    );
    voiced.octave_spread = Some(0);
    assert_eq!(chord_words(&voiced, Form::Written), "A minor, first inversion");
}

/// A screen reader hears a sign as a word, "sus2" as "suspended 2", "6" as
/// "major 6", and "rest"; the rest is said as it is written.
#[test]
fn the_spoken_forms_differ_where_the_table_says() {
    let spoken = |chord: Chord| chord_words(&chord, Form::Spoken);
    assert_eq!(
        spoken(chord(named("Bb"), ChordShape::Seventh)),
        "B flat dominant 7, module setting"
    );
    assert_eq!(
        spoken(inverted(chord(named("F#"), ChordShape::Minor), Some(0))),
        "F sharp minor, root position"
    );
    assert_eq!(
        spoken(chord(named("C"), ChordShape::Sus2)),
        "C suspended 2, module setting"
    );
    assert_eq!(
        spoken(chord(named("C"), ChordShape::Sus4)),
        "C suspended 4, module setting"
    );
    assert_eq!(
        spoken(chord(named("C"), ChordShape::Sixth)),
        "C major 6, module setting"
    );
    assert_eq!(
        chord_words(&chord(named("C"), ChordShape::Sixth), Form::Written),
        "C 6, module setting"
    );
    assert_eq!(entry_words(&ChordEntry::Rest, Form::Spoken), "rest");
}

/// A name this build does not know says so, and a cell that holds one says
/// what plays, as it plays as a Continue step.
#[test]
fn an_unknown_chord_says_so() {
    let unknown = ChordEntry::Chord(chord(named("C"), ChordShape::Unknown(0)));
    let a_minor = ChordEntry::Chord(chord(named("A"), ChordShape::Minor));
    let lane = |steps: Vec<Option<ChordEntry>>| Pattern::new(vec![Lane::Chords(steps)], vec!["x".into()]).0;
    let after = lane(vec![Some(a_minor), Some(unknown)]);
    assert_eq!(
        cell_words(&after, 0, 1, 2, Form::Written),
        "unknown chord, continues A minor"
    );
    let alone = lane(vec![Some(unknown), None]);
    assert_eq!(
        cell_words(&alone, 0, 0, 2, Form::Spoken),
        "unknown chord, plays nothing"
    );
    assert_eq!(
        cell_words(&alone, 0, 1, 2, Form::Written),
        "plays nothing, no chord before it",
        "an unknown chord is passed over"
    );
    let rested = lane(vec![Some(ChordEntry::Rest), Some(unknown)]);
    assert_eq!(
        cell_words(&rested, 0, 1, 2, Form::Written),
        "unknown chord, plays nothing"
    );
    for form in [Form::Written, Form::Spoken] {
        assert_eq!(
            chord_words(&chord(ChordRoot::Unknown(3), ChordShape::Major), form),
            UNKNOWN
        );
        assert_eq!(chord_words(&chord(named("C"), ChordShape::Unknown(1)), form), UNKNOWN);
    }
}

/// The lists offer the table's words, in order.
#[test]
fn the_lists_offer_the_table() {
    let roots = root_choices(7);
    assert_eq!(roots[..2], ["Continue", "Rest"]);
    assert_eq!(roots[2..14], ROOT_NAMES);
    assert_eq!(roots[14], "Scale step 1");
    assert_eq!(roots.last().unwrap(), "Scale step 7");
    assert_eq!(roots.len(), 2 + 12 + 7);
    assert_eq!(root_choices(99).len(), 2 + 12 + 64, "at most 64 scale steps");
    assert_eq!(
        shape_choices().collect::<Vec<_>>(),
        [
            "Major",
            "Minor",
            "Diminished",
            "Augmented",
            "Sus2",
            "Sus4",
            "Dominant 7",
            "Major 7",
            "Minor 7",
            "Diminished 7",
            "Minor 7 flat 5",
            "6",
            "Scale triad",
            "Scale seventh"
        ]
    );
    assert_eq!(
        inversion_choices(ChordShape::Major),
        ["Module setting", "Root position", "First inversion", "Second inversion"]
    );
    assert_eq!(
        inversion_choices(ChordShape::Seventh).last().unwrap(),
        "Third inversion"
    );
    assert_eq!(inversion_choices(ChordShape::Scale7).len(), 5);
    assert_eq!(
        inversion_choices(ChordShape::Unknown(0)),
        ["Module setting", "Root position"]
    );
}

/// For every root kind, shape, and inversion, a cell's written line (the
/// hover text) is the lists' own words joined, and its spoken line (the
/// screen reader) is the table's spoken words joined, so the three agree.
#[test]
fn the_lists_the_hover_text_and_the_reader_agree() {
    let roots = root_choices(64);
    let roots_in_list = |root: ChordRoot| {
        let written = root_word(root, Form::Written).unwrap();
        assert!(
            roots.contains(&written) || roots.contains(&capitalised(&written)),
            "{written} is a Root choice"
        );
        written
    };
    let mut all_roots: Vec<ChordRoot> = ROOT_NAMES.iter().map(|name| named(name)).collect();
    all_roots.extend([ChordRoot::Degree(1), ChordRoot::Degree(4), ChordRoot::Degree(64)]);
    let shapes: Vec<String> = shape_choices().collect();
    for root in all_roots {
        for (shape, word) in SHAPES {
            let inversions = inversion_choices(shape);
            let mut chosen = vec![None];
            chosen.extend((0..inversions.len() - 1).map(|inversion| Some(inversion as u8)));
            for inversion in chosen {
                let cell = inverted(chord(root, shape), inversion);
                let inversion_choice = inversion_word(inversion);
                // Each list shows the table's word in sentence case.
                assert!(inversions.contains(&capitalised(&inversion_choice)));
                assert!(shapes.contains(&capitalised(word.written)));
                // A degree is a list; a name reads with its shape as one name.
                let join = |root: String, shape: &str| match cell.root {
                    ChordRoot::Degree(_) => format!("{root}, {shape}, {inversion_choice}"),
                    _ => format!("{root} {shape}, {inversion_choice}"),
                };
                let written = join(roots_in_list(root), word.written);
                assert_eq!(chord_words(&cell, Form::Written), written);
                let spoken = join(root_word(root, Form::Spoken).unwrap(), word.spoken);
                assert_eq!(chord_words(&cell, Form::Spoken), spoken);
            }
        }
    }
}

/// An empty cell says what it plays by the shared rule: the chord it
/// continues, after a rest, or nothing in a lane with no entry; and steps
/// before the first entry continue the last one, by the wrap.
#[test]
fn an_empty_cell_says_what_it_plays() {
    let a_minor = ChordEntry::Chord(inverted(chord(named("A"), ChordShape::Minor), Some(1)));
    let lane = |steps: Vec<Option<ChordEntry>>| Pattern::new(vec![Lane::Chords(steps)], Vec::new()).0;
    let pattern = lane(vec![None, Some(a_minor), None, Some(ChordEntry::Rest), None]);
    let words = |step: usize, form: Form| cell_words(&pattern, 0, step, 5, form);
    assert_eq!(words(1, Form::Written), "A minor, first inversion");
    assert_eq!(words(2, Form::Written), "continues A minor");
    assert_eq!(words(4, Form::Written), "plays nothing, after a rest");
    assert_eq!(words(0, Form::Written), "plays nothing, after a rest", "the wrap");
    assert_eq!(cell_words(&pattern, 0, 0, 3, Form::Written), "continues A minor");
    let empty = lane(Vec::new());
    assert_eq!(
        cell_words(&empty, 0, 2, 8, Form::Spoken),
        "plays nothing, no chord before it"
    );
    let flat = lane(vec![
        Some(ChordEntry::Chord(chord(named("Bb"), ChordShape::Sus4))),
        None,
    ]);
    assert_eq!(cell_words(&flat, 0, 1, 2, Form::Spoken), "continues B flat suspended 4");
}

/// A smaller shape lowers the inversion, and the pick says to what; the
/// same inversion, or a larger shape, says nothing.
#[test]
fn a_lowered_inversion_is_said() {
    let seventh = inverted(chord(named("G"), ChordShape::Seventh), Some(3));
    let triad = seventh.with_shape(ChordShape::Major);
    assert_eq!(triad.inversion, Some(2));
    assert_eq!(
        lowered(&seventh, &triad).as_deref(),
        Some("Inversion lowered to second inversion")
    );
    let back = triad.with_shape(ChordShape::Seventh);
    assert_eq!(back.inversion, Some(2), "a larger shape does not bring it back");
    assert_eq!(lowered(&triad, &back), None);
    let setting = chord(named("G"), ChordShape::Seventh).with_shape(ChordShape::Major);
    assert_eq!(setting.inversion, None, "module setting stays");
}

/// A cell shows a short symbol in plain letters: the name and the shape's
/// symbol, set apart by a space where the shape starts with a figure, as
/// "C6" would read as a note; a degree's number; and a scale shape's name
/// alone, with the root alone beside it for where the symbol does not fit
/// (p2-modules.md, The chord picker, ruling 10).
#[test]
fn a_cell_shows_a_short_symbol() {
    let symbol = |root, shape| cell_symbol(&chord(root, shape)).unwrap();
    let cases = [
        (named("C"), ChordShape::Major, "C"),
        (named("A"), ChordShape::Minor, "Am"),
        (named("B"), ChordShape::Dim, "Bdim"),
        (named("C"), ChordShape::Aug, "Caug"),
        (named("D"), ChordShape::Sus2, "Dsus2"),
        (named("E"), ChordShape::Sus4, "Esus4"),
        (named("G"), ChordShape::Seventh, "G 7"),
        (named("F"), ChordShape::Maj7, "Fmaj7"),
        (named("A"), ChordShape::Min7, "Am7"),
        (named("B"), ChordShape::Dim7, "Bdim7"),
        (named("B"), ChordShape::Min7b5, "Bm7b5"),
        (named("C"), ChordShape::Sixth, "C 6"),
    ];
    for (root, shape, want) in cases {
        let (shown, alone) = symbol(root, shape);
        assert_eq!(shown, want);
        assert!(shown.starts_with(&alone), "{shown} starts with its root {alone}");
        assert!(shown.is_ascii(), "{shown} is plain letters");
    }
    assert_eq!(symbol(named("Bb"), ChordShape::Minor), ("Bbm".into(), "Bb".into()));
    assert_eq!(symbol(named("D"), ChordShape::Scale7), ("D".into(), "D".into()));
    assert_eq!(
        symbol(ChordRoot::Degree(4), ChordShape::Seventh),
        ("4".into(), "4".into())
    );
    assert_eq!(cell_symbol(&chord(ChordRoot::Unknown(0), ChordShape::Major)), None);
    assert_eq!(cell_symbol(&chord(named("C"), ChordShape::Unknown(0))), None);
}

/// At every zoom that draws cell text the widest roots fit a cell, and
/// every symbol either fits or falls back to its root alone, never cut
/// with "…".
#[test]
fn every_symbol_fits_or_falls_back_to_its_root() {
    let size = kudelma_style::DARK.canvas.text.label;
    // From 100% down to the Full step's edge, the lowest zoom that draws
    // cell text: the mark keeps its width on screen, so the room shrinks.
    for zoom in [1.0, kudelma_style::DARK.detail_zooms().full] {
        let room = kudelma_canvas::chord_text_room(&kudelma_style::DARK, 1.0 / zoom);
        for root in ["Bb", "F#", "64"] {
            assert!(kudelma_canvas::text_width(root, size) <= room, "{root} fits at {zoom}");
        }
        every_symbol_fits_in(room, size);
    }
}

/// On the focused tile, which draws at Full at every zoom, a cell far
/// below the Full step's edge has no room even for a root: it shows no
/// text, rather than text past its room.
#[test]
fn a_cell_with_no_room_for_its_root_shows_nothing() {
    let size = kudelma_style::DARK.canvas.text.label;
    let mark = kudelma_canvas::ChordMark::Chord {
        symbol: "Bbm7b5".into(),
        root: "Bb".into(),
    };
    for zoom in [0.5, 0.25, kudelma_canvas::MIN_ZOOM] {
        let room = kudelma_canvas::chord_text_room(&kudelma_style::DARK, 1.0 / zoom);
        match mark.text(room) {
            Some(shown) => assert!(kudelma_canvas::text_width(shown, size) <= room, "{shown} at {zoom}"),
            None => assert!(kudelma_canvas::text_width("Bb", size) > room, "the root fits at {zoom}"),
        }
    }
    let room = kudelma_canvas::chord_text_room(&kudelma_style::DARK, 1.0 / kudelma_canvas::MIN_ZOOM);
    assert_eq!(mark.text(room), None);
}

/// Every named chord's cell text fits `room` at text size `size`: its
/// symbol, or its root alone.
fn every_symbol_fits_in(room: f32, size: f32) {
    for name in ROOT_NAMES {
        for (shape, _) in SHAPES {
            let (symbol, root) = cell_symbol(&chord(named(name), shape)).unwrap();
            let mark = kudelma_canvas::ChordMark::Chord {
                symbol: symbol.clone(),
                root: root.clone(),
            };
            let shown = mark.text(room).unwrap();
            assert!(shown == symbol || shown == root, "{shown}");
            assert!(kudelma_canvas::text_width(shown, size) <= room, "{shown} fits");
        }
    }
}
