//! NFR-RT-06 for stereo: running per-channel copies, downmixes, and stereo
//! delays, and swapping schedules as chains turn stereo and back, never
//! allocate or free on the audio thread (stereo spec, rule 13).
//!
//! This test binary installs an allocator that aborts if any allocation or
//! deallocation happens inside `assert_no_alloc`. The check is active in
//! debug builds, which is how `cargo test` runs.

mod stereo_modules;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use kudelma_core::{ProbeKind, ProbeTarget, input, output, param};
use stereo_modules::*;

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// Checks stereo never allocates on the audio thread.
#[test]
fn stereo_never_allocates_on_the_audio_thread() {
    let mut parts = engine(128);
    let mut left = vec![0.0; 1024];
    let mut right = vec![0.0; 1024];

    // Control thread: a stereo source, a mono source, a chain that can be
    // fed by either, a stereo loop, downmixed inputs, and an assignment.
    let c = &mut parts.controller;
    let ramp = c.add_module(&RAMP).unwrap();
    let mono = c.add_module(&MONO_RAMP).unwrap();
    let pair = c.add_module(&PAIR).unwrap();
    let lag = c.add_module(&LAG).unwrap();
    let sum = c.add_module(&ADD).unwrap();
    let delay = c.add_module(&DELAY).unwrap();
    let read = c.add_module(&READ).unwrap();
    let split = c.add_module(&SPLIT).unwrap();
    let out = c.add_module(&OUT).unwrap();
    c.connect_ports(lag, output!(LAG, "out"), sum, input!(ADD, "a"))
        .unwrap();
    c.connect_ports(sum, output!(ADD, "out"), delay, input!(DELAY, "in"))
        .unwrap();
    c.connect_ports(delay, output!(DELAY, "out"), sum, input!(ADD, "b"))
        .unwrap();
    c.connect_ports(sum, output!(ADD, "out"), split, input!(SPLIT, "in"))
        .unwrap();
    c.connect_ports(sum, output!(ADD, "out"), read, input!(READ, "level"))
        .unwrap();
    c.connect_ports(pair, output!(PAIR, "out"), read, input!(READ, "gate"))
        .unwrap();
    c.connect_ports(pair, output!(PAIR, "out"), read, input!(READ, "phase"))
        .unwrap();
    c.connect_ports(split, output!(SPLIT, "left"), out, input!(OUT, "in"))
        .unwrap();
    c.assign(pair, output!(PAIR, "out"), lag, param!(LAG, "coef"), 0.1)
        .unwrap();
    let probe = c.output(sum, output!(ADD, "out")).unwrap();
    c.add_probe(probe, ProbeKind::MeterAndScope).unwrap();
    // What Audio Out plays is summed for its meter on the audio thread too.
    c.add_probe(ProbeTarget::Played(out), ProbeKind::Meter).unwrap();

    for i in 0..200usize {
        // Control thread: allocation allowed here. Turn the chain stereo,
        // then mono, so copies are created and retired.
        let (source, out) = if i % 2 == 0 {
            (ramp, output!(RAMP, "out"))
        } else {
            (mono, output!(MONO_RAMP, "out"))
        };
        parts
            .controller
            .connect_ports(source, out, lag, input!(LAG, "in"))
            .unwrap();
        if i % 3 == 0 {
            parts
                .controller
                .set(lag, param!(LAG, "coef"), 0.1 + (i % 5) as f32 * 0.1)
                .unwrap();
            parts.controller.reset_module(lag).unwrap();
        }
        let report = parts.controller.commit().unwrap();
        assert_eq!(report.runs_per_channel(lag), i % 2 == 0);
        parts.telemetry.meters().for_each(drop);
        parts.telemetry.scope().for_each(drop);
        let frames = [1, 32, 128, 129, 1024][i % 5];

        // Audio thread: no allocation allowed.
        assert_no_alloc(|| {
            parts.engine.process(&mut left[..frames], &mut right[..frames]);
        });
    }
}
