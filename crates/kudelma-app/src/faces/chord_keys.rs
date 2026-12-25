//! Chord's keyboard face: how wide it is, where it starts, and which keys
//! are lit, from the module's read-out and its set values (module-faces.md,
//! The chord keyboard). The width and the first C are the tile's state in
//! the app: they live in the picture the tile shows, are never saved, and
//! start again from the set values on a new sheet.

use crate::chord_words::ROOT_NAMES;
use kudelma_canvas::{ChordKeysPicture, ChordRootMark, FacePicture, FaceValue};
use kudelma_core::{ChordKeysState, Controller, FaceDraw, FaceSpec, MAX_READOUT, ModuleId, Node};

/// The fewest octaves the keyboard shows.
const FEWEST_OCTAVES: u8 = 2;
/// The most octaves the keyboard shows.
const MOST_OCTAVES: u8 = 6;
/// Keys in an octave.
const OCTAVE: i32 = 12;
/// Where the keyboard starts before any note has left it: C3, an octave
/// under middle C, in semitones from middle C.
const START: i32 = -OCTAVE;

/// The nearest key of a pitch, in semitones from middle C: a pitch is
/// cents over 12,000, so a semitone is 1/120.
pub(crate) fn key_of(pitch: f32) -> i32 {
    (f64::from(pitch) * 120.0).round() as i32
}

/// W, the octaves a chord spanning `span` semitones needs: the smallest
/// whole number from 2 with 12 × W ≥ span + 11, at most 6.
pub(crate) fn octaves_for(span: i32) -> u8 {
    let mut octaves = FEWEST_OCTAVES;
    while octaves < MOST_OCTAVES && OCTAVE * i32::from(octaves) < span + 11 {
        octaves += 1;
    }
    octaves
}

/// The lowest and highest key of `state`'s notes, or `None` for no notes.
fn keys(state: &ChordKeysState) -> Option<(i32, i32)> {
    let notes = &state.pitches[..state.notes.min(state.pitches.len())];
    let low = notes.iter().map(|&p| key_of(p)).min()?;
    let high = notes.iter().map(|&p| key_of(p)).max()?;
    Some((low, high))
}

/// The span of `state`'s notes in semitones, 0 for none.
pub(crate) fn span(state: &ChordKeysState) -> i32 {
    keys(state).map_or(0, |(low, high)| high - low)
}

/// The C at or under `key`.
fn c_under(key: i32) -> i32 {
    key.div_euclid(OCTAVE) * OCTAVE
}

/// The first C of a keyboard `octaves` wide that started at `first`, once
/// `state` is drawn. The keyboard ends on a C, so its keys run from
/// `first` to `first + 12 × octaves`, both drawn. It stays while every
/// note and R are on it. Otherwise it moves, by whole octaves, to the C at
/// or under the lowest of the notes and R, if every note then fits, and
/// else to the C at or under the lowest note, so the notes always come
/// before R.
pub(crate) fn first_c(first: i32, octaves: u8, state: &ChordKeysState) -> i32 {
    let Some((low, high)) = keys(state) else {
        return first;
    };
    let root = key_of(state.root);
    let last = |first: i32| first + OCTAVE * i32::from(octaves);
    let holds = |first: i32, key: i32| (first..=last(first)).contains(&key);
    if holds(first, low) && holds(first, high) && holds(first, root) {
        return first;
    }
    let with_root = c_under(low.min(root));
    if high <= last(with_root) {
        with_root
    } else {
        c_under(low)
    }
}

/// The width now: from the set values' span alone, or, while a modulation
/// stands on a parameter that widens it, the widest of that, the width the
/// tile showed before, and the width the chord playing now needs. So the
/// keyboard may widen while a modulation stands but never narrows, and
/// follows the set values again once none does.
pub(crate) fn octaves_now(set: &ChordKeysState, now: &ChordKeysState, shown: Option<u8>, modulated: bool) -> u8 {
    let set = octaves_for(span(set));
    if !modulated {
        return set;
    }
    set.max(shown.unwrap_or(set)).max(octaves_for(span(now)))
}

/// The picture of `state` on a keyboard `octaves` wide from `first`, its
/// closing C included. R stands over the root's key, or at the end it is
/// past, with an arrow; a picture with no chord has no R.
pub(crate) fn picture(state: &ChordKeysState, octaves: u8, first: i32) -> ChordKeysPicture {
    let count = kudelma_canvas::chord_keys_count(octaves) as i32;
    let on_face = |pitch: f32| {
        let key = key_of(pitch) - first;
        (0..count).contains(&key).then_some(key as usize)
    };
    let notes = &state.pitches[..state.notes.min(state.pitches.len())];
    let root = (!notes.is_empty()).then(|| match key_of(state.root) - first {
        key if key < 0 => ChordRootMark::Below,
        key if key >= count => ChordRootMark::Above,
        key => ChordRootMark::On(key as usize),
    });
    ChordKeysPicture {
        octaves,
        first,
        lit: notes.iter().filter_map(|&p| on_face(p)).collect(),
        root,
        c_names: kudelma_canvas::chord_keys_c_names(first, octaves),
    }
}

/// The chord module `id`'s face reads now, or no chord when the module has
/// no read-out yet.
pub(crate) fn state_now(controller: &Controller, id: ModuleId, face: &FaceSpec) -> ChordKeysState {
    let FaceDraw::ChordKeys { words, chord, .. } = face.draws else {
        return ChordKeysState::default();
    };
    let mut read = vec![0; words.min(MAX_READOUT)];
    controller.readout(id, &mut read);
    chord(&read)
}

