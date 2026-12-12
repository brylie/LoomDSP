//! The integration tests of loom-modules, built as one test binary.
//!
//! Each file in this folder is a module here, so the crate graph links
//! once for all of them instead of once per file (CONTRIBUTING.md,
//! Where tests live).
//!
//! `no_alloc.rs` and `polyphony.rs` stay binaries of their own: each
//! installs a global allocator, and an allocator applies to its whole
//! binary.

mod common;

mod arpeggiator;
mod audio_input;
mod buffer_reader;
mod cable_fade;
mod chord;
mod clock_logic;
mod copy_state;
mod delay_effect;
mod dynamics_eq_crossover;
mod effect_chain;
mod engine;
mod euclidean_rings;
mod extreme;
mod faces;
mod first_step;
mod first_values;
mod follows_the_bar;
mod gate_thresholds;
mod hot_patch;
mod live_changes;
mod math_stereo;
mod midi_inputs;
mod midi_learn;
mod modes;
mod modulated_choices;
mod modulation;
mod module_data;
mod non_finite;
mod normals;
mod note_filter;
mod note_hold;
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
mod polyphonic_midi;
mod quantise;
mod ranges;
mod reference;
mod reset;
mod reverb;
mod scale;
mod scale_phase;
mod selector_stereo;
mod shapers;
mod slots;
mod stereo_mixer;
mod stereo_tools;
mod strum;
mod subpatches;
mod synth_voice;
mod transport;
mod vibrato;
mod voice_assign;
mod voice_merge;
mod voice_split;
mod voice_spread;
mod wavetable_data;
