//! A meter reading's last sample, and probes on the transport's phases
//! (telemetry.md, How it works, step 3; module-faces.md, The probe's
//! reading and A probe on the transport's phases).

use crate::common;

use common::out::*;
use common::*;
use loom_core::{MeterReading, OutputRef, ProbeKind, ProbeTarget};

/// Beats per sample at 120 BPM and 48 kHz.
const BPS_120: f64 = 120.0 / 60.0 / 48_000.0;

/// The bar phase at `frame`, at 120 BPM in 4/4.
fn bar_phase_120(frame: u64) -> f32 {
    let position = frame as f64 * BPS_120 / 4.0;
    (position - position.floor()) as f32
}

/// The beat phase at `frame`, at 120 BPM.
fn beat_phase_120(frame: u64) -> f32 {
    let position = frame as f64 * BPS_120;
    (position - position.floor()) as f32
}

/// Runs `frames` frames in blocks of `block`, and gives every meter reading
/// that came back, in order.
fn readings(parts: &mut loom_core::EngineParts, frames: usize, block: usize) -> Vec<MeterReading> {
    let mut left = vec![0.0; block];
    let mut right = vec![0.0; block];
    let mut out = Vec::new();
    let mut position = 0;
    while position < frames {
        let n = block.min(frames - position);
        parts.engine.process(&mut left[..n], &mut right[..n]);
        out.extend(parts.telemetry.meters());
        position += n;
    }
    out
}

/// Each meter reading's `last` is the signed last sample of its block, at
/// block sizes 1, 77, and 512, so a face can place a dot or a hand with no
/// scope probe.
#[test]
fn a_meter_readings_last_is_the_blocks_last_sample() {
    for block in [1, 77, 512] {
        let mut parts = engine(512);
        let follower = parts.controller.add_module("test.follower").unwrap();
        let output = OutputRef {
            module: follower,
            port: CTX_BAR,
        };
        let probe = parts.controller.add_probe(output, ProbeKind::Meter).unwrap();
        let mut capture = Capture::new(&mut parts, &[(follower, CTX_BAR)]);
        parts.controller.commit().unwrap();
        let mut seen = Vec::new();
        let mut left = vec![0.0; block];
        let mut right = vec![0.0; block];
        for _ in 0..(2048 / block).max(8) {
            parts.engine.process(&mut left, &mut right);
            seen.extend(parts.telemetry.meters().filter(|r| r.probe == probe));
            capture.drain(&mut parts);
        }
        let samples = capture.get(0);
        assert!(!seen.is_empty(), "block {block}: readings");
        for reading in &seen {
            let end = (reading.frame + u64::from(reading.frames) - 1) as usize;
            assert_eq!(
                reading.last.to_bits(),
                samples[end].to_bits(),
                "block {block}, frame {}",
                reading.frame
            );
        }
    }
}

/// A probe may name the transport's bar or beat phase. With no input that
/// reads it, the compiler keeps the buffer while the probe exists, so the
/// engine fills it and the reading's last sample is the phase; once the
/// probe goes, nothing reads it any more.
#[test]
fn a_probe_on_a_transport_phase_reads_it_with_no_input_reading_it() {
    let mut parts = engine(128);
    let bar = parts
        .controller
        .add_probe(ProbeTarget::BarPhase, ProbeKind::Meter)
        .unwrap();
    let beat = parts
        .controller
        .add_probe(ProbeTarget::BeatPhase, ProbeKind::Meter)
        .unwrap();
    assert_eq!(
        parts.controller.probe(bar),
        Some((ProbeTarget::BarPhase, ProbeKind::Meter))
    );
    parts.controller.commit().unwrap();
    let all = readings(&mut parts, 48_000, 128);
    let of = |probe| all.iter().filter(move |r| r.probe == probe);
    assert!(of(bar).count() > 300 && of(beat).count() > 300);
    for reading in of(bar) {
        let end = reading.frame + u64::from(reading.frames) - 1;
        assert!((reading.last - bar_phase_120(end)).abs() < 1e-5, "bar at {end}");
    }
    for reading in of(beat) {
        let end = reading.frame + u64::from(reading.frames) - 1;
        assert!((reading.last - beat_phase_120(end)).abs() < 1e-5, "beat at {end}");
    }

    parts.controller.remove_probe(bar).unwrap();
    parts.controller.remove_probe(beat).unwrap();
    parts.controller.commit().unwrap();
    // Readings already queued may still arrive; none come after.
    readings(&mut parts, 256, 128);
    assert!(readings(&mut parts, 1024, 128).is_empty(), "no probe, no reading");
}

/// A transport-phase probe and an input that reads the same phase share one
/// buffer: the probe reads exactly what the input does.
#[test]
fn a_bar_phase_probe_reads_what_an_unpatched_input_reads() {
    let mut parts = engine(128);
    let follower = parts.controller.add_module("test.follower").unwrap();
    let probe = parts
        .controller
        .add_probe(ProbeTarget::BarPhase, ProbeKind::Meter)
        .unwrap();
    let copy = parts
        .controller
        .add_probe(
            OutputRef {
                module: follower,
                port: BAR,
            },
            ProbeKind::Meter,
        )
        .unwrap();
    parts.controller.commit().unwrap();
    let all = readings(&mut parts, 4096, 128);
    let bars: Vec<u32> = all
        .iter()
        .filter(|r| r.probe == probe)
        .map(|r| r.last.to_bits())
        .collect();
    let copies: Vec<u32> = all
        .iter()
        .filter(|r| r.probe == copy)
        .map(|r| r.last.to_bits())
        .collect();
    assert_eq!(bars.len(), 32);
    assert_eq!(bars, copies);
}