/// The chord `node`'s set values make, with no cable and no modulation.
pub(crate) fn set_state(face: &FaceSpec, node: &Node) -> ChordKeysState {
    match face.draws {
        FaceDraw::ChordKeys { set, .. } => set(&node.params),
        _ => ChordKeysState::default(),
    }
}

/// True while a modulation stands on a parameter that widens the keyboard.
pub(crate) fn widening(controller: &Controller, id: ModuleId, face: &FaceSpec, node: &Node) -> bool {
    let FaceDraw::ChordKeys { widens, .. } = face.draws else {
        return false;
    };
    widens
        .iter()
        .filter_map(|name| node.descriptor.param_index(name))
        .any(|index| controller.modulated(id, index).is_some())
}

/// The width and first C the tile showed before, if it showed a keyboard.
pub(crate) fn shown(value: Option<&FaceValue>) -> Option<(u8, i32)> {
    match &value?.picture {
        FacePicture::ChordKeys(picture) => Some((picture.octaves, picture.first)),
        _ => None,
    }
}

/// The face of the running module `id` now, on a tile that showed `shown`
/// (its width and first C) before, or `None` for a tile that showed none.
pub(crate) fn now_value(
    controller: &Controller,
    (id, node, face): (ModuleId, &Node, &FaceSpec),
    shown: Option<(u8, i32)>,
) -> FaceValue {
    let set = set_state(face, node);
    // A chord has three notes or more, so a read-out with none is one the
    // module has not written yet: the set chord is the one it will play.
    let now = Some(state_now(controller, id, face))
        .filter(|now| now.notes > 0)
        .unwrap_or(set);
    let modulated = widening(controller, id, face, node);
    let octaves = octaves_now(&set, &now, shown.map(|(octaves, _)| octaves), modulated);
    let first = first_c(shown.map_or(START, |(_, first)| first), octaves, &now);
    let name = crate::faces::name(node.descriptor, face, &node.params);
    let cabled = match face.draws {
        FaceDraw::ChordKeys { root, .. } => crate::faces::is_fed(controller.graph(), id, node.descriptor, root),
        _ => false,
    };
    let words = chord_line(face, node, cabled.then_some(now.root));
    value(name, words, &now, octaves, first)
}

/// The face with no running module: the set values' chord, from C3, as a
/// module sheet draws it.
pub(crate) fn set_value(face: &FaceSpec, node: &Node) -> FaceValue {
    let set = set_state(face, node);
    let octaves = octaves_for(span(&set));
    let name = crate::faces::name(node.descriptor, face, &node.params);
    let words = chord_line(face, node, None);
    value(name, words, &set, octaves, first_c(START, octaves, &set))
}

/// A cabled root's words: its nearest 12-note name, with its cents when it
/// is off by more than 1, "D +14¢".
pub(crate) fn cabled_root(pitch: f32) -> String {
    let key = key_of(pitch);
    let name = ROOT_NAMES[key.rem_euclid(OCTAVE) as usize];
    let cents = (f64::from(pitch) * 12_000.0 - f64::from(key) * 100.0).round() as i32;
    if cents.abs() > 1 {
        // A true minus, U+2212, as every shown negative.
        let sign = if cents < 0 { '\u{2212}' } else { '+' };
        format!("{name} {sign}{}¢", cents.abs())
    } else {
        name.to_string()
    }
}

/// The chord in the Chord Sequencer's words, by the code its lists use:
/// "A minor, first inversion, drop 2". With `cabled` the root's pitch from
/// a cable, whose name takes the place of the Note setting's.
pub(crate) fn chord_line(face: &FaceSpec, node: &Node, cabled: Option<f32>) -> String {
    use crate::chord_words::{Form, chord_words, root_word};
    let FaceDraw::ChordKeys { named, .. } = face.draws else {
        return String::new();
    };
    let (chord, drop) = named(&node.params);
    let mut words = chord_words(&chord, Form::Written);
    if let Some(pitch) = cabled {
        let set = root_word(chord.root, Form::Written).unwrap_or_default();
        if let Some(rest) = words.strip_prefix(set.as_str()) {
            words = format!("{}{rest}", cabled_root(pitch));
        }
    }
    if !drop.is_empty() {
        words.push_str(", ");
        words.push_str(drop);
    }
    words
}

/// The face's value for `state`: its picture, and its line, "Chord
/// keyboard C major, root position: C4, E4, G4.", keyed by what it shows.
/// A note past the keys lights none, and the line says so.
pub(crate) fn value(name: String, words: String, state: &ChordKeysState, octaves: u8, first: i32) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let picture = picture(state, octaves, first);
    let notes = &state.pitches[..state.notes.min(state.pitches.len())];
    let names: Vec<String> = notes
        .iter()
        // In the Note Monitor's form, with a true minus under C0, but with
        // the chord words' spelling, so "Eb major" plays Eb4, not D#4.
        .map(|&p| kudelma_core::note_text_in(p, &ROOT_NAMES))
        .collect();
    let mut readout = if names.is_empty() {
        format!("{words}: no notes")
    } else {
        format!("{words}: {}", names.join(", "))
    };
    let off = notes.len().saturating_sub(picture.lit.len());
    if off > 0 {
        let noun = if off == 1 { "note" } else { "notes" };
        readout.push_str(&format!(", {off} {noun} off the keys"));
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    readout.hash(&mut hasher);
    picture.hash(&mut hasher);
    let parts = vec![name, format!("{readout}.")];
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        picture: FacePicture::ChordKeys(picture),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
