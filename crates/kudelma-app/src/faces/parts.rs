//! The part cells' picture, live marks, and words, from Chord Parts'
//! read-out (module-faces.md, The part cells; telemetry.md, Module
//! read-outs).

use kudelma_canvas::{FacePicture, FaceValue, MAX_PART_CELLS, PartsLive, PartsPicture};
use kudelma_core::{
    CHORD_NAMES, Controller, FaceDraw, FaceSpec, MAX_PARTS, MAX_READOUT, ModuleDescriptor, ModuleId, PartCells,
    VoiceCell,
};
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

/// The least time a cell shows one state, with motion: a chord changed
/// faster than this still reads (module-faces.md, The part cells, Motion).
/// With reduced motion the read-out itself changes at most every
/// [`crate::motion::STEP`], so that is the least time there.
pub(crate) const LEAST_HOLD: Duration = Duration::from_millis(100);

/// The parts module `id`'s face reads now: parts with no note when the
/// module has not run yet.
pub(crate) fn read_now(controller: &Controller, id: ModuleId, face: &FaceSpec) -> PartCells {
    let FaceDraw::Parts(draw) = face.draws else {
        return PartCells::default();
    };
    let mut words = vec![0; draw.words.min(MAX_READOUT)];
    controller.readout(id, &mut words);
    (draw.read)(&words)
}

/// A pitch's name in a cell: its nearest note, spelled as chords are
/// ("Eb4", "Bb−1"), with no cents.
pub(crate) fn cell_name(pitch: f32) -> String {
    let semitones = (f64::from(pitch) * 120.0).round();
    kudelma_core::note_text_in((semitones / 120.0) as f32, &CHORD_NAMES)
}

/// A pitch's name in the spoken line: as in its cell, with the cents when
/// it is more than 5 cents off the note ("E4 +12¢").
fn spoken_name(pitch: f32) -> String {
    let cents = (f64::from(pitch) * 12_000.0).round();
    let nearest = (cents / 100.0).round() * 100.0;
    if (cents - nearest).abs() > 5.0 {
        kudelma_core::note_text_in(pitch, &CHORD_NAMES)
    } else {
        cell_name(pitch)
    }
}

/// The name a part's cell shows: its note's while it holds one, else none.
fn shown_name(cell: &VoiceCell) -> Option<String> {
    cell.pitch.filter(|_| cell.held).map(cell_name)
}

/// What one module's cells show, kept between two wakes of the light
/// thread: each part as its cell shows it, and when that last changed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Shown {
    /// The parts as the cells show them, Bass first, with how many notes
    /// are held in all as last read.
    pub cells: PartCells,
    /// When each part's cell last changed, since the light thread woke it.
    since: [Option<Instant>; MAX_PARTS],
    /// Each part's count of starts as last read, which says whether a new
    /// note came between two reads.
    seen: [u32; MAX_PARTS],
}

impl Shown {
    /// The parts as first read: shown as they are, since nothing says how
    /// long they have been so.
    pub fn first(cells: PartCells) -> Self {
        Self {
            cells,
            since: [None; MAX_PARTS],
            seen: cells.parts.map(|part| part.starts),
        }
    }

    /// Takes the parts as read at `now`. A cell takes its part's newest
    /// state once it has shown its last one for `hold`. A note that started
    /// and ended between two reads shows as held, so it is seen. `settled`
    /// takes the newest state whatever the clock says: nothing changed for
    /// that long, and nothing else would wake the app to show it.
    pub fn step(&mut self, read: PartCells, now: Instant, hold: Duration, settled: bool) {
        self.cells.notes = read.notes;
        for part in 0..MAX_PARTS {
            let new = read.parts[part];
            let short = new.starts != self.seen[part] && !new.held;
            self.seen[part] = new.starts;
            let target = VoiceCell {
                held: new.held || short,
                ..new
            };
            let shown = &mut self.cells.parts[part];
            if shown_name(&target) == shown_name(shown) {
                *shown = target;
                continue;
            }
            let free = settled || self.since[part].is_none_or(|at| now.saturating_duration_since(at) >= hold);
            if free {
                *shown = target;
                self.since[part] = Some(now);
            }
        }
    }
}

/// Where the cells stand: beside the outputs from the top part's pitch,
/// with no readout row, since the words are the screen reader's
/// (module-faces.md, The part cells).
pub(crate) fn archetype(draw: &kudelma_core::PartsDraw) -> kudelma_canvas::Archetype {
    kudelma_canvas::Archetype::Parts {
        first: u8::try_from(draw.first).unwrap_or(u8::MAX),
    }
}

