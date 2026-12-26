//! Shared helpers for engine integration tests.

pub mod transport_readers;

use kudelma_core::{
    EngineConfig, EngineParts, MeterReading, MidiEvent, ModuleDescriptor, ModuleId, OutputKey, OutputSafety, ParamSpec,
    ProbeId, TimeSignature, TransportSettings, create_engine, input, offline, param,
};
use kudelma_modules::{ALL, lfo, route, sample, voice};
use kudelma_patch::Patch;
use kudelma_test::{Harness, Signal};
use std::f32::consts::TAU;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

pub const SAMPLE_RATE: f32 = 48_000.0;

/// A value of `spec` away from its default: a quarter of the way along the
/// control, or three quarters when that is the default.
pub fn changed(spec: &ParamSpec) -> f32 {
    let at = |position: f32| {
        let value = spec.denormalize(position);
        if spec.options.integer { value.round() } else { value }
    };
    let value = at(0.25);
    if value == spec.default { at(0.75) } else { value }
}

/// The Buffer Reader's markers in a walk: `start` 0.25 and `end` 0.75, so
/// the loop is half the test audio. [`changed`] would put both at 0.25, where
/// the loop is one sample and the output a constant that tests nothing
/// (buffer-reader.md, rules 6 and 22). The LFO stays in Hertz: in Time a wave
/// lasts a minute or more, so a short render is near a constant, and Notes
/// stands still with the transport. It plays a triangle, since a square is a
/// constant between its two jumps. `None` for any other parameter.
pub fn marker_walk_value(descriptor: &ModuleDescriptor, spec: &ParamSpec) -> Option<f32> {
    if descriptor.id == lfo::LFO.id {
        return match spec.name {
            "rate_mode" => Some(0.0),
            "shape" => Some(1.0),
            _ => None,
        };
    }
    if descriptor.id != sample::READER.id {
        return None;
    }
    match spec.name {
        "start" => Some(0.25),
        "end" => Some(0.75),
        _ => None,
    }
}

/// A value of `spec` away from its default for a walk of `descriptor`:
/// [`changed`], or the module's own [`marker_walk_value`].
pub fn walk_value(descriptor: &ModuleDescriptor, spec: &ParamSpec) -> f32 {
    marker_walk_value(descriptor, spec).unwrap_or_else(|| changed(spec))
}

/// Panics unless a module with an audio slot moves its first output in
/// `harness`'s render: a walk that ran a reader on no audio, or on a loop of
/// one sample, would pass every check while testing nothing (rule 22).
pub fn assert_plays(harness: &Harness, descriptor: &'static ModuleDescriptor) {
    if audio_slots(descriptor).next().is_none() {
        return;
    }
    let render = harness.render();
    let out = &render.outputs()[0];
    assert!(
        out.iter().any(|&y| y != out[0]),
        "{}: the walk's output is constant at {}; give it audio and a loop longer than a sample",
        descriptor.id,
        out[0]
    );
}

/// A wave at `hz` from -0.75 to 0.75. On a gate input it crosses the 0.5
/// threshold, on an audio input it is a tone, so most modules have active
/// state.
pub fn busy(hz: f32) -> Signal {
    Signal::from_fn(move |frame| 0.75 * (frame as f32 * TAU * hz / SAMPLE_RATE).sin())
}

/// How many tests a check over every module is split into. *Why:* one
/// test that loops over every module runs on one core and grows with the
/// catalogue; in parts, the test runner spreads it over cores
/// (docs/research/2026-11-test-health-review.md, finding 4).
pub const PARTS: usize = 6;

/// Part `part` (0 to [`PARTS`] - 1) of `modules`: every [`PARTS`]-th one,
/// from the `part`-th. Every module is in exactly one part, so the parts
/// together check every module, and the slow ones spread over the parts.
pub fn in_part<T>(modules: impl Iterator<Item = T>, part: usize) -> impl Iterator<Item = T> {
    assert!(part < PARTS, "part {part} of {PARTS}");
    modules
        .enumerate()
        .filter(move |(index, _)| index % PARTS == part)
        .map(|(_, module)| module)
}

