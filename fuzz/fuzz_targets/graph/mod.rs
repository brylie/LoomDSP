//! A random graph, built and played the way a player edits a patch live:
//! modules added and removed, cables plugged and pulled, parameters set to
//! any value, raw MIDI sent, and audio played between the edits in blocks
//! of any size. The fuzz targets `engine_graph` and `engine_rules` share it.
//!
//! Each session starts with an Audio Out, and a step plugs any output into
//! it, so most sessions are heard: without them, nearly every random graph
//! was silent and the checks on the output saw nothing. A block of audio
//! commits the edits before it first, as the app does after each edit.
//!
//! The steps come from the fuzzer's bytes through `arbitrary`, so a step
//! list that breaks a rule can be printed (`cargo fuzz fmt`) and written
//! again as a plain test.

use arbitrary::Arbitrary;
use kudelma_core::{
    input, EngineConfig, EngineParts, InputRef, MidiEvent, ModuleDescriptor, ModuleId, OutputRef, OutputSafety, create_engine,
};
use kudelma_modules::io::AUDIO_OUT;
use std::sync::Arc;

/// Most steps in one input. More finds little more and runs slower.
pub const MOST_STEPS: usize = 48;

/// Most frames one input plays, in all. A second at 48 kHz.
pub const MOST_FRAMES: usize = 48_000;

/// A parameter value: a place in the parameter's own range, or any number
/// at all, as a patch file or a MIDI mapping can send.
#[derive(Arbitrary, Debug, Clone, Copy)]
pub enum Value {
    /// The place from min to max: 0 is min, 65,535 is max.
    InRange(u16),
    /// Any `f32`, including NaN, the infinities, and the subnormals.
    Raw(f32),
}

/// One edit, or one block of audio.
#[derive(Arbitrary, Debug, Clone, Copy)]
pub enum Step {
    /// Adds the module at this index of the registry, wrapped.
    Add(u16),
    /// Removes the module at this index of those added, wrapped.
    Remove(u8),
    /// Plugs an output into an input. Each number is wrapped: module among
    /// those added, then port among the module's own.
    Connect { from: u8, output: u8, to: u8, input: u8 },
    /// Plugs an output into the Audio Out the session starts with. Each
    /// number is wrapped, as for `Connect`.
    Hear { from: u8, output: u8 },
    /// Pulls the cable from an input.
    Disconnect { to: u8, input: u8 },
    /// Sets a parameter.
    Param { module: u8, param: u8, value: Value },
    /// Sends raw MIDI bytes, as an input device hands them over.
    Midi { bytes: [u8; 3], len: u8 },
    /// Compiles the graph and sends it to the engine.
    Commit,
    /// Plays this many frames, 1 to 1,024.
    Play(u16),
}

/// A whole input: the output safety mode, then the steps.
#[derive(Arbitrary, Debug, Clone)]
pub struct Session {
    /// Which output safety mode the engine runs in.
    pub safety: u8,
    /// The size of the pieces each block is cut into, 1 to 64 frames:
    /// `engine_rules` cuts them so in its second run, and `engine_graph`
    /// in half of its inputs.
    pub piece: u8,
    /// What happens, in order.
    pub steps: Vec<Step>,
}

/// The output safety mode for a byte.
fn safety_of(byte: u8) -> OutputSafety {
    match byte % 3 {
        0 => OutputSafety::LowLatency,
        1 => OutputSafety::Clean,
        _ => OutputSafety::Off,
    }
}

/// What playing a session gave.
#[derive(Debug, Default)]
pub struct Played {
    /// Every output sample, left then right, block by block.
    pub out: Vec<f32>,
    /// Output samples the safety stage found NaN or infinite.
    pub silenced: u64,
}