/// The spoken sentences that move with a face of voice cells or of part
/// cells, read now.
pub(crate) fn cell_words(controller: &Controller, id: ModuleId, d: &ModuleDescriptor, face: &FaceSpec) -> String {
    match face.draws {
        FaceDraw::Parts(_) => live_words(d, face, &read_now(controller, id, face)),
        _ => super::voice_cells::live_words(&super::voice_cells::read_now(controller, id, face)),
    }
}

/// The live names of `shown`, top part first, as the cells stand.
pub(crate) fn live(shown: &Shown) -> PartsLive {
    let mut names: [Option<String>; MAX_PART_CELLS] = Default::default();
    for (cell, part) in names.iter_mut().zip(shown.cells.parts.iter().rev()) {
        *cell = shown_name(part);
    }
    PartsLive { names }
}

/// The spoken sentences that move with the notes, Bass first, each part by
/// its pitch output's label: "Bass C4, Part 2 E4, Part 3 G4, Part 4 no
/// note." Notes past the top part are counted: "2 more notes not sent."
pub(crate) fn live_words(d: &ModuleDescriptor, face: &FaceSpec, cells: &PartCells) -> String {
    let FaceDraw::Parts(draw) = face.draws else {
        return String::new();
    };
    let said: Vec<String> = cells
        .parts
        .iter()
        .enumerate()
        .map(|(part, cell)| {
            let output = draw.first + 2 * (MAX_PARTS - 1 - part);
            let label = d.outputs.get(output).map_or("", |port| port.label);
            match cell.pitch.filter(|_| cell.held) {
                Some(pitch) => format!("{label} {}", spoken_name(pitch)),
                None => format!("{label} no note"),
            }
        })
        .collect();
    let mut words = format!("{}.", said.join(", "));
    match cells.more() {
        0 => {}
        1 => words.push_str(" 1 more note not sent."),
        more => words.push_str(&format!(" {more} more notes not sent.")),
    }
    words
}

/// The still picture under the stable name `name`: the empty cells, which
/// never change.
pub(crate) fn value(name: String) -> FaceValue {
    let mut hasher = std::hash::DefaultHasher::new();
    name.hash(&mut hasher);
    FaceValue {
        line: name.clone(),
        key: hasher.finish(),
        parts: vec![name],
        picture: FacePicture::Parts(PartsPicture),
        ..FaceValue::default()
    }
}

/// The part cells' picture, words, and live names, from their module's
/// read-out. The light thread says when to read it, and the parts are kept
/// with when each last changed; before it has, as in a picture drawn with
/// no window, they are read here.
pub(crate) fn fill(
    values: &mut kudelma_canvas::PanelValues,
    controller: &Controller,
    hierarchy: &kudelma_patch::Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &FaceSpec),
    readings: &super::FaceReadings,
) {
    let shown = readings
        .parts
        .get(&id.0)
        .copied()
        .unwrap_or_else(|| Shown::first(read_now(controller, id, face)));
    let name = super::name(node.descriptor, face, &node.params);
    let text = [&live_words(node.descriptor, face, &shown.cells), super::PRESS_S].join(" ");
    let value = kudelma_canvas::WidgetValue {
        face: Some(value(name)),
        ..kudelma_canvas::WidgetValue::default()
    };
    let live = live(&shown);
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_parts_live(tile, index, live.clone());
    }
}

impl crate::App {
    /// Reads the parts of each face of part cells that the light thread
    /// woke, and moves each cell on once it has held long enough
    /// (module-faces.md, The part cells, Motion).
    pub(crate) fn take_parts(&mut self, woken: &[(u32, crate::lights::readouts::Wake)]) {
        use crate::lights::readouts::Wake;
        if woken.is_empty() {
            return;
        }
        let now = self.clock.now();
        let hold = if self.motion_reduced() {
            crate::motion::STEP
        } else {
            LEAST_HOLD
        };
        let controller = &self.session.controller;
        let shown = &mut self.session.part_cells;
        shown.retain(|id, _| controller.graph().node(ModuleId(*id)).is_some());
        for &(module, wake) in woken {
            let id = ModuleId(module);
            let face = controller.graph().node(id).and_then(|node| {
                let mut faces = node.descriptor.panel.widgets.iter().filter_map(|w| w.face_spec());
                faces.find(|face| matches!(face.draws, FaceDraw::Parts(_)))
            });
            let Some(face) = face else {
                continue;
            };
            let cells = read_now(controller, id, face);
            match shown.get_mut(&module).filter(|_| wake != Wake::New) {
                Some(shown) => shown.step(cells, now, hold, wake == Wake::Settled),
                None => {
                    shown.insert(module, Shown::first(cells));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