/// A check over every module as [`PARTS`] tests, `part_1` to `part_6`, in a
/// module of the given name: `in_parts!(name, |part| check(part))` with
/// the doc comment first. Each test runs the check on its [`in_part`].
macro_rules! in_parts {
    ($(#[$doc:meta])* $name:ident, $check:expr) => {
        $(#[$doc])*
        mod $name {
            use super::*;

            const _: () = assert!(crate::common::PARTS == 6, "in_parts! makes six tests");

            /// Runs the check on part `part` of the modules.
            fn run_part(part: usize) {
                let run: fn(usize) = $check;
                run(part);
            }

            /// The first part of the modules.
            #[test]
            fn part_1() {
                run_part(0);
            }

            /// The second part of the modules.
            #[test]
            fn part_2() {
                run_part(1);
            }

            /// The third part of the modules.
            #[test]
            fn part_3() {
                run_part(2);
            }

            /// The fourth part of the modules.
            #[test]
            fn part_4() {
                run_part(3);
            }

            /// The fifth part of the modules.
            #[test]
            fn part_5() {
                run_part(4);
            }

            /// The sixth part of the modules.
            #[test]
            fn part_6() {
                run_part(5);
            }
        }
    };
}
pub(crate) use in_parts;

/// The DSP modules in [`ALL`]. Unit delays and audio outputs are run by the
/// engine, not by `process`.
pub fn dsp_modules() -> impl Iterator<Item = &'static ModuleDescriptor> {
    ALL.iter()
        .copied()
        .filter(|descriptor| descriptor.role.factory().is_some())
}

/// The modules that wait in the test modules until each audio file can
/// state its rights: the Buffer Reader (buffer-reader.md, rule 18),
/// and the Slice Map beside it (sampling.md, rule 8). The shared walks add
/// them by their IDs, so the walks still reach them (buffer-reader.md, rule 22).
pub const WAITING: [&ModuleDescriptor; 2] = [&sample::READER, &sample::SLICES];

/// The modules the shared walks reach: the DSP modules in [`ALL`], and the
/// [`WAITING`] ones. Feed each with [`fed`].
pub fn walked_modules() -> impl Iterator<Item = &'static ModuleDescriptor> {
    dsp_modules().chain(WAITING)
}

/// The built-in registry with the [`WAITING`] modules added, for the walks
/// that build an engine (buffer-reader.md, rule 22).
pub fn registry_with_reader() -> std::sync::Arc<kudelma_core::Registry> {
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    for descriptor in WAITING {
        registry.register(descriptor).unwrap();
    }
    std::sync::Arc::new(registry)
}

/// The audio slots of `descriptor`: its buffer slots that are not
/// wavetables and are empty by default.
pub fn audio_slots(descriptor: &'static ModuleDescriptor) -> impl Iterator<Item = kudelma_core::DataKey> {
    descriptor.data_keys().filter(|key| {
        let slot = key.spec();
        slot.buffer().is_some_and(|spec| !spec.wavetable) && slot.default == kudelma_core::DataDefault::Empty
    })
}

/// The data `descriptor`'s module is given in a walk: the shared test audio
/// in each audio slot (buffer-reader.md, rule 22), each wavetable slot's
/// default with its levels built, as a render builds them
/// (`docs/design/wavetables.md`, rule 15), and none for a module with
/// neither.
pub fn slot_data(descriptor: &'static ModuleDescriptor) -> Vec<kudelma_core::SlotData> {
    let is_table = |slot: &kudelma_core::DataSlotSpec| slot.buffer().is_some_and(|spec| spec.wavetable);
    if audio_slots(descriptor).next().is_none() && !descriptor.data.iter().any(is_table) {
        return Vec::new();
    }
    descriptor
        .data_keys()
        .map(|slot| {
            if audio_slots(descriptor).any(|audio| audio == slot) {
                test_audio(1)
            } else if is_table(slot.spec()) {
                table_default(slot.spec())
            } else {
                kudelma_core::SlotData::Empty
            }
        })
        .collect()
}

