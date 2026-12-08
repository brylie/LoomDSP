//! A module's own cells on its sheet: named sets of values that the
//! generic cells cannot reach, because they set every control at once or
//! one mode at a time (visual-system.md, One module at a time, rule 15).
//! Each case can also set the tempo, put an LFO on one parameter, and put
//! the keys or the pointer on one face handle.
//!
//! They live here, with the sheet, and not in the module's descriptor:
//! they are pictures for people to check, not part of the module.

/// One value a case sets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Set {
    /// A number, in the parameter's own unit.
    Number(f32),
    /// A choice, by its name, so a renumbered choice cannot move a case.
    Choice(&'static str),
}

/// One named cell.
#[derive(Debug, Clone, Copy)]
pub(super) struct Case {
    /// Its label on the sheet.
    pub(super) label: &'static str,
    /// The values it sets, by parameter name. The rest stay at default.
    pub(super) values: &'static [(&'static str, Set)],
    /// The tempo in BPM, set on the patch's Transport; `None` keeps it.
    pub(super) tempo: Option<f32>,
    /// A parameter an LFO moves, as on the Modulated cell. The cell is
    /// played as that cell is, so the moving parts show.
    pub(super) assigned: Option<&'static str>,
    /// The face handle with the keys, named by a parameter it moves.
    pub(super) focus: Option<&'static str>,
    /// The face handle under the pointer, named the same way, with its
    /// hover text.
    pub(super) hover: Option<&'static str>,
    /// An input held at a value by a Constant, so a readout shows it.
    pub(super) held: Option<(&'static str, f32)>,
    /// The cell's zoom; `None` keeps the sheet's default for a case.
    pub(super) zoom: Option<f32>,
}

