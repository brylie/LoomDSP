//! The swing of `patch-library/patches/shaken-groove.ron`: a stroke back falls on the
//! Clock's late sixteenth, and the shaker's long stroke is one stroke.

use crate::common;

use common::{SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, create_engine};
use kudelma_modules::io;
use kudelma_patch::PatchCable;

/// The id of the sequencer that plays the shakers.
const SHAKERS: u32 = 3;

/// One bar at 100 BPM, in seconds.
const BAR: f32 = 2.4;

/// When gate `port` of the shakers' sequencer rises and falls in the second bar, in
/// seconds from its start.
fn edges(port: &str) -> Vec<(bool, f32)> {
    let mut patch = common::load_patch(&patch_path("shaken-groove.ron"));
    let out = patch
        .modules
        .iter()
        .find(|m| m.kind == io::AUDIO_OUT.kind())
        .expect("an Audio Out")
        .id;
    patch.cables.retain(|c| c.to.0 != out);
    patch.cables.push(PatchCable {
        from: (SHAKERS, port.to_string()),
        to: (out, "in".to_string()),
    });
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    let bar = (BAR * SAMPLE_RATE) as usize;
    let gate = render(&mut parts, 2 * bar, 512, &[]).0;
    (bar..2 * bar)
        .filter(|&i| (gate[i] > 0.5) != (gate[i - 1] > 0.5))
        .map(|i| (gate[i] > 0.5, (i - bar) as f32 / SAMPLE_RATE))
        .collect()
}

/// The maracas go out on each eighth and come back on the swung sixteenth after it,
/// at 58% of the way to the next eighth.
#[test]
fn the_stroke_back_swings_with_the_clock() {
    let edges = edges("gate1");
    assert_eq!(edges.len(), 16, "{edges:?}");
    for (number, &(rises, at)) in edges.iter().enumerate() {
        let eighth = (number / 2) as f32 * BAR / 8.0;
        let wanted = if rises { eighth } else { eighth + 0.58 * BAR / 8.0 };
        assert_eq!(rises, number % 2 == 0);
        assert!((at - wanted).abs() < 0.002, "edge {number}: {at} s, not {wanted} s");
    }
}

/// The shaker's long stroke covers its three steps without a break, to the swung end
/// of the third, and the two short ones follow it.
#[test]
fn the_long_stroke_is_one_stroke() {
    let edges = edges("gate3");
    let at = |rising: bool| -> Vec<f32> { edges.iter().filter(|e| e.0 == rising).map(|e| e.1).collect() };
    let (rises, falls) = (at(true), at(false));
    let wanted = [0.0, 0.6, 0.9, 1.2, 1.8, 2.1];
    assert_eq!(rises.len(), wanted.len(), "{rises:?}");
    for (at, wanted) in rises.iter().zip(wanted) {
        assert!((at - wanted).abs() < 0.002, "{at} s, not {wanted} s");
    }
    for long in [0, 3] {
        let end = rises[long] + 0.3 + 0.58 * 0.3;
        assert!((falls[long] - end).abs() < 0.002, "{} s, not {end} s", falls[long]);
    }
}