/// A wavetable slot's default, with its levels built.
fn table_default(spec: &kudelma_core::DataSlotSpec) -> kudelma_core::SlotData {
    use kudelma_core::{SlotData, TableKey, Wavetable};
    let value = SlotData::played_default(spec);
    let Some(key) = TableKey::for_slot(&value, spec) else {
        return value;
    };
    let levels = key.build(&|| false).expect("the levels of a built-in table");
    let table = match key {
        TableKey::Builtin(table) => SlotData::Builtin(table),
        TableKey::Audio { .. } => value,
    };
    SlotData::Wavetable(std::sync::Arc::new(Wavetable::new(table, levels)))
}

/// The shared test audio, one second of a tone with noise, with `channels`
/// channels (1 or 2), as slot data (rule 22). Every call gives the same
/// buffer, as an engine keeps one: a reader takes a new buffer for new
/// audio, which fades in and snaps its markers.
pub fn test_audio(channels: usize) -> kudelma_core::SlotData {
    use std::sync::{Arc, OnceLock};
    static AUDIO: [OnceLock<Arc<kudelma_core::Buffer>>; 2] = [OnceLock::new(), OnceLock::new()];
    let audio =
        AUDIO[channels - 1].get_or_init(|| Arc::new(kudelma_modules::test_modules::test_buffer(SAMPLE_RATE, channels)));
    kudelma_core::SlotData::Buffer(Arc::clone(audio))
}

/// `harness` with the shared test audio in every audio slot of
/// `descriptor`, so no walk runs a reader on silence by mistake.
pub fn fed(harness: Harness, descriptor: &'static ModuleDescriptor, channels: usize) -> Harness {
    audio_slots(descriptor).fold(harness, |h, slot| h.data(slot, test_audio(channels)))
}

/// Frequencies for [`busy_each`], in Hz. No one is a multiple of another, so two
/// inputs never move together for long, and the lowest gives every input an edge
/// before the copy checks' copy frame.
/// Seventeen, for the most inputs a module has: the sixteen member inputs
/// and `member` of a Select (sub-patches.md, The modules the flattener adds).
const BUSY_HZ: [f32; 17] = [
    37.0,
    41.0,
    43.0,
    47.0,
    53.0,
    59.0,
    61.0,
    67.0,
    71.0,
    73.0,
    79.0,
    83.0,
    89.0,
    97.0,
    101.0,
    103.0,
    107.0,
];

/// A busy signal on every input of `descriptor`, each at its own frequency. With
/// one signal on every input, a routing module gives the same output whichever
/// input it picks, so a wrong pick does not show.
pub fn busy_each(harness: Harness, descriptor: &'static ModuleDescriptor) -> Harness {
    assert!(
        descriptor.inputs.len() <= BUSY_HZ.len(),
        "{} has more inputs than BUSY_HZ has frequencies",
        descriptor.id
    );
    descriptor.input_keys().zip(BUSY_HZ).fold(harness, |h, (port, hz)| {
        if port.spec().channels == kudelma_core::Channels::Voices {
            h.bundle_input(port, (0..8).map(|voice| busy(hz + voice as f32 * 2.3)).collect())
        } else {
            h.input(port, busy(hz))
        }
    })
}

/// The frame where the bar wraps on [`playing_short_bar`].
pub const WRAP_FRAME: usize = 11_077;

/// A playing transport for the shared checks: 260 BPM in 1/4, so the bar is one
/// beat, and it wraps within a short render. A beat is 11076.9 frames, so the
/// frame after a wrap has a phase above 0, and only a wrap detector that
/// remembers the frame before fires there. *Why so fast:* every check over
/// all modules on a playing transport renders past the wrap, frame by frame
/// in one of its runs, so a shorter bar halves their cost.
pub fn playing_short_bar() -> TransportSettings {
    TransportSettings {
        tempo: 260.0,
        time_signature: TimeSignature::new(1, 4),
        running: true,
    }
}

