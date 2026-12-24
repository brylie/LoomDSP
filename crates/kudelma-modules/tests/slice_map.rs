//! The Slice Map through the harness and with a Buffer Reader
//! (`docs/design/sampling.md`, Slice Map): its reference render at block
//! sizes 1, 77, and 512, the assignment wiring of "Using it with a Buffer
//! Reader", and a slice change while a slice plays (rule 4). The slice
//! choice and its edges are tested in `src/sample/slices/tests.rs`.

use std::f64::consts::PI;
use std::sync::Arc;

use kudelma_core::{
    Buffer, EngineConfig, EngineParts, ModuleId, OutputSafety, SlotData, create_engine, data_index, input, output,
    param,
};
use kudelma_modules::sample::{READER, SLICES};
use kudelma_modules::{io, math, transport};
use kudelma_test::{Harness, Signal, reference};

use crate::common::SAMPLE_RATE;

/// 5 ms at 48 kHz: the reader's fade on a restart or a jump (buffer reader
/// rule 12).
const N5: usize = 240;
/// Past the engine's 10 ms fade-in and the reader's first fade, so the
/// output is the read's own.
const SETTLED: usize = 960;
/// Frames in the ramp recording: one second.
const FRAMES: usize = 48_000;
/// "Equals the recording": a few ulps of the ramp's largest value.
const TOLERANCE: f32 = 5e-7;

/// The reference render: a slow ramp on `slice` walks through 8 slices, at
/// block sizes 1, 77, and 512.
#[test]
fn reference_slice_map() {
    Harness::new(&SLICES)
        .seconds(0.05)
        .input(input!(SLICES, "slice"), Signal::phase(20.0))
        .param(param!(SLICES, "count"), 8.0)
        .check(reference!("slice_map"));
}

/// A recording whose sample k is k / FRAMES, so the read's place can be
/// read from the output.
fn ramp() -> Vec<f32> {
    (0..FRAMES).map(|k| (k as f64 / FRAMES as f64) as f32).collect()
}

/// The built-ins with the reader and the Slice Map, which wait in the test
/// modules (buffer reader rule 18, sampling rule 8).
fn registry() -> Arc<kudelma_core::Registry> {
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    registry.register(&READER).unwrap();
    registry.register(&SLICES).unwrap();
    Arc::new(registry)
}

/// The parts of the test patch the tests change.
struct Patch {
    parts: EngineParts,
    /// A Constant into the Slice Map's `slice`.
    slice: ModuleId,
    /// A Constant into the reader's `trigger`.
    trigger: ModuleId,
}

