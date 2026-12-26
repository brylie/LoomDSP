//! Chord Sequencer's voice leading on the audio thread (hard rule 1).

use super::*;
use kudelma_core::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern, SlotData, data_index};
use kudelma_modules::note;
use std::sync::Arc;

/// A full lane of 64 chords, every step a different chord with voice leading
/// on, entered on every step at 64 steps a bar, never allocates: each entry
/// voices the lane again from its first chord, the most work a step can ask
/// for (p2-modules.md, Chord Sequencer, acceptance criteria).
#[test]
fn a_full_lane_with_voice_leading_never_allocates() {
    let names = ["C", "A", "F", "G", "D", "E", "Bb", "Eb"];
    let shapes = ["major", "minor", "7", "maj7", "min7", "sus4", "6", "dim"];
    let steps = (0..64)
        .map(|i| {
            Some(ChordEntry::Chord(Chord {
                root: ChordRoot::Name(NoteName::parse(names[i % 8]).unwrap()),
                shape: ChordShape::parse(shapes[(i / 8) % 8]).unwrap(),
                inversion: None,
                octave_spread: None,
            }))
        })
        .collect();
    let lane = SlotData::Pattern(Arc::new(Pattern::new(vec![Lane::Chords(steps)], Vec::new()).0));
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(300.0).unwrap();
    c.set_running(true).unwrap();
    let player = c.add_module(&note::CHORD_SEQUENCER).unwrap();
    c.set(player, param!(note::CHORD_SEQUENCER, "steps"), 64.0).unwrap();
    c.set(player, param!(note::CHORD_SEQUENCER, "division"), 64.0).unwrap();
    c.set_data(player, data_index!(note::CHORD_SEQUENCER, "chords"), lane)
        .unwrap();
    let merge = c.add_module(&voice::MERGE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        player,
        output!(note::CHORD_SEQUENCER, "pitch"),
        merge,
        input!(voice::MERGE, "in"),
    )
    .unwrap();
    c.connect_ports(
        player,
        output!(note::CHORD_SEQUENCER, "gate"),
        merge,
        input!(voice::MERGE, "gate"),
    )
    .unwrap();
    c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let mut left = vec![0.0; 512];
    let mut right = vec![0.0; 512];
    for i in 0..64usize {
        parts.controller.collect_garbage();
        let frames = [1, 77, 128, 512][i % 4];
        on_audio_thread(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
    }
}