/// Seeded modules that leave the stereo side out of their numbers, so both
/// sides agree and a copy takes the random state as it is (stereo spec, rule
/// 15). Selector's numbers choose a route (ADR-0036). Voice spread's numbers
/// belong to a voice (ADR-0045). These take the strict copy check. A new
/// seeded module of either kind belongs here, or it gets the check for the
/// other seeded modules.
pub const SEEDED_SIDES_TOGETHER: &[&str] = &[route::SELECTOR.id, route::DISTRIBUTOR.id, voice::SPREAD.id];

/// A trigger every 100 frames from frame `first`.
pub fn pulses(first: usize) -> Signal {
    Signal::from_fn(move |frame| {
        if frame >= first && (frame - first).is_multiple_of(100) {
            1.0
        } else {
            0.0
        }
    })
}

/// A Selector in `mode`, each input holding its own value, stepped from frame
/// 500. The shared checks have one signal on every input, so a wrong pick looks
/// the same there. Here it shows.
pub fn selector(mode: f32) -> Harness {
    let harness = Harness::new(&route::SELECTOR)
        .frames(2_000)
        .param(param!(route::SELECTOR, "mode"), mode)
        .param(param!(route::SELECTOR, "count"), 8.0)
        .param(param!(route::SELECTOR, "fade"), 0.0)
        .input(input!(route::SELECTOR, "trigger"), pulses(500));
    selector_members()
        .into_iter()
        .zip(1..=8)
        .fold(harness, |h, (member, n)| {
            h.input(member, Signal::constant(n as f32 / 8.0))
        })
}

/// The Selector's eight member inputs, `in1` to `in8`, in order.
pub fn selector_members() -> [kudelma_core::InputKey; 8] {
    use kudelma_modules::route::SELECTOR;
    [
        input!(SELECTOR, "in1"),
        input!(SELECTOR, "in2"),
        input!(SELECTOR, "in3"),
        input!(SELECTOR, "in4"),
        input!(SELECTOR, "in5"),
        input!(SELECTOR, "in6"),
        input!(SELECTOR, "in7"),
        input!(SELECTOR, "in8"),
    ]
}

pub fn patch_path(name: &str) -> PathBuf {
    let library = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../patch-library/patches")
        .join(name);
    let held = held_folder().join(name);
    if !library.exists() && held.exists() {
        held
    } else {
        library
    }
}

/// The folder of the patches the library leaves out because they use an
/// instrument held back (patch-library.md, What is left out).
pub fn held_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/held")
}

pub fn load(name: &str) -> EngineParts {
    load_with(name, EngineConfig::with_sample_rate(SAMPLE_RATE))
}

/// As [`load`], with the output safety stage off, for tests that compare
/// the output with exact values (ADR-0019).
pub fn load_raw(name: &str) -> EngineParts {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    load_with(name, config)
}

pub fn load_with(name: &str, config: EngineConfig) -> EngineParts {
    let patch = load_patch(&patch_path(name));
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("example patch is valid");
    // As every host does before any audio (wavetables.md, rule 15).
    parts.controller.build_levels_now().expect("its wavetables build");
    parts
}

/// Sets a parameter after selecting the smallest control range that holds
/// `value`, as a loaded patch does (control-ranges.md, rule 7). Without
/// it, a value outside the default range of Add, Multiply, or Constant is
/// clamped into that range.
pub fn set_wide(controller: &mut kudelma_core::Controller, module: ModuleId, key: kudelma_core::ParamKey, value: f32) {
    let index = controller.param(module, key).expect("a parameter of the module");
    if let Some(range) = key.spec().smallest_range_holding(value) {
        controller.set_range(module, index, range).expect("a listed range");
    }
    controller.set_param(module, index, value).expect("parameter exists");
}

/// A note held from frame `on` to frame `off`.
pub struct Note {
    pub note: u8,
    pub on: usize,
    pub off: usize,
}

