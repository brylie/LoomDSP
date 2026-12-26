use super::*;

/// A slot with a lane of each kind.
const SPEC: PatternSpec = PatternSpec {
    lanes: &[LaneKind::Gates, LaneKind::Values, LaneKind::Both, LaneKind::Chords],
    steps: 16,
    attributes: true,
};

/// A step that is on, with a value.
const SET: Step = Step {
    on: true,
    value: 0.5,
    ..Step::DEFAULT
};

/// C major, as a chord.
fn c_major_chord() -> Chord {
    Chord {
        root: ChordRoot::Name(NoteName::parse("C").unwrap()),
        shape: ChordShape::Major,
        inversion: None,
        octave_spread: None,
    }
}

/// C major, as a lane's entry.
fn c_major() -> ChordEntry {
    ChordEntry::Chord(c_major_chord())
}

/// The pattern of `lanes`, with nothing cut.
fn pattern(lanes: Vec<Lane>) -> Pattern {
    let (pattern, cut) = Pattern::new(lanes, Vec::new());
    assert!(cut.is_nothing(), "{cut}");
    pattern
}

/// What is not set is at its default, anywhere, and setting a step back to its
/// default gives the same value as never setting it.
#[test]
fn steps_not_set_are_at_their_default() {
    let empty = Pattern::empty();
    assert_eq!(empty.step(7, 63), Step::DEFAULT);
    assert_eq!(empty.chord(7, 63), None);
    let set = empty.with_step(2, 5, SET).unwrap();
    assert_eq!(set.step(2, 5), SET);
    assert_eq!(set.step(2, 4), Step::DEFAULT);
    assert_eq!(set.lanes().len(), 3);
    assert_eq!(set.with_step(2, 5, Step::DEFAULT).unwrap(), empty);
    let chords = empty.with_chord(3, 2, Some(c_major())).unwrap();
    assert_eq!(chords.chord(3, 2), Some(c_major()));
    assert_eq!(chords.step(3, 2), Step::DEFAULT);
    assert_eq!(chords.with_chord(3, 2, None).unwrap(), empty);
    assert_eq!(
        pattern(vec![Lane::Chords(vec![None; 3]), Lane::Steps(vec![Step::DEFAULT; 9])]),
        empty
    );
}

/// A step outside the pattern, or of the lane's other variant, is refused.
#[test]
fn a_step_that_is_not_there_is_refused() {
    let empty = Pattern::empty();
    assert_eq!(empty.with_step(8, 0, SET), None);
    assert_eq!(empty.with_step(0, 64, SET), None);
    assert_eq!(empty.with_chord(0, 64, Some(c_major())), None);
    let steps = empty.with_step(0, 0, SET).unwrap();
    assert_eq!(steps.with_chord(0, 1, Some(c_major())), None);
    let chords = empty.with_chord(0, 0, Some(c_major())).unwrap();
    assert_eq!(chords.with_step(0, 1, SET), None);
}

/// Many steps of one lane change in one copy, each limited, and a later change
/// of one step wins. One step that is not there refuses them all.
#[test]
fn many_steps_change_at_once() {
    let empty = Pattern::empty();
    let wild = Step { value: 2.0, ..SET };
    let changed = empty
        .with_steps(1, &[(3, SET), (0, wild), (3, Step::DEFAULT), (5, SET)])
        .unwrap();
    let one_by_one = empty.with_step(1, 0, Step { value: 1.0, ..SET }).unwrap();
    let one_by_one = one_by_one.with_step(1, 5, SET).unwrap();
    assert_eq!(changed, one_by_one);
    assert_eq!(changed.step(1, 3), Step::DEFAULT);
    assert_eq!(empty.with_steps(1, &[(3, SET), (64, SET)]), None);
    assert_eq!(empty.with_steps(8, &[(0, SET)]), None);
    let chords = empty.with_chord(0, 0, Some(c_major())).unwrap();
    assert_eq!(chords.with_steps(0, &[(1, SET), (2, SET)]), None);
    assert_eq!(empty.with_steps(2, &[]), Some(empty.clone()));
}

/// Lanes and steps past the most a pattern has are left out and counted, when
/// they hold anything, and numbers are limited.
#[test]
fn a_pattern_is_cut() {
    let wild = Step {
        value: f32::NAN,
        chance: -1.0,
        repeat: 9,
        ..SET
    };
    let mut steps = vec![Step::DEFAULT; 70];
    steps[0] = wild;
    steps[66] = SET;
    let mut lanes = vec![Lane::EMPTY; 10];
    lanes[0] = Lane::Steps(steps);
    lanes[9] = Lane::Chords(vec![Some(c_major())]);
    // These hold nothing, so nothing is lost with them.
    lanes.extend([Lane::Steps(vec![Step::DEFAULT; 2]), Lane::Chords(vec![None])]);
    let (cut_to, cut) = Pattern::new(lanes, Vec::new());
    assert_eq!((cut.lanes, cut.steps, cut.limited), (1, 1, 3));
    let expected = Step {
        value: 0.0,
        chance: 0.0,
        repeat: 4,
        ..SET
    };
    assert_eq!(cut_to.step(0, 0), expected);
    assert_eq!(cut_to.lanes(), [Lane::Steps(vec![expected])]);
    // An edit is limited too.
    assert_eq!(Pattern::empty().with_step(0, 0, wild).unwrap().step(0, 0), expected);
}