impl Case {
    /// A case with these values and nothing else.
    const fn of(label: &'static str, values: &'static [(&'static str, Set)]) -> Self {
        Self {
            label,
            values,
            tempo: None,
            assigned: None,
            focus: None,
            hover: None,
            held: None,
            zoom: None,
        }
    }

    /// The case with `input` held at `value`.
    const fn holding(mut self, input: &'static str, value: f32) -> Self {
        self.held = Some((input, value));
        self
    }

    /// The case drawn at this zoom.
    const fn zoomed(mut self, zoom: f32) -> Self {
        self.zoom = Some(zoom);
        self
    }

    /// The case at this tempo.
    const fn at(mut self, tempo: f32) -> Self {
        self.tempo = Some(tempo);
        self
    }

    /// The case with an LFO on `param`, played so its band shows.
    const fn assigned(mut self, param: &'static str) -> Self {
        self.assigned = Some(param);
        self
    }

    /// The case with the pointer on the handle that moves `param`.
    const fn hovered(mut self, param: &'static str) -> Self {
        self.hover = Some(param);
        self
    }

    /// The case with the keys on the handle that moves `param`.
    const fn focused(mut self, param: &'static str) -> Self {
        self.focus = Some(param);
        self
    }
}

use Set::{Choice, Number};
use loom_canvas::READABLE_ZOOM;

/// The Delay's cases: the taps face's combinations (module-faces.md, The
/// taps face, Acceptance criteria).
const DELAY: &[Case] = &[
    Case::of(
        "Tape, feedback 50%",
        &[("mode", Choice("Tape")), ("feedback", Number(0.5))],
    ),
    Case::of(
        "4 taps, feedback 25%",
        &[("taps", Number(4.0)), ("feedback", Number(0.25))],
    ),
    Case::of(
        "Notes, 1 bar dotted at 30 BPM: held at 8.0 s, the band from an LFO on Note",
        &[("time_mode", Choice("Notes")), ("note", Choice("1 bar dotted"))],
    )
    .at(30.0)
    .assigned("note"),
    Case::of(
        "1 ms, feedback 99%",
        &[("time", Number(0.001)), ("feedback", Number(0.99))],
    ),
    Case::of(
        "Reverse, feedback 50%",
        &[("mode", Choice("Reverse")), ("feedback", Number(0.5))],
    ),
    Case::of(
        "Reverse, the hollow mark hovered",
        &[("mode", Choice("Reverse")), ("feedback", Number(0.5))],
    )
    .hovered("feedback"),
    Case::of(
        "Shimmer, the hollow mark focused",
        &[("mode", Choice("Shimmer")), ("feedback", Number(0.5))],
    )
    .focused("feedback"),
    Case::of("Spread 100%", &[("spread", Number(1.0))]),
    Case::of("60 BPM", &[]).at(60.0),
    Case::of("180 BPM", &[]).at(180.0),
    Case::of(
        "Diffuse, 4 taps, 10 ms: held at the floor",
        &[
            ("mode", Choice("Diffuse")),
            ("taps", Number(4.0)),
            ("time", Number(0.010)),
        ],
    ),
];

/// The Delay Line's cases: the ends of its time and the middle.
const DELAY_LINE: &[Case] = &[
    Case::of("Time 1.0 ms", &[("time", Number(0.001))]),
    Case::of("Time 200 ms", &[("time", Number(0.2))]),
    Case::of("Time 2.0 s", &[("time", Number(2.0))]),
];

/// The All-Pass's cases: its feedback near both ends, at half each way, and
/// at 0, so a look review sees each stem read at a half-height axis, its
/// small tail stems, and its first stem, `-feedback`, against the axis; and
/// both ends of the feedback.
const ALL_PASS: &[Case] = &[
    Case::of("Feedback 0.9", &[("feedback", Number(0.9))]),
    Case::of("Feedback 0.5", &[("feedback", Number(0.5))]),
    Case::of("Feedback 0", &[("feedback", Number(0.0))]),
    Case::of("Feedback -0.5", &[("feedback", Number(-0.5))]),
    Case::of("Feedback -0.9", &[("feedback", Number(-0.9))]),
    Case::of("Feedback -0.95", &[("feedback", Number(-0.95))]),
    Case::of("Feedback 0.95", &[("feedback", Number(0.95))]),
];

/// The Number's cases: its longest texts, at 100% and at the lowest zoom
/// of the Reduced step (68%), where the panel's text is smallest, so a look review sees whether a
/// long number fits its readout.
const NUMBER: &[Case] = &[
    Case::of("Value −1234.567", &[("show", Choice("Value"))]).holding("in", -1234.567),
    Case::of("Value −1234.567, Reduced step", &[("show", Choice("Value"))])
        .holding("in", -1234.567)
        .zoomed(READABLE_ZOOM),
    // E6, 1318.5 Hz: 0.1 per octave from middle C at 261.63 Hz.
    Case::of("Pitch in Hz 1318.5 Hz", &[("show", Choice("Pitch in Hz"))]).holding("in", 0.233_33),
    Case::of(
        "Pitch in Hz 1318.5 Hz, Reduced step",
        &[("show", Choice("Pitch in Hz"))],
    )
    .holding("in", 0.233_33)
    .zoomed(READABLE_ZOOM),
    // A peak of 1e-6 is -120 dB, the lowest level before silence.
    Case::of("Peak dB −120.0 dB", &[("show", Choice("Peak dB"))]).holding("in", 1e-6),
    Case::of("Peak dB −120.0 dB, Reduced step", &[("show", Choice("Peak dB"))])
        .holding("in", 1e-6)
        .zoomed(READABLE_ZOOM),
];

/// The cases of the module with this ID, in sheet order.
pub(super) fn of(id: &str) -> &'static [Case] {
    match id {
        "loom.fx.delay" => DELAY,
        "loom.fx.delay-line" => DELAY_LINE,
        "loom.filter.all-pass" => ALL_PASS,
        "loom.display.number" => NUMBER,
        _ => &[],
    }
}
