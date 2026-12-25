//! The built-in Tremolo, Harmonic tremolo, and Auto-pan (MT-FX-03;
//! effect-built-ins.md): an LFO swings the level, the low and high bands in
//! turn, or the place between left and right. Each is the one in its
//! example patch, which a test in `kudelma-app` keeps equal to the built-in
//! file.

use crate::common;

use common::{SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, create_engine};
use kudelma_modules::{level, math, osc};
use kudelma_patch::{Patch, PatchCable, PatchModule};

/// Two seconds of frames.
const FRAMES: usize = 2 * SAMPLE_RATE as usize;

/// The ids of the built-in's tile, the Audio Out, and the Transport in each
/// example, and the ids given to the test's sources.
const TILE: u32 = 5;
const OUT: u32 = 7;
const TRANSPORT: u32 = 8;
const SOURCE: u32 = 20;
const PITCH: u32 = 21;
const GAIN: u32 = 22;

/// A wire from one port to another.
fn cable(from: (u32, &str), to: (u32, &str)) -> PatchCable {
    PatchCable {
        from: (from.0, from.1.to_string()),
        to: (to.0, to.1.to_string()),
    }
}

/// A module of `kind` with `id` and one parameter set.
fn module(id: u32, kind: String, param: &str, value: f32) -> PatchModule {
    let mut module = PatchModule::new(id, kind);
    module.params.insert(param.into(), value.into());
    module
}

/// What the test feeds the built-in.
enum Source {
    /// A steady value.
    Steady(f32),
    /// A sine this many semitones from middle C, at amplitude 0.5.
    Tone(f32),
}

/// The built-in in `file`, fed `source`, with `params` set on its tile.
/// Returns both sides of the audio output.
fn run(file: &str, source: Source, params: &[(&str, f32)]) -> (Vec<f32>, Vec<f32>) {
    let mut patch = common::load_patch(&patch_path(file));
    patch.modules.retain(|m| [TILE, OUT, TRANSPORT].contains(&m.id));
    let tile = patch.modules.iter_mut().find(|m| m.id == TILE).expect("the tile");
    for &(name, value) in params {
        tile.params.insert(name.into(), value.into());
    }
    patch.cables = vec![cable((TILE, "out"), (OUT, "in"))];
    match source {
        Source::Steady(value) => {
            patch
                .modules
                .push(module(SOURCE, math::CONSTANT.kind(), "value", value));
            patch.cables.push(cable((SOURCE, "out"), (TILE, "in")));
        }
        Source::Tone(semitones) => {
            patch.modules.extend([
                module(PITCH, math::PITCH_CONSTANT.kind(), "semitones", semitones),
                PatchModule::new(SOURCE, osc::OSCILLATOR.kind()),
                module(GAIN, level::AMP.kind(), "gain", 0.5),
            ]);
            patch.cables.extend([
                cable((PITCH, "out"), (SOURCE, "pitch")),
                cable((SOURCE, "out"), (GAIN, "in")),
                cable((GAIN, "out"), (TILE, "in")),
            ]);
        }
    }
    play(&patch)
}

/// Both sides of `patch` over [`FRAMES`], output safety off.
fn play(patch: &Patch) -> (Vec<f32>, Vec<f32>) {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    let out = render(&mut parts, FRAMES, 512, &[]);
    assert!(
        out.0.iter().chain(&out.1).all(|x| x.is_finite()),
        "a sample is not finite"
    );
    out
}

/// The smallest and largest of the second half of `x`, once it has settled.
fn range(x: &[f32]) -> (f32, f32) {
    x[x.len() / 2..]
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)))
}

/// The peak of each 5 ms window of the second half of `x`: the tone's
/// level as it moves.
fn envelope(x: &[f32]) -> Vec<f32> {
    x[x.len() / 2..]
        .chunks(240)
        .map(|w| w.iter().fold(0.0f32, |m, v| m.max(v.abs())))
        .collect()
}

/// The correlation of two equal-length series, from -1 to 1.
fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len()) as f32;
    let mean = |x: &[f32]| x.iter().sum::<f32>() / n;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma) * (x - ma);
        bb += (y - mb) * (y - mb);
    }
    ab / (aa * bb).sqrt()
}

/// Tremolo at depth d swings the gain between 1 - d and 1: a steady 0.5
/// swings between 0.25 and 0.5 at the default 0.5, and between 0 and 0.5
/// at depth 1.
#[test]
fn tremolo_swings_between_one_less_depth_and_one() {
    for (depth, low) in [(0.5, 0.25), (1.0, 0.0)] {
        let (left, _) = run("tremolo.ron", Source::Steady(0.5), &[("depth", depth)]);
        let (lo, hi) = range(&left);
        assert!((lo - low).abs() < 2e-3, "depth {depth}: lowest {lo}, want {low}");
        assert!((hi - 0.5).abs() < 2e-3, "depth {depth}: highest {hi}, want 0.5");
    }
}

/// Harmonic tremolo swings a tone below the 800 Hz split and a tone above it
/// in turn: their levels move in opposite directions.
#[test]
fn harmonic_tremolo_swings_the_bands_in_turn() {
    let full = [("depth", 1.0)];
    // About 200 Hz and 3.2 kHz, two octaves either side of the split.
    let (low, _) = run("harmonic-tremolo.ron", Source::Tone(-4.8), &full);
    let (high, _) = run("harmonic-tremolo.ron", Source::Tone(43.2), &full);
    let (low, high) = (envelope(&low), envelope(&high));
    let r = correlation(&low, &high);
    assert!(r < -0.8, "the bands move together: correlation {r}");
}

/// Auto-pan keeps the loudness as it moves: for a steady 0.5, the power of
/// the two sides adds up to 0.25 at every frame, and at width 1 the left
/// side reaches both full and silent. At 2 Hz the settled second holds two
/// whole sweeps.
#[test]
fn auto_pan_keeps_the_loudness_as_it_moves() {
    let (left, right) = run("auto-pan.ron", Source::Steady(0.5), &[("width", 1.0), ("rate", 2.0)]);
    for (i, (l, r)) in left.iter().zip(&right).enumerate().skip(FRAMES / 2) {
        let power = l * l + r * r;
        assert!((power - 0.25).abs() < 1e-3, "frame {i}: power {power}");
    }
    let (lo, hi) = range(&left);
    assert!(lo < 0.01 && hi > 0.49, "the left side moves from {lo} to {hi}");
}