/// A reader on the ramp, with a Slice Map of 4 slices assigned to its Start
/// and End as "Using it with a Buffer Reader" says: depth 100 %, both knobs
/// at 0. The reader's crossfade is 0, so its loop wraps hard and the read's
/// place is the output.
fn patch(share: f32) -> Patch {
    let config = EngineConfig {
        max_block: 512,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(registry(), config);
    let c = &mut parts.controller;
    c.add_module(&transport::TRANSPORT).unwrap();
    let reader = c.add_module(&READER).unwrap();
    let data = SlotData::Buffer(Arc::new(Buffer::new(vec![ramp()], SAMPLE_RATE)));
    c.set_data(reader, data_index!(READER, "audio"), data).unwrap();
    c.set(reader, param!(READER, "start"), 0.0).unwrap();
    c.set(reader, param!(READER, "end"), 0.0).unwrap();
    c.set(reader, param!(READER, "crossfade"), 0.0).unwrap();
    let map = c.add_module(&SLICES).unwrap();
    c.set(map, param!(SLICES, "count"), 4.0).unwrap();
    c.assign(map, output!(SLICES, "start"), reader, param!(READER, "start"), 1.0)
        .unwrap();
    c.assign(map, output!(SLICES, "end"), reader, param!(READER, "end"), 1.0)
        .unwrap();
    let slice = c.add_module(&math::CONSTANT).unwrap();
    c.set(slice, param!(math::CONSTANT, "value"), share).unwrap();
    c.connect_ports(slice, output!(math::CONSTANT, "out"), map, input!(SLICES, "slice"))
        .unwrap();
    let trigger = c.add_module(&math::CONSTANT).unwrap();
    c.connect_ports(
        trigger,
        output!(math::CONSTANT, "out"),
        reader,
        input!(READER, "trigger"),
    )
    .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(reader, output!(READER, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    Patch { parts, slice, trigger }
}

/// Renders `frames` frames in blocks of `block`, at most 512, and returns
/// the left side.
fn render(parts: &mut EngineParts, frames: usize, block: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames);
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    while out.len() < frames {
        let n = block.min(frames - out.len());
        parts.engine.process(&mut left[..n], &mut right[..n]);
        out.extend_from_slice(&left[..n]);
    }
    out
}

/// Settles the patch, then sends a trigger, and returns what follows it.
fn trigger_and_play(patch: &mut Patch, frames: usize, block: usize) -> Vec<f32> {
    render(&mut patch.parts, 2 * SETTLED, block);
    let c = &mut patch.parts.controller;
    c.set(patch.trigger, param!(math::CONSTANT, "value"), 1.0).unwrap();
    render(&mut patch.parts, frames, block)
}

/// Criterion 3: the wiring of "Using it with a Buffer Reader" makes the
/// reader play exactly slice k. A share of 0.6 at 4 slices is slice 2,
/// samples 24,000 to 35,999. After the trigger's fade the output is the
/// ramp from sample 24,000, and it wraps back to 24,000 at the slice's end,
/// never leaving the slice.
#[test]
fn a_trigger_plays_exactly_the_chosen_slice() {
    let x = ramp();
    let (start, end) = (24_000, 36_000);
    let length = end - start;
    let mut patch = patch(0.6);
    let out = trigger_and_play(&mut patch, 2 * length, 128);
    // The Constant glides to 1, so the trigger rises a few frames into the
    // block. Find that frame from where the read is once the fade is over.
    let probe = 2 * N5;
    let place = (f64::from(out[probe]) * FRAMES as f64).round() as usize;
    let rise = probe - (place - start);
    assert!(rise < 64, "the trigger came {rise} frames late");
    for (j, &y) in out.iter().enumerate().skip(rise + N5) {
        let want = x[start + (j - rise) % length];
        assert!((y - want).abs() <= TOLERANCE, "frame {j}: {y} against {want}");
    }
}

/// The same patch gives the same output at block sizes 1, 77, and 512.
#[test]
fn the_slice_plays_alike_at_every_block_size() {
    let renders: Vec<Vec<f32>> = [1, 77, 512]
        .into_iter()
        .map(|block| trigger_and_play(&mut patch(0.6), 4_000, block))
        .collect();
    assert_eq!(renders[0], renders[1], "1 against 77");
    assert_eq!(renders[0], renders[2], "1 against 512");
}

/// Rule 4: a slice change while a slice plays moves the markers in one step,
/// and the reader fades from the old read to the new. No step of the output
/// is larger than one of the ramp's own plus the fade's slope, where a move
/// with no fade would step by about 0.5.
#[test]
fn a_slice_change_while_playing_fades() {
    let d = 1.0 / FRAMES as f64;
    let bound = 2f64.sqrt() * d + 2f64.sqrt() * PI / N5 as f64 + 2.0 * d + 1e-6;
    let mut patch = patch(0.6);
    let before = trigger_and_play(&mut patch, 2_000, 128);
    patch
        .parts
        .controller
        .set(patch.slice, param!(math::CONSTANT, "value"), 0.1)
        .unwrap();
    let after = render(&mut patch.parts, 4 * N5, 128);
    let mut out = before[N5..].to_vec();
    out.extend_from_slice(&after);
    let largest = out
        .windows(2)
        .map(|w| f64::from((w[1] - w[0]).abs()))
        .fold(0.0, f64::max);
    assert!(largest <= bound, "step {largest} against {bound}");
    // The read did move: after the fade it plays slice 0, below 0.25.
    let last = *after.last().unwrap();
    assert!(last < 0.25, "the read stayed in slice 2: {last}");
}
