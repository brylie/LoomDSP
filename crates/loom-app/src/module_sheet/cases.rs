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
        }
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

/// The Delay's cases: the taps face's combinations (module-faces.md, The
/// taps face, Acceptance criteria).
const DELAY: &[Case] = &[
    Case::of(
        "Tape, feedback 50%",
        &[("mode", Choice("Tape")), ("feedback", Number(50.0))],
    ),
    Case::of(
        "4 taps, feedback 25%",
        &[("taps", Number(4.0)), ("feedback", Number(25.0))],
    ),
    Case::of(
        "Notes, 1 bar dotted at 30 BPM: held at 8.0 s, the band from an LFO on Note",
        &[("time_mode", Choice("Notes")), ("time_note", Choice("1 bar dotted"))],
    )
    .at(30.0)
    .assigned("time_note"),
    Case::of(
        "1 ms, feedback 99%",
        &[("time", Number(0.001)), ("feedback", Number(99.0))],
    ),
    Case::of(
        "Reverse, feedback 50%",
        &[("mode", Choice("Reverse")), ("feedback", Number(50.0))],
    ),
    Case::of(
        "Reverse, the hollow mark hovered",
        &[("mode", Choice("Reverse")), ("feedback", Number(50.0))],
    )
    .hovered("feedback"),
    Case::of(
        "Shimmer, the hollow mark focused",
        &[("mode", Choice("Shimmer")), ("feedback", Number(50.0))],
    )
    .focused("feedback"),
    Case::of("Spread 100%", &[("spread", Number(100.0))]),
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

/// The All-Pass's cases: its gain near both ends, at half each way, and at
/// 0, so a look review sees each stem read at a half-height axis, its
/// small tail stems, and its first stem, `-gain`, against the axis; and
/// both ends of the gain.
const ALL_PASS: &[Case] = &[
    Case::of("Gain 0.9", &[("gain", Number(0.9))]),
    Case::of("Gain 0.5", &[("gain", Number(0.5))]),
    Case::of("Gain 0", &[("gain", Number(0.0))]),
    Case::of("Gain -0.5", &[("gain", Number(-0.5))]),
    Case::of("Gain -0.9", &[("gain", Number(-0.9))]),
    Case::of("Gain -0.95", &[("gain", Number(-0.95))]),
    Case::of("Gain 0.95", &[("gain", Number(0.95))]),
];

/// The cases of the module with this ID, in sheet order.
pub(super) fn of(id: &str) -> &'static [Case] {
    match id {
        "loom.fx.delay" => DELAY,
        "loom.fx.delay-line" => DELAY_LINE,
        "loom.filter.allpass" => ALL_PASS,
        _ => &[],
    }
}
