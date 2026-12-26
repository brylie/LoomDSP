//! The small patches that a module sheet's case joins to its module: the
//! voices it reads, and the scale it follows.

use crate::module_view::{MODULE, sources};
use kudelma_core::ModuleDescriptor;
use kudelma_patch::{Patch, PatchCable};

/// A Scale and Tuning module playing C major, for a case played in it.
const C_MAJOR: &str = r#"Patch(version: 1, metadata: Metadata(name: "C major"), modules: [
    PatchModule(id: 1, kind: "core.pitch.scale@1", data: {
        "scales": Pattern(lanes: [Steps(on: [0, 2, 4, 5, 7, 9, 11])]),
    }),
])"#;

/// Sources of many voices for [`super::cases::Case::voices`]: one slow square
/// wave for each voice, spread over its cycle, so a voice may be held, let
/// go, or not started yet when the run ends. Its first module, MIDI Note,
/// sets the count.
const VOICES: &str = r#"Patch(version: 1, metadata: Metadata(name: "Voices"), modules: [
    PatchModule(id: 200, kind: "core.io.midi-note@1"),
    PatchModule(id: 201, kind: "core.voice.spread@1", params: {"mode": "Series", "amount": 0.9}, ranges: {"amount": (-1.0, 1.0)}),
    PatchModule(id: 202, kind: "core.mod.lfo@1", params: {"rate": 0.245}),
    PatchModule(id: 203, kind: "core.phase.shift@1"),
    PatchModule(id: 204, kind: "core.mod.lfo@1"),
], cables: [
    PatchCable(from: (200, "pitch"), to: (201, "in")),
    PatchCable(from: (201, "out"), to: (203, "offset")),
    PatchCable(from: (202, "phase"), to: (203, "phase")),
    PatchCable(from: (203, "phase"), to: (204, "phase")),
    PatchCable(from: (204, "out"), to: (1, "gate")),
    PatchCable(from: (201, "out"), to: (1, "in")),
])"#;

/// Adds the sources of `count` voices to `patch`, and their cables to
/// `module`. A module that reads no gate takes the voices alone.
pub(super) fn voices(patch: &mut Patch, module: &ModuleDescriptor, count: f32) {
    let extra = Patch::from_ron(VOICES).expect("the voices' sources read");
    for (at, mut source) in extra.modules.into_iter().enumerate() {
        if at == 0 {
            source.params.insert("voices".to_owned(), count.into());
        }
        source.position = Some((sources::FAR, at as f32 * sources::APART));
        patch.modules.push(source);
    }
    let takes = |cable: &PatchCable| cable.to.0 != MODULE || module.inputs.iter().any(|port| port.name == cable.to.1);
    patch.cables.extend(extra.cables.into_iter().filter(takes));
}

/// A Chord of the shape named in place of `SHAPE`, its gate held high, into
/// the pictured module's pitch and gate: Chord Parts' chords.
const CHORD: &str = r#"Patch(version: 1, metadata: Metadata(name: "Chord"), modules: [
    PatchModule(id: 210, kind: "core.math.constant@1", params: {"value": 1.0}),
    PatchModule(id: 211, kind: "core.pitch.chord@1", params: {"shape": "SHAPE"}),
], cables: [
    PatchCable(from: (210, "out"), to: (211, "gate")),
    PatchCable(from: (211, "pitch"), to: (1, "pitch")),
    PatchCable(from: (211, "gate"), to: (1, "gate")),
])"#;

/// Adds a held Chord of `shape` to `patch`, cabled into the pictured
/// module's pitch and gate.
pub(super) fn chord(patch: &mut Patch, shape: &str) {
    let extra = Patch::from_ron(&CHORD.replace("SHAPE", shape)).expect("the chord's sources read");
    for (at, mut source) in extra.modules.into_iter().enumerate() {
        source.position = Some((sources::FAR, at as f32 * sources::APART));
        patch.modules.push(source);
    }
    patch.cables.extend(extra.cables);
}

/// Adds a Scale in C major to `patch`, with an id no other module takes.
pub(super) fn c_major(patch: &mut Patch) {
    let mut scale = Patch::from_ron(C_MAJOR).expect("the C major scale reads");
    let mut module = scale.modules.remove(0);
    module.id = patch.modules.iter().map(|m| m.id).max().unwrap_or(0) + 1;
    patch.modules.push(module);
}