/// A slot keeps what it has a place for. A pattern that was fitted fits.
#[test]
fn a_pattern_is_fitted_to_its_slot() {
    let full = pattern(vec![
        Lane::Steps(vec![SET; 17]),
        Lane::Steps(vec![SET]),
        Lane::Steps(vec![SET]),
        Lane::Chords(vec![Some(c_major()); 18]),
        Lane::Steps(vec![SET]),
    ]);
    assert!(full.has_lanes_of(&SPEC));
    let (fitted, cut) = full.fitted(&SPEC).unwrap();
    // One step and two chords past the end. The 16 steps of the gate lane lost
    // their values, and one of the value lane its gate.
    assert_eq!((cut.lanes, cut.steps, cut.changed, cut.limited), (1, 1 + 2, 16 + 1, 0));
    assert_eq!(fitted.step(0, 15), Step { value: 0.0, ..SET });
    assert_eq!(fitted.step(1, 0), Step { on: false, ..SET });
    assert_eq!(fitted.step(2, 0), SET);
    assert_eq!(fitted.lanes().len(), 4);
    assert_eq!(fitted.fitted(&SPEC), None);
    // A slot with no attributes.
    let plain = PatternSpec {
        attributes: false,
        ..SPEC
    };
    let accented = pattern(vec![Lane::Steps(vec![Step {
        on: true,
        accent: true,
        repeat: 2,
        ..Step::DEFAULT
    }])]);
    assert_eq!(accented.fitted(&SPEC), None);
    let (fitted, cut) = accented.fitted(&plain).unwrap();
    assert_eq!(fitted.step(0, 0), Step { value: 0.0, ..SET });
    assert_eq!((cut.steps, cut.changed), (0, 1));
    // A step that keeps nothing is left out.
    let gate = Step {
        on: true,
        ..Step::DEFAULT
    };
    let gates = pattern(vec![Lane::EMPTY, Lane::Steps(vec![gate, SET])]);
    let (_, cut) = gates.fitted(&SPEC).unwrap();
    assert_eq!((cut.steps, cut.changed), (1, 1));
}

/// A lane of the other variant is told apart. An empty lane fits both.
#[test]
fn lanes_of_the_other_variant_are_told_apart() {
    let chords = Pattern::empty().with_chord(0, 0, Some(c_major())).unwrap();
    assert!(!chords.has_lanes_of(&SPEC));
    let steps = Pattern::empty().with_step(3, 0, SET).unwrap();
    assert!(!steps.has_lanes_of(&SPEC));
    assert!(Pattern::empty().has_lanes_of(&SPEC));
    let past = Pattern::empty().with_chord(5, 0, Some(c_major())).unwrap();
    assert!(past.has_lanes_of(&SPEC), "a lane the slot does not have is left out");
}

/// Names this build does not know stay with their chords, each once, and go
/// when no chord holds them.
#[test]
fn unknown_names_stay_with_their_chords() {
    let chord = |root, shape| Chord {
        root: ChordRoot::Unknown(root),
        shape: ChordShape::Unknown(shape),
        ..c_major_chord()
    };
    let names = ["unused", "H", "power"].map(String::from).to_vec();
    let (pattern, _) = Pattern::new(
        vec![Lane::Chords(vec![Some(chord(1, 2).into()), Some(chord(2, 2).into())])],
        names,
    );
    let held = |pattern: &Pattern, step| {
        let chord = pattern.chord(0, step).and_then(ChordEntry::chord).unwrap();
        let (ChordRoot::Unknown(root), ChordShape::Unknown(shape)) = (chord.root, chord.shape) else {
            panic!("{chord:?}");
        };
        (pattern.name(root).to_string(), pattern.name(shape).to_string())
    };
    assert_eq!(held(&pattern, 0), ("H".into(), "power".into()));
    assert_eq!(held(&pattern, 1), ("power".into(), "power".into()));
    assert_eq!(pattern.names.len(), 2);
    let less = pattern.with_chord(0, 0, None).unwrap();
    assert_eq!(held(&less, 1), ("power".into(), "power".into()));
    assert_eq!(less.names, ["power"]);
    assert_eq!(less.name(7), "", "a number no name has");
}

