//! Writing inline data. The text has one line for each lane of a pattern and for
//! each note, so a changed one is one changed line.

use kudelma_core::{Chord, ChordEntry, ChordRoot, Curve, ImportedTuning, Lane, Note, Notes, Pattern, SlotData, Step};
use std::fmt::Write;

/// What a line inside an entry starts with.
const INDENT: &str = "                ";

/// What the last line of an entry starts with.
const END: &str = "            ";

/// `value` as a patch writes it. Empty for a value that is not written inline.
pub(super) fn text_of(value: &SlotData) -> String {
    match value {
        SlotData::Curve(curve) => curve_text(curve),
        SlotData::Pattern(pattern) => pattern_text(pattern),
        SlotData::Notes(clip) => notes_text(clip),
        SlotData::Tuning(tuning) => tuning_text(tuning),
        SlotData::Text(text) => format!("Text({})", quoted(text)),
        SlotData::Empty | SlotData::Buffer(_) | SlotData::File(_) | SlotData::Builtin(_) | SlotData::Wavetable(_) => {
            String::new()
        }
    }
}

/// Each of `items`, with a comma between.
fn list(items: impl IntoIterator<Item = String>) -> String {
    items.into_iter().collect::<Vec<_>>().join(", ")
}

/// `text` in quotes.
fn quoted(text: &str) -> String {
    ron::to_string(text).unwrap_or_default()
}

/// An imported tuning, on one line: its name, and its pitches as the Scala
/// file wrote them.
fn tuning_text(tuning: &ImportedTuning) -> String {
    let pitches = list(tuning.pitches().iter().map(|pitch| quoted(pitch)));
    format!("Tuning(name: {}, pitches: [{pitches}])", quoted(tuning.name()))
}

/// A curve.
fn curve_text(curve: &Curve) -> String {
    if curve.is_short() {
        return "Curve(points: [])".to_string();
    }
    let points = curve.points().iter();
    let points = list(points.map(|p| format!("({:?}, {:?}, {:?})", p.x, p.y, p.bend)));
    let smooth = curve.points().iter().enumerate().filter(|(_, point)| point.smooth);
    let smooth = match &list(smooth.map(|(point, _)| point.to_string()))[..] {
        "" => String::new(),
        smooth => format!(", smooth: [{smooth}]"),
    };
    let markers = curve.markers().iter();
    let markers = list(markers.map(|(name, point)| format!("{}: {point}", quoted(name))));
    let markers = match &markers[..] {
        "" => String::new(),
        markers => format!(", markers: {{{markers}}}"),
    };
    let pinned = if curve.is_unpinned() { ", pinned: false" } else { "" };
    format!("Curve(points: [{points}]{smooth}{pinned}{markers})")
}

/// A pattern.
fn pattern_text(pattern: &Pattern) -> String {
    let mut text = String::from("Pattern(lanes: [\n");
    for lane in pattern.lanes() {
        let lane = match lane {
            Lane::Steps(steps) => steps_text(steps),
            Lane::Chords(chords) => chords_text(pattern, chords),
        };
        let _ = writeln!(text, "{INDENT}{lane},");
    }
    text + END + "])"
}

/// A clip of notes.
fn notes_text(clip: &Notes) -> String {
    let mut text = String::from("Notes(notes: [\n");
    for note in clip.notes() {
        let _ = write!(
            text,
            "{INDENT}Note(pitch: {:?}, start: {:?}, length: {:?}, velocity: {:?}",
            note.pitch, note.start, note.length, note.velocity
        );
        if note.chance != Note::DEFAULT_CHANCE {
            let _ = write!(text, ", chance: {:?}", note.chance);
        }
        text += "),\n";
    }
    text + END + "])"
}

/// A lane of gates and values: each field that is not at its default.
fn steps_text(steps: &[Step]) -> String {
    let numbers = |set: fn(&Step) -> bool| {
        let set = steps.iter().enumerate().filter(move |(_, step)| set(step));
        list(set.map(|(index, _)| index.to_string()))
    };
    let pairs = |value: fn(&Step) -> Option<String>| {
        let set = steps.iter().enumerate();
        list(set.filter_map(|(index, step)| Some(format!("{index}: {}", value(step)?))))
    };
    let last = steps.iter().rposition(|step| step.value != Step::DEFAULT.value);
    let values = &steps[..last.map_or(0, |last| last + 1)];
    let values = list(values.iter().map(|step| format!("{:?}", step.value)));
    let chance = pairs(|step| (step.chance != Step::DEFAULT.chance).then(|| format!("{:?}", step.chance)));
    let repeat = pairs(|step| (step.repeat != Step::DEFAULT.repeat).then(|| step.repeat.to_string()));
    let fields = [
        ("on", '[', numbers(|step| step.on), ']'),
        ("values", '[', values, ']'),
        ("chance", '{', chance, '}'),
        ("repeat", '{', repeat, '}'),
        ("accent", '[', numbers(|step| step.accent), ']'),
    ];
    let set = fields.into_iter().filter(|(_, _, text, _)| !text.is_empty());
    let fields = list(set.map(|(name, open, text, close)| format!("{name}: {open}{text}{close}")));
    format!("Steps({fields})")
}

/// A lane of chords of `pattern`.
fn chords_text(pattern: &Pattern, chords: &[Option<ChordEntry>]) -> String {
    let entry_text = |entry: ChordEntry| match entry {
        ChordEntry::Chord(chord) => chord_text(pattern, &chord),
        ChordEntry::Rest => "Rest".to_string(),
    };
    let set = chords.iter().enumerate();
    let set = set.filter_map(|(index, entry)| Some(format!("{index}: {}", entry_text((*entry)?))));
    format!("Chords(chords: {{{}}})", list(set))
}

/// A chord of `pattern`.
fn chord_text(pattern: &Pattern, chord: &Chord) -> String {
    let root = match chord.root {
        ChordRoot::Name(name) => format!("Name({})", quoted(&name.to_string())),
        ChordRoot::Degree(degree) => format!("Degree({degree})"),
        ChordRoot::Unknown(number) => format!("Name({})", quoted(pattern.name(number))),
    };
    let shape = match chord.shape {
        kudelma_core::ChordShape::Unknown(number) => pattern.name(number),
        known => known.name().unwrap_or_default(),
    };
    let voicing = [("inversion", chord.inversion), ("octave_spread", chord.octave_spread)];
    let voicing = voicing
        .into_iter()
        .filter_map(|(name, value)| Some(format!(", {name}: {}", value?)));
    format!(
        "Chord(root: {root}, shape: {}{})",
        quoted(shape),
        voicing.collect::<String>()
    )
}
