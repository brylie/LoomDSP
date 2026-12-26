//! The integration tests of kudelma-modules, built as one test binary.
//!
//! Each file in this folder is a module here, so the crate graph links
//! once for all of them instead of once per file (CONTRIBUTING.md,
//! Where tests live).
//!
//! `no_alloc.rs` and `polyphony.rs` stay binaries of their own: each
//! installs a global allocator, and an allocator applies to its whole
//! binary.

mod common;

mod acoustic_knobs;
mod arpeggiator;
mod audio_input;
mod buffer_reader;
mod cable_fade;
mod chord;
mod chord_leading;
mod chord_parts;
mod clock_logic;
mod compare_threshold;
mod control_modules;
mod copy_state;
mod cross_modulated_pair;
mod delay_effect;
mod drum_voice;
mod dynamics_eq_crossover;
mod effect_chain;
mod endless_glissando;
mod engine;
mod envelope_filter;
mod euclidean_rings;
mod extreme;
mod faces;
mod fade_builtin;
mod first_step;
mod first_values;
mod fm_operator;
mod follows_the_bar;
mod gate_lamps;
mod gate_thresholds;
mod hot_patch;
mod keyboard;
mod live_changes;
mod markov_learner;
mod matched_bell;
mod math_stereo;
mod melody_builtins;
mod midi_inputs;
mod midi_learn;
mod mixer_solo;
mod modes;
mod modulated_choices;
mod modulation;
mod module_data;
mod non_finite;
mod normals;
mod note_filter;
mod note_hold;
mod note_pictures;
mod note_repeat;
mod note_variation;
mod output_safety;
mod own_phase;
mod pairs;
mod panels;
mod panic;
mod param_glide;
mod patches;
mod pitch_math;
mod played_level;
mod players;
mod polyphonic_midi;
mod quantise;
mod ranges;
mod reference;
mod reset;
mod reset_follows_the_song;
mod reverb;
mod scale;
mod scale_phase;
mod selector_stereo;
mod seq_lanes;
mod shaken_groove;
mod shapers;
mod slice_map;
mod slots;
mod spike_recovery;
mod stereo_mixer;
mod stereo_tools;
mod string_model;
mod strum;
mod subpatches;
mod sustain_pedal;
mod sync;
mod synth_voice;
mod tours;
mod transport;
mod transport_readers;
mod tremolo;
mod vibrato;
mod voice_assign;
mod voice_merge;
mod voice_split;
mod voice_spread;
mod wavetable_data;