/// A Rest is an entry of its own, apart from an empty step: it is kept, and
/// a lane of only empty steps after it is trimmed.
#[test]
fn a_rest_is_kept_apart_from_an_empty_step() {
    let rest = Pattern::empty().with_chord(0, 2, Some(ChordEntry::Rest)).unwrap();
    assert_eq!(rest.chord(0, 2), Some(ChordEntry::Rest));
    assert_eq!(rest.chord(0, 1), None, "an empty step before it");
    assert_eq!(rest.chord(0, 3), None, "an empty step after it");
    assert_eq!(rest.lanes(), [Lane::Chords(vec![None, None, Some(ChordEntry::Rest)])]);
    let cleared = rest.with_chord(0, 2, None).unwrap();
    assert_eq!(cleared, Pattern::empty(), "clearing the Rest leaves nothing");
    assert!(!ChordEntry::Rest.is_unknown());
    assert!(!c_major().is_unknown());
}

/// A default lists the steps that are on.
#[test]
fn a_default_lists_its_gates() {
    let scale = Pattern::gates(&[&[0, 2], &[], &[1]]);
    assert!(scale.step(0, 0).on && !scale.step(0, 1).on && scale.step(0, 2).on);
    assert!(scale.step(2, 1).on);
    assert_eq!(scale.lanes()[1], Lane::EMPTY);
}

/// The chord `root` `shape`, as a lane's entry.
fn named(root: &str, shape: &str) -> ChordEntry {
    ChordEntry::Chord(Chord {
        root: ChordRoot::Name(NoteName::parse(root).unwrap()),
        shape: ChordShape::parse(shape).unwrap(),
        inversion: None,
        octave_spread: None,
    })
}

/// A pattern of one chord lane of these steps.
fn chord_lane(steps: &[Option<ChordEntry>]) -> Pattern {
    Pattern::new(vec![Lane::Chords(steps.to_vec())], vec!["future".to_string()]).0
}

/// A step plays its own entry, or the last one at or before it, wrapping
/// round the lane's steps; a chord this build does not know is passed over,
/// an entry past the lane's steps is not in the lane, and a lane with no
/// entry plays nothing.
#[test]
fn a_step_plays_the_entry_at_or_before_it() {
    let f = named("F", "major");
    let g = named("G", "major");
    let unknown = ChordEntry::Chord(Chord {
        shape: ChordShape::Unknown(0),
        ..f.chord().unwrap()
    });
    let lane = chord_lane(&[None, Some(f), Some(unknown), Some(g), None, Some(ChordEntry::Rest)]);
    assert_eq!(lane.chord_entry_at(0, 0, 4), Some(g), "step 0 wraps round to step 3");
    assert_eq!(lane.chord_entry_at(0, 1, 4), Some(f));
    assert_eq!(lane.chord_entry_at(0, 2, 4), Some(f), "the unknown chord continues F");
    assert_eq!(lane.chord_entry_at(0, 4, 6), Some(g));
    assert_eq!(
        lane.chord_entry_at(0, 0, 6),
        Some(ChordEntry::Rest),
        "a Rest is an entry"
    );
    assert_eq!(
        lane.chord_entry_at(0, 9, 4),
        Some(g),
        "a step past the lane is its last"
    );
    assert_eq!(lane.chord_entry_at(0, 0, 1), None, "step 1 alone is empty");
    assert_eq!(chord_lane(&[]).chord_entry_at(0, 0, 64), None);
    assert_eq!(
        lane.chord_entry_at(0, 3, 0),
        lane.chord_entry_at(0, 0, 1),
        "0 steps is 1"
    );
    assert_eq!(
        lane.chord_entry_at(0, 70, 99),
        Some(ChordEntry::Rest),
        "at most 64 steps"
    );
    assert_eq!(lane.chord_entry_at(1, 0, 4), None, "no such lane");
}

/// A chord step taken out moves every later entry one step up. Past the
/// entries nothing changes, and a lane of gates has no chord step.
#[test]
fn a_chord_step_taken_out_moves_the_later_ones_up() {
    let c = Some(c_major());
    let row = |entries: Vec<Option<ChordEntry>>| pattern(vec![Lane::Chords(entries)]);
    let held = row(vec![c, None, Some(ChordEntry::Rest), c]);
    let out = held.without_chord_step(0, 1).unwrap();
    assert_eq!(out, row(vec![c, Some(ChordEntry::Rest), c]));
    assert_eq!(held.without_chord_step(0, 9), Some(held.clone()));
    let gates = pattern(vec![Lane::Steps(vec![Step {
        on: true,
        ..Step::DEFAULT
    }])]);
    assert_eq!(gates.without_chord_step(0, 0), None);
}