/// Renders `frames` frames in host buffers of `block` frames.
/// `between` runs on the "control thread" before each buffer.
pub fn render_with(
    parts: &mut EngineParts,
    frames: usize,
    block: usize,
    notes: &[Note],
    mut between: impl FnMut(usize, &mut EngineParts),
) -> (Vec<f32>, Vec<f32>) {
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    let events: Vec<_> = notes
        .iter()
        .flat_map(|note| {
            [
                (note.on, MidiEvent::note_on(0, 0, note.note, 100)),
                (note.off, MidiEvent::note_off(0, 0, note.note)),
            ]
        })
        .collect();
    for (start, n) in offline::blocks(frames, block) {
        between(start, parts);
        let buffer = start..start + n;
        let refused = offline::play_block(parts, &events, start, &mut left[buffer.clone()], &mut right[buffer]);
        assert_eq!(refused, 0, "the MIDI queue takes every event");
    }
    (left, right)
}

pub fn render(parts: &mut EngineParts, frames: usize, block: usize, notes: &[Note]) -> (Vec<f32>, Vec<f32>) {
    render_with(parts, frames, block, notes, |_, _| {})
}

/// A display value read during a render: `(frame, value)` pairs in frame
/// order, one for each buffer.
pub type Trace = Vec<(usize, f32)>;

/// The index of display value `key` of `module`. Panics unless the key
/// belongs to the module's type.
pub fn display_index(parts: &EngineParts, module: ModuleId, key: kudelma_core::DisplayKey) -> usize {
    let node = parts.controller.graph().node(module).expect("module exists");
    assert!(
        key.is_of(node.descriptor),
        "the display key `{key}` belongs to {}, not to {}",
        key.descriptor().id,
        node.descriptor.id
    );
    key.index()
}

/// Renders `frames` frames in host buffers of `block` frames, as
/// [`render`], and reads display value `key` of `module` before each
/// buffer, as the app's light watcher would.
pub fn watch(
    parts: &mut EngineParts,
    frames: usize,
    block: usize,
    notes: &[Note],
    module: ModuleId,
    key: kudelma_core::DisplayKey,
) -> Trace {
    let index = display_index(parts, module, key);
    let mut trace = Trace::new();
    render_with(parts, frames, block, notes, |position, parts| {
        let value = parts.controller.display(module, index).expect("display value exists");
        trace.push((position, value));
    });
    trace
}

/// Renders as [`render`] and collects every meter reading. The queue is
/// drained before each buffer, as the app's telemetry thread would, so it
/// never fills, even at a block size of 1.
pub fn meter_readings(parts: &mut EngineParts, frames: usize, block: usize, notes: &[Note]) -> Vec<MeterReading> {
    let mut readings = Vec::new();
    render_with(parts, frames, block, notes, |_, parts| {
        readings.extend(parts.telemetry.meters());
    });
    readings.extend(parts.telemetry.meters());
    readings
}

/// The last value read at or before `seconds`.
pub fn at(trace: &Trace, seconds: f32) -> f32 {
    assert!(!trace.is_empty(), "empty trace");
    let frame = (seconds * SAMPLE_RATE) as usize;
    let i = trace.partition_point(|&(f, _)| f <= frame);
    trace[i.saturating_sub(1)].1
}

/// The largest value read between `from` and `to` seconds.
pub fn max_between(trace: &Trace, from: f32, to: f32) -> f32 {
    let (from, to) = ((from * SAMPLE_RATE) as usize, (to * SAMPLE_RATE) as usize);
    trace
        .iter()
        .filter(|(f, _)| (from..to).contains(f))
        .map(|&(_, v)| v)
        .fold(0.0, f32::max)
}

