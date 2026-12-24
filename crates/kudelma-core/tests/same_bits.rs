//! Golden bits of the parameter mappings and the pitch conversions: taken from
//! this code's own output, and the same on every target, WebAssembly included.
//! `mise run same-bits` runs these tests under WebAssembly too, and CI runs it on
//! Linux, so a value that differs anywhere fails (modulation.md, Parameter
//! mapping).

use kudelma_core::signal::pitch;
use kudelma_core::{ParamOptions, ParamSpec};

/// A parameter from `min` to `max`, linear until a mapping is chosen.
const fn spec(min: f32, max: f32, default: f32) -> ParamSpec {
    ParamSpec {
        name: "value",
        label: "Value",
        description: "A parameter whose bits are pinned.",
        min,
        max,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
}

/// Positions inside the travel, away from the ends, which map to the bounds
/// exactly.
const POSITIONS: [f32; 4] = [0.1, 0.37, 0.5, 0.913];

/// The value at each of [`POSITIONS`], and the position of each value back,
/// on every mapping that goes through a logarithm and a power: a cutoff, a
/// level in dB, a time, and a fader.
#[test]
fn mapped_values_golden_bits() {
    let cases: [(&str, ParamSpec, [u32; 4], [u32; 4]); 4] = [
        (
            "cutoff",
            spec(20.0, 20_000.0, 1_000.0).logarithmic(),
            [0x421f_9ef9, 0x4380_d330, 0x441e_1d27, 0x462b_5627],
            [0x3dcc_cccd, 0x3ebd_70a4, 0x3f00_0000, 0x3f69_ba5e],
        ),
        (
            "level",
            spec(0.0, 2.0, 1.0).decibels(),
            [0x3b0c_258e, 0x3c88_62e9, 0x3d37_2dbe, 0x3f84_2515],
            [0x3dcc_ccca, 0x3ebd_70a3, 0x3f00_0000, 0x3f69_ba5e],
        ),
        (
            "time",
            spec(0.0, 1.0, 0.005).time(),
            [0x3b02_c2f3, 0x3c53_111b, 0x3d01_86e3, 0x3f0c_5be1],
            [0x3dcc_cccd, 0x3ebd_70a4, 0x3f00_0000, 0x3f69_ba5e],
        ),
        (
            "fader",
            spec(0.0, 2.0, 1.0).fader(),
            [0x3b0d_316c, 0x3d44_0c04, 0x3e16_4d7b, 0x3fc9_21d5],
            [0x3dcc_ccce, 0x3ebd_70a4, 0x3f00_0000, 0x3f69_ba5e],
        ),
    ];
    for (name, spec, values, positions) in cases {
        let mapper = spec.mapper();
        let got: Vec<u32> = POSITIONS.iter().map(|&t| mapper.denormalize(t).to_bits()).collect();
        let back: Vec<u32> = POSITIONS
            .iter()
            .map(|&t| spec.normalize(mapper.denormalize(t)).to_bits())
            .collect();
        assert_eq!(
            (got.as_slice(), back.as_slice()),
            (values.as_slice(), positions.as_slice()),
            "{name}: {got:#x?} {back:#x?}"
        );
    }
}

/// Pitch to Hz and back.
#[test]
fn pitch_golden_bits() {
    let cases: [(f32, u32, u32); 4] = [
        (-0.25, 0x4238_ff4b, 0xbe7f_ffff),
        (0.0, 0x4382_d013, 0x0000_0000),
        (0.0123, 0x438e_746a, 0x3c49_85f6),
        (0.37, 0x4554_818a, 0x3ebd_70a4),
    ];
    for (value, hz, back) in cases {
        let got = (
            pitch::to_hz(value).to_bits(),
            pitch::from_hz(pitch::to_hz(value)).to_bits(),
        );
        assert_eq!(got, (hz, back), "{value}: {:#x} {:#x}", got.0, got.1);
    }
}