/// Plays `session` in a new engine. Each `Play` step is cut into pieces of
/// at most `piece` frames, so two runs with different pieces must give the
/// same output (hard rule 2). Every call to `Engine::process` runs inside
/// `assert_no_alloc`, so an allocation or a free on the audio thread aborts
/// (hard rule 1).
pub fn play(registry: &Arc<kudelma_core::Registry>, session: &Session, piece: usize) -> Played {
    let kinds: Vec<&'static ModuleDescriptor> = registry.iter().collect();
    let config = EngineConfig {
        output_safety: safety_of(session.safety),
        ..EngineConfig::default()
    };
    let EngineParts {
        mut controller,
        mut engine,
        mut midi,
        ..
    } = create_engine(registry.clone(), config);
    let mut added: Vec<(ModuleId, &'static ModuleDescriptor)> = Vec::new();
    let out = controller.add_module(&AUDIO_OUT).expect("room for the Audio Out");
    let heard = controller.input(out, input!(AUDIO_OUT, "in")).expect("the Audio Out's input");
    let mut played = Played::default();
    let (mut left, mut right) = (vec![0.0f32; 1024], vec![0.0f32; 1024]);
    let mut frames_left = MOST_FRAMES;
    let pick = |n: u8, len: usize| usize::from(n) % len;

    for step in session.steps.iter().take(MOST_STEPS) {
        match *step {
            Step::Add(index) => {
                let descriptor = kinds[usize::from(index) % kinds.len()];
                if let Ok(id) = controller.add_module(descriptor) {
                    added.push((id, descriptor));
                }
            }
            Step::Remove(n) if !added.is_empty() => {
                let (id, _) = added.remove(pick(n, added.len()));
                let _ = controller.remove_module(id);
            }
            Step::Connect { from, output, to, input } if !added.is_empty() => {
                let (from, from_kind) = added[pick(from, added.len())];
                let (to, to_kind) = added[pick(to, added.len())];
                if from_kind.outputs.is_empty() || to_kind.inputs.is_empty() {
                    continue;
                }
                let from = OutputRef {
                    module: from,
                    port: pick(output, from_kind.outputs.len()),
                };
                let to = InputRef {
                    module: to,
                    port: pick(input, to_kind.inputs.len()),
                };
                let _ = controller.connect(from, to);
            }
            Step::Hear { from, output } if !added.is_empty() => {
                let (from, from_kind) = added[pick(from, added.len())];
                if from_kind.outputs.is_empty() {
                    continue;
                }
                let from = OutputRef {
                    module: from,
                    port: pick(output, from_kind.outputs.len()),
                };
                let _ = controller.connect(from, heard);
            }
            Step::Disconnect { to, input } if !added.is_empty() => {
                let (to, to_kind) = added[pick(to, added.len())];
                if to_kind.inputs.is_empty() {
                    continue;
                }
                let to = InputRef {
                    module: to,
                    port: pick(input, to_kind.inputs.len()),
                };
                let _ = controller.disconnect(to);
            }
            Step::Param { module, param, value } if !added.is_empty() => {
                let (id, kind) = added[pick(module, added.len())];
                if kind.params.is_empty() {
                    continue;
                }
                let index = pick(param, kind.params.len());
                let spec = &kind.params[index];
                let value = match value {
                    Value::InRange(place) => spec.min + (spec.max - spec.min) * f32::from(place) / 65_535.0,
                    Value::Raw(value) => value,
                };
                let _ = controller.set_param(id, index, value);
            }
            Step::Midi { bytes, len } => {
                let len = usize::from(len % 4);
                let _ = midi.send(MidiEvent::from_bytes(0, &bytes[..len]));
            }
            Step::Commit => {
                let _ = controller.commit();
            }
            Step::Play(frames) => {
                let _ = controller.commit();
                let frames = (usize::from(frames) % 1024 + 1).min(frames_left);
                frames_left -= frames;
                let mut start = 0;
                while start < frames {
                    let end = (start + piece).min(frames);
                    let (l, r) = (&mut left[start..end], &mut right[start..end]);
                    assert_no_alloc::assert_no_alloc(|| engine.process(l, r));
                    start = end;
                }
                for (l, r) in left[..frames].iter().zip(&right[..frames]) {
                    played.out.push(*l);
                    played.out.push(*r);
                }
                controller.collect_garbage();
            }
            _ => {}
        }
    }
    played.silenced = controller.stats().output_silenced.load(std::sync::atomic::Ordering::Relaxed);
    played
}

/// Checks what output safety promises in every mode: every sample is
/// finite and within -1 to 1 (`docs/design/output-safety.md`, step 5).
pub fn check_output(played: &Played) {
    for (at, sample) in played.out.iter().enumerate() {
        assert!(
            sample.is_finite() && (-1.0..=1.0).contains(sample),
            "output sample {at} is {sample}"
        );
    }
}
