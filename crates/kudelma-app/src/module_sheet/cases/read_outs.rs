//! The cases of the modules whose faces draw what the module publishes
//! (telemetry.md, Module read-outs): the Resonant Body and Stutter.

use super::Case;
use super::Set::{Choice, Number};

/// The Resonant Body's tones: struck, with no Damping, 32 of them, each
/// other body, and Decay's handle at both ends of its way (module-faces.md,
/// The response curve's stems form).
pub(super) const RESONANT_BODY: &[Case] = &[
    Case::of("Struck, the default", &[]).driven(),
    Case::of(
        "Struck, Damping 0: every bar meets the line",
        &[("damping", Number(0.0))],
    )
    .driven(),
    Case::of(
        "32 tones, two octaves down, 200 ms",
        &[
            ("modes", Number(32.0)),
            ("octave", Number(-2.0)),
            ("decay", Number(0.2)),
            ("damping", Number(0.1)),
        ],
    ),
    Case::of("Bar", &[("body", Choice("Bar"))]),
    Case::of("Membrane", &[("body", Choice("Membrane"))]),
    Case::of("10 ms, the handle hovered", &[("decay", Number(0.01))]).hovered("decay"),
    Case::of("30 s, the handle focused", &[("decay", Number(30.0))]).focused("decay"),
];

/// Stutter's slice: caught and going round, backwards, at the end of its
/// axis, in notes, and halted (module-faces.md, The slice form).
pub(super) const STUTTER: &[Case] = &[
    Case::of("Repeating, 125 ms", &[("length", Number(0.125))])
        .driven()
        .holding("repeat", 1.0),
    Case::of(
        "Repeating backwards, 200 ms: at the end of its axis",
        &[("length", Number(0.2)), ("reverse", Number(1.0))],
    )
    .driven()
    .holding("repeat", 1.0),
    Case::of(
        "Notes, 1/8, listening",
        &[("time_mode", Choice("Notes")), ("note", Choice("1/8"))],
    )
    .driven()
    .holding("repeat", 0.0),
    Case::of("10 ms, the handle hovered", &[("length", Number(0.01))]).hovered("length"),
    Case::of("2 s, the handle focused", &[("length", Number(2.0))]).focused("length"),
];
