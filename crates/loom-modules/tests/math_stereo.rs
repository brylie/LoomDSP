//! The arithmetic modules keep a stereo cable's two sides apart: `a` and
//! `b` run per channel (stereo.md, rule 4; audit A-06).

use loom_core::{EngineConfig, ProbeKind, create_engine};

/// What `kind` gives on each side for `a` and `b`, each a mono value or a
/// stereo pair from a Join, at block size `block`.
fn sides(kind: &str, a: (f32, Option<f32>), b: (f32, Option<f32>), block: usize) -> [f32; 2] {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(48_000.0));
    let c = &mut parts.controller;
    let module = c.add_module(kind).unwrap();
    for (port, (left, right)) in [("a", a), ("b", b)] {
        let source = c.add_module("loom.math.constant").unwrap();
        c.set_param_named(source, "value", left).unwrap();
        let Some(right) = right else {
            c.connect_named(source, "out", module, port).unwrap();
            continue;
        };
        let join = c.add_module("loom.mix.join").unwrap();
        c.connect_named(source, "out", join, "left").unwrap();
        // A right side of 0 is left unplugged: a left-only stereo cable.
        if right != 0.0 {
            let other = c.add_module("loom.math.constant").unwrap();
            c.set_param_named(other, "value", right).unwrap();
            c.connect_named(other, "out", join, "right").unwrap();
        }
        c.connect_named(join, "out", module, port).unwrap();
    }
    let split = c.add_module("loom.mix.split").unwrap();
    c.connect_named(module, "out", split, "in").unwrap();
    let probes = ["left", "right"].map(|side| {
        let output = c.output_ref(split, side).unwrap();
        c.add_probe(output, ProbeKind::Scope).unwrap()
    });
    c.commit().unwrap();
    let (mut l, mut r) = (vec![0.0; block], vec![0.0; block]);
    parts.engine.process(&mut l, &mut r);
    let mut last = [f32::NAN; 2];
    for chunk in parts.telemetry.scope() {
        let side = probes.iter().position(|&p| p == chunk.probe).unwrap();
        last[side] = *chunk.samples().last().unwrap();
    }
    last
}

/// A left-only stereo cable into `a` keeps its silent right side on Add,
/// Subtract, Multiply, and Divide, at block sizes 1, 77, and 512, where a
/// downmix would put half the left on both sides.
#[test]
fn a_left_only_stereo_a_keeps_its_sides() {
    for block in [1, 77, 512] {
        for (kind, b) in [
            ("loom.math.add", 0.0),
            ("loom.math.subtract", 0.0),
            ("loom.math.multiply", 1.0),
            ("loom.math.divide", 1.0),
        ] {
            assert_eq!(
                sides(kind, (0.5, Some(0.0)), (b, None), block),
                [0.5, 0.0],
                "{kind} at block {block}"
            );
        }
    }
}

/// A stereo cable into `b` keeps its sides too.
#[test]
fn a_stereo_b_keeps_its_sides() {
    for (kind, expected) in [
        ("loom.math.add", [1.5, 0.75]),
        ("loom.math.subtract", [0.5, 1.25]),
        ("loom.math.multiply", [0.5, -0.25]),
        ("loom.math.divide", [2.0, -4.0]),
    ] {
        assert_eq!(sides(kind, (1.0, None), (0.5, Some(-0.25)), 77), expected, "{kind}");
    }
}
