//! The arithmetic modules keep a stereo cable's two sides apart: `a` and
//! `b` run per channel (stereo.md, rule 4; audit A-06).

use kudelma_core::{EngineConfig, InputKey, OutputKey, ProbeKind, create_engine, input, output, param};
use kudelma_modules::{math, mix};

/// The `a` and `b` inputs and the `out` output of an arithmetic module.
#[derive(Clone, Copy)]
struct Math {
    a: InputKey,
    b: InputKey,
    out: OutputKey,
}

/// The [`Math`] keys of module `$d`.
macro_rules! math {
    ($d:path) => {
        Math {
            a: input!($d, "a"),
            b: input!($d, "b"),
            out: output!($d, "out"),
        }
    };
}

/// What `kind` gives on each side for `a` and `b`, each a mono value or a
/// stereo pair from a Join, at block size `block`.
fn sides(kind: Math, a: (f32, Option<f32>), b: (f32, Option<f32>), block: usize) -> [f32; 2] {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(48_000.0));
    let c = &mut parts.controller;
    let module = c.add_module(kind.a.descriptor()).unwrap();
    for (port, (left, right)) in [(kind.a, a), (kind.b, b)] {
        let source = c.add_module(&math::CONSTANT).unwrap();
        c.set(source, param!(math::CONSTANT, "value"), left).unwrap();
        let Some(right) = right else {
            c.connect_ports(source, output!(math::CONSTANT, "out"), module, port)
                .unwrap();
            continue;
        };
        let join = c.add_module(&mix::JOIN).unwrap();
        c.connect_ports(source, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        // A right side of 0 is left unplugged: a left-only stereo cable.
        if right != 0.0 {
            let other = c.add_module(&math::CONSTANT).unwrap();
            c.set(other, param!(math::CONSTANT, "value"), right).unwrap();
            c.connect_ports(other, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "right"))
                .unwrap();
        }
        c.connect_ports(join, output!(mix::JOIN, "out"), module, port).unwrap();
    }
    let split = c.add_module(&mix::SPLIT).unwrap();
    c.connect_ports(module, kind.out, split, input!(mix::SPLIT, "in"))
        .unwrap();
    let probes = [output!(mix::SPLIT, "left"), output!(mix::SPLIT, "right")].map(|side| {
        let output = c.output(split, side).unwrap();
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
            (math!(math::ADD), 0.0),
            (math!(math::SUB), 0.0),
            (math!(math::MUL), 1.0),
            (math!(math::DIV), 1.0),
        ] {
            assert_eq!(
                sides(kind, (0.5, Some(0.0)), (b, None), block),
                [0.5, 0.0],
                "{} at block {block}",
                kind.a.descriptor().id
            );
        }
    }
}

/// A stereo cable into `b` keeps its sides too.
#[test]
fn a_stereo_b_keeps_its_sides() {
    for (kind, expected) in [
        (math!(math::ADD), [1.5, 0.75]),
        (math!(math::SUB), [0.5, 1.25]),
        (math!(math::MUL), [0.5, -0.25]),
        (math!(math::DIV), [2.0, -4.0]),
    ] {
        assert_eq!(
            sides(kind, (1.0, None), (0.5, Some(-0.25)), 77),
            expected,
            "{}",
            kind.a.descriptor().id
        );
    }
}