/// Peak and RMS of a probe's meter readings for the blocks that lie wholly
/// between `from` and `to` seconds.
pub fn level_between(readings: &[MeterReading], probe: ProbeId, from: f32, to: f32) -> (f32, f32) {
    let (from, to) = ((from * SAMPLE_RATE) as u64, (to * SAMPLE_RATE) as u64);
    let mut peak = 0.0f32;
    let (mut squares, mut frames) = (0.0f64, 0u64);
    for r in readings
        .iter()
        .filter(|r| r.probe == probe && r.frame >= from && r.frame + u64::from(r.frames) <= to)
    {
        peak = peak.max(r.peak);
        squares += f64::from(r.rms).powi(2) * f64::from(r.frames);
        frames += u64::from(r.frames);
    }
    assert!(frames > 0, "no meter readings for {probe:?} in {from}..{to}");
    (peak, (squares / frames as f64).sqrt() as f32)
}

pub fn rms(signal: &[f32]) -> f32 {
    (signal.iter().map(|x| x * x).sum::<f32>() / signal.len().max(1) as f32).sqrt()
}

/// One second with a note held for the first half.
pub fn one_note() -> Vec<Note> {
    vec![Note {
        note: 57,
        on: 100,
        off: 24_000,
    }]
}

/// Reads and parses a patch file. `kudelma-patch` reads no files (AGENTS.md,
/// hard rule 6), so the tests read the text themselves.
pub fn load_patch(path: &std::path::Path) -> Patch {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Patch::from_ron(&text).unwrap_or_else(|e| panic!("{} parses: {e}", path.display()))
}

