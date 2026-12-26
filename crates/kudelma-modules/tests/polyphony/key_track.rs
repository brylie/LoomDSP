//! Key track with several voices (`docs/design/filters.md`, Key track).

use super::*;

/// With Key track on, each voice of a chord moves its own copy of the filter:
/// the chord sounds as one filter for each note does, summed (filters.md, Key
/// track, rule 3).
#[test]
fn key_track_gives_each_voice_its_own_note() {
    const NOTES: usize = 4;
    let one = |filter: &'static kudelma_core::ModuleDescriptor, voices: usize, value: f32| {
        let mut parts = engine();
        let c = &mut parts.controller;
        let saw = c.add_module(&osc::OSCILLATOR).unwrap();
        c.set(saw, param!(osc::OSCILLATOR, "shape"), 2.0).unwrap();
        // Quiet, so the voices together stay under the output's clip.
        let quiet = c.add_module(&level::SCALE).unwrap();
        c.set(quiet, param!(level::SCALE, "depth"), 0.1).unwrap();
        let note = c.add_module(&test_modules::VOICES).unwrap();
        let id = c.add_module(filter).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(note, param!(test_modules::VOICES, "voices"), voices as f32)
            .unwrap();
        c.set(note, param!(test_modules::VOICES, "value"), value).unwrap();
        let set = |c: &mut kudelma_core::Controller, name: &str, value: f32| {
            let index = filter.params.iter().position(|param| param.name == name).unwrap();
            c.set_param(id, index, value).unwrap();
        };
        set(c, "key_track", 1.0);
        set(c, "cutoff", 400.0);
        let input = |name: &str| filter.inputs.iter().position(|port| port.name == name).unwrap();
        let from = |module, port| kudelma_core::OutputRef { module, port };
        let to = |module, port| kudelma_core::InputRef { module, port };
        c.connect(from(saw, 0), to(quiet, 0)).unwrap();
        c.connect(from(quiet, 0), to(id, input("in"))).unwrap();
        c.connect(from(note, 0), to(id, input("pitch"))).unwrap();
        c.connect(from(id, 0), to(out, 0)).unwrap();
        c.commit().unwrap();
        render(&mut parts)
    };
    for d in [&filter::SVF, &filter::ONEPOLE, &filter::LADDER, &filter::slope::SLOPE] {
        let chord = one(d, NOTES, 0.0);
        let notes: Vec<_> = (0..NOTES).map(|voice| one(d, 1, voice as f32 * 0.01)).collect();
        assert_ne!(notes[0], notes[NOTES - 1], "{}: the note moves the cutoff", d.id);
        for (at, sum) in chord.iter().enumerate() {
            let apart: f32 = notes.iter().map(|note| note[at]).sum();
            assert!((sum - apart).abs() < 1e-5, "{} at {at}: {sum} and {apart}", d.id);
        }
    }
}