/// The values to try for parameters with named choices, one parameter at a time:
/// `(parameter, value)` for each option not already set by `baseline`.
pub fn choice_options(
    descriptor: &'static ModuleDescriptor,
    baseline: impl Fn(&ParamSpec) -> f32,
) -> Vec<(kudelma_core::ParamKey, f32)> {
    descriptor
        .param_keys()
        .flat_map(|key| {
            let spec = key.spec();
            let values = (0..spec.options.choices.len()).map(|option| spec.min + option as f32);
            values
                .filter(|value| *value != baseline(spec))
                .map(move |value| (key, value))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The panic message of `check` on module `id`, if it fails. A plain assert
/// panics with a `&str`, and an `unwrap` with no message says nothing about the
/// module, so the report always names it.
pub fn failure(id: &str, check: impl FnOnce()) -> Option<String> {
    let failed = catch_unwind(AssertUnwindSafe(check)).err()?;
    let message = failed
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failed.downcast_ref::<&str>().copied())
        .unwrap_or("panicked with no message");
    Some(if message.starts_with(id) {
        message.to_string()
    } else {
        format!("{id}: {message}")
    })
}

/// The settings a sweep runs a module in: its baseline, `None`, then each of
/// [`choice_options`].
pub fn settings(
    descriptor: &'static ModuleDescriptor,
    baseline: impl Fn(&ParamSpec) -> f32,
) -> impl Iterator<Item = Option<(kudelma_core::ParamKey, f32)>> {
    std::iter::once(None).chain(choice_options(descriptor, baseline).into_iter().map(Some))
}

/// Runs `check` on the harness `build` makes for `descriptor`, in one of its
/// [`settings`]. A failure names the option as well as the module.
pub fn setting_failure(
    descriptor: &'static ModuleDescriptor,
    option: Option<(kudelma_core::ParamKey, f32)>,
    build: impl Fn() -> Harness,
    check: impl Fn(&Harness),
) -> Option<String> {
    let mut harness = build();
    if let Some((name, value)) = option {
        harness = harness.param(name, value);
    }
    failure(descriptor.id, || check(&harness)).map(|message| {
        let setting = option.map_or_else(
            || "baseline".to_string(),
            |(key, value)| format!("{} = {value}", key.name()),
        );
        format!("{setting}: {message}")
    })
}

/// Panics unless the parts ([`in_part`]) of the list `cases` makes hold each
/// of its cases once, no two cases are alike, and no part is empty. A sweep
/// split by module and setting calls it, so no case is left out.
pub fn assert_parts_hold_each_case_once<I>(cases: impl Fn() -> I)
where
    I: Iterator<Item = String>,
{
    let mut all: Vec<String> = cases().collect();
    let parts: Vec<Vec<String>> = (0..PARTS).map(|part| in_part(cases(), part).collect()).collect();
    assert!(parts.iter().all(|part| !part.is_empty()), "a part checks nothing");
    let mut split: Vec<String> = parts.into_iter().flatten().collect();
    all.sort_unstable();
    split.sort_unstable();
    assert_eq!(split, all, "the parts together are not the whole list");
    all.dedup();
    assert_eq!(split.len(), all.len(), "two cases are alike");
}

/// Runs the baseline and each choice separately, preserving the other parameters.
/// Failures name the option as well as the module; the caller names the scenario.
pub fn choice_failures(
    descriptor: &'static ModuleDescriptor,
    baseline: impl Fn(&ParamSpec) -> f32,
    build: impl Fn() -> Harness,
    check: impl Fn(&Harness),
) -> Vec<String> {
    settings(descriptor, baseline)
        .filter_map(|option| setting_failure(descriptor, option, &build, &check))
        .collect()
}

/// Busy inputs at their usual frequencies, with reset inputs left on defaults.
/// A frequent reset can restart a random stream before every draw and hide a
/// lost stream on copy. Keep the original frequencies when skipping an input.
pub fn busy_without_reset(harness: Harness, descriptor: &'static ModuleDescriptor) -> Harness {
    assert!(descriptor.inputs.len() <= BUSY_HZ.len());
    descriptor
        .input_keys()
        .zip(BUSY_HZ)
        .filter(|(port, _)| port.name() != "reset")
        .fold(harness, |h, (port, hz)| {
            if port.spec().channels == kudelma_core::Channels::Voices {
                h.bundle_input(port, (0..8).map(|voice| busy(hz + voice as f32 * 2.3)).collect())
            } else {
                h.input(port, busy(hz))
            }
        })
}

/// One note a note source played on one output voice: where its gate rose
/// and fell, and its pitch and velocity on the frame it rose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    /// The frame the gate rose.
    pub start: usize,
    /// The frame the gate fell, or the render's length if it never did.
    pub end: usize,
    /// The output voice.
    pub voice: usize,
    /// The pitch on the rise frame.
    pub pitch: f32,
    /// The velocity on the rise frame.
    pub velocity: f32,
}

/// The note outputs a note source shares with the others: its gate, pitch,
/// and velocity.
#[derive(Clone, Copy)]
pub struct NoteOutputs {
    /// The gate of each voice.
    pub gate: OutputKey,
    /// The pitch of each voice.
    pub pitch: OutputKey,
    /// The velocity of each voice.
    pub velocity: OutputKey,
}

/// The [`NoteOutputs`] of note source `$d`.
macro_rules! note_outputs {
    ($d:path) => {
        $crate::common::NoteOutputs {
            gate: kudelma_core::output!($d, "gate"),
            pitch: kudelma_core::output!($d, "pitch"),
            velocity: kudelma_core::output!($d, "velocity"),
        }
    };
}
pub(crate) use note_outputs;

/// Every note the first `voices` output voices of a note source played,
/// sorted by start frame, then pitch. A gate high on frame 0 counts as a
/// rise there.
pub fn played(render: &kudelma_test::Render, voices: usize, outputs: NoteOutputs) -> Vec<Played> {
    let mut notes = Vec::new();
    for voice in 0..voices {
        let gate = render.voice_output(outputs.gate, voice, 0);
        let mut start = None;
        for frame in 0..=gate.len() {
            let high = frame < gate.len() && gate[frame] > 0.5;
            match (high, start) {
                (true, None) => start = Some(frame),
                (false, Some(s)) => {
                    notes.push(Played {
                        start: s,
                        end: frame,
                        voice,
                        pitch: render.voice_output(outputs.pitch, voice, 0)[s],
                        velocity: render.voice_output(outputs.velocity, voice, 0)[s],
                    });
                    start = None;
                }
                _ => {}
            }
        }
    }
    notes.sort_by(|a, b| a.start.cmp(&b.start).then(a.pitch.total_cmp(&b.pitch)));
    notes
}
