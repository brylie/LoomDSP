//! Scale and Tuning (MT-PITCH-03): the patch's one tuning and up to eight
//! scales, and which scale is active (`docs/design/scale-and-tuning.md`).
//!
//! The module chooses the active scale on each frame and gives its index on
//! `scale`. The compiler builds the patch's tables from the module's
//! parameters and data ([`tables`]), and runs every module that follows the
//! patch scale after this one (the follow edge), so a key change reaches
//! them on the trigger's sample. Explainer:
//! `docs/learn/equal-divisions-and-just-intonation.md`.

use kudelma_core::scale::{BuiltIn, MAX_SCALES, Scale, ScaleSet, Tuning};
use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    Channels, DataDefault, DataKind, DataSlotSpec, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, LaneKind,
    Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PatternSpec, PortDefault, PortIo, PortSpec,
    ProcessContext, ScaleTables, SignalType, SlotData, Widget, data_index, output_index, param_index,
};
use kudelma_dsp::phase::fraction;

use super::{CLASSES, EVERY_CLASS};

/// Every lane of the `scales` slot starts chromatic.
static EVERY_LANE: [&[usize]; MAX_SCALES] = [&EVERY_CLASS; MAX_SCALES];

/// A root parameter, `root1` to `root8`.
const fn root(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: (CLASSES - 1) as f32,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .shapes_graph()
}

/// The layout of `core.pitch.scale`, without its role.
static SCALE_LAYOUT: ModuleDescriptor = ModuleDescriptor {
    id: kudelma_core::SCALE_MODULE,
    version: 1,
    name: "Scale and Tuning",
    category: "Pitch",
    family: kudelma_core::Family::NotesAndPitch,
    description: "Holds the patch's tuning and up to eight scales, and switches the active scale on a trigger. Pitch modules that follow the patch scale use the new scale on the same sample.",
    inputs: &[
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "In Step mode, each rising edge moves to the next scale, and after the last back to the first. The first after the start or a reset stays on scale 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "select",
            label: "Select",
            signal: SignalType::Modulation,
            description: "In Select mode, picks the scale. 0 is the first. With N scales, 1 / N is the second, and so on.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "In Step mode, a rising edge goes back to the first scale, and the next trigger stays there, even on the same sample. With no cable, the transport's return to bar 1 resets it.",
            default: PortDefault::TransportReset,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "root",
            label: "Root",
            signal: SignalType::Pitch,
            description: "The pitch of the active scale's root in the octave from middle C up.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "changed",
            label: "Changed",
            signal: SignalType::Gate,
            description: "Gives a one-sample pulse when the active scale changes.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "scale",
            label: "Scale",
            signal: SignalType::Modulation,
            description: "The active scale, as a phase. 0 is the first. With N scales, 1 / N is the second, and so on. A Selector with N inputs picks the one of the same number.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "tuning",
            label: "Tuning",
            description: "How the octave is divided. Equal steps, or a just set: ratios of small whole numbers, pure in one key (5-limit or 7-limit). Imported plays a Scala file; import one in the inspector first.",
            min: 0.0,
            max: IMPORTED as f32,
            default: 2.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shapes_graph()
        .choices(&[
            "5 equal",
            "7 equal",
            "12 equal",
            "17 equal",
            "19 equal",
            "22 equal",
            "24 equal",
            "31 equal",
            "41 equal",
            "53 equal",
            "Just 5-limit",
            "Just 7-limit",
            "Imported",
        ]),
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Step: each rising edge at Trigger moves to the next scale. Select: the Select input picks the scale.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Step", "Select"]),
        ParamSpec {
            name: "scales",
            label: "Scales",
            description: "How many of the eight stored scales the module switches between.",
            min: 1.0,
            max: MAX_SCALES as f32,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shapes_graph(),
        root(
            "root1",
            "Root 1",
            "The first note of scale 1, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step.",
        ),
        root(
            "root2",
            "Root 2",
            "The first note of scale 2, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step.",
        ),
        root(
            "root3",
            "Root 3",
            "The first note of scale 3, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step.",
        ),
        root(
            "root4",
            "Root 4",
            "The first note of scale 4, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step.",
        ),
        root(
            "root5",
            "Root 5",
            "The first note of scale 5, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step.",
        ),
        root(
            "root6",
            "Root 6",
            "The first note of scale 6, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step.",
        ),
        root(
            "root7",
            "Root 7",
            "The first note of scale 7, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step.",
        ),
        root(
            "root8",
            "Root 8",
            "The first note of scale 8, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step.",
        ),
    ],
    role: ModuleRole::Dsp(|_| Box::new(ScaleModule::new())),
    panel: Panel::new(14, 14, &[
            Widget::select(0, 0, "tuning").wide(14),
            Widget::grid(0, 3, "scales", &SCALES_GRID),
            Widget::two_way(0, 11, "mode").wide(7),
            Widget::number(9, 11, "scales"),
        ]),
    displays: &[DisplaySpec {
        name: "active",
        label: "Scale",
        description: "The active scale, from 1 to 8.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 1.0,
            max: MAX_SCALES as f32,
            unit: "",
            format: DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    }],
    data: &[
        DataSlotSpec {
            name: "scales",
            label: "Scale notes",
            description: "The eight scales, one lane each, with one cell per step of the tuning. A cell that is on puts that step in the scale. Every scale starts with every note on.",
            kind: DataKind::Pattern(PatternSpec {
                lanes: &[LaneKind::Gates; MAX_SCALES],
                steps: CLASSES,
                attributes: false,
            }),
            saved: true,
            default: DataDefault::Gates(&EVERY_LANE),
            shown_when: None,
        },
        DataSlotSpec {
            name: "tuning",
            label: "Tuning file",
            description: "A tuning imported from a Scala file, played when Tuning is Imported.",
            kind: DataKind::Tuning,
            saved: true,
            default: DataDefault::Empty,
            shown_when: None,
        },
    ],
    roles: &[],
};

/// The notes of the active scale, with its root.
static SCALES_GRID: kudelma_core::GridSpec = kudelma_core::GridSpec::keys(&[
    kudelma_core::GridLane::new("Scale").root("root1"),
    kudelma_core::GridLane::new("Scale").root("root2"),
    kudelma_core::GridLane::new("Scale").root("root3"),
    kudelma_core::GridLane::new("Scale").root("root4"),
    kudelma_core::GridLane::new("Scale").root("root5"),
    kudelma_core::GridLane::new("Scale").root("root6"),
    kudelma_core::GridLane::new("Scale").root("root7"),
    kudelma_core::GridLane::new("Scale").root("root8"),
])
.one_of("active", "scales")
.empty("Pitch quantisers that follow it pass pitch through unchanged.");

/// `core.pitch.scale`: the patch's tuning and scales.
pub static SCALE: ModuleDescriptor = ModuleDescriptor {
    role: ModuleRole::Scale {
        create: SCALE_LAYOUT.role.factory().unwrap(),
        output: output_index!(SCALE_LAYOUT, "scale"),
        tables,
    },
    ..SCALE_LAYOUT
};

/// The `tuning` choice that plays the imported tuning: the one after the
/// built-in tunings.
pub const IMPORTED: usize = BuiltIn::ALL.len();

/// Parameter indices.
const TUNING: usize = param_index!(SCALE, "tuning");
const MODE: usize = param_index!(SCALE, "mode");
const SCALES: usize = param_index!(SCALE, "scales");
/// The root of each scale, `root1` to `root8`, each looked up by name.
const ROOTS: [usize; MAX_SCALES] = [
    param_index!(SCALE, "root1"),
    param_index!(SCALE, "root2"),
    param_index!(SCALE, "root3"),
    param_index!(SCALE, "root4"),
    param_index!(SCALE, "root5"),
    param_index!(SCALE, "root6"),
    param_index!(SCALE, "root7"),
    param_index!(SCALE, "root8"),
];

/// The `scales` data slot.
const SCALES_DATA: usize = data_index!(SCALE, "scales");
/// The `tuning` data slot.
const TUNING_DATA: usize = data_index!(SCALE, "tuning");

/// A whole-number parameter as an index from 0 to `last`. NaN gives 0.
fn whole(value: f32, last: usize) -> usize {
    (value.round().max(0.0) as usize).min(last)
}

/// The patch's tables from the module's parameter values and data, on the
/// control thread. A root past the tuning's last step is held to it
/// (scale-and-tuning.md, `root1` to `root8`). Imported plays the `tuning`
/// slot's tuning, or 12 equal while it holds none.
pub(crate) fn tables(params: &[f32], data: &[SlotData]) -> ScaleTables {
    let param = |index: usize| {
        params
            .get(index)
            .copied()
            .unwrap_or_else(|| SCALE.params[index].default)
    };
    let tuning = match BuiltIn::ALL.get(whole(param(TUNING), IMPORTED)) {
        Some(built_in) => built_in.tuning(),
        // Imported, with nothing imported yet, plays 12 equal
        // (scale-and-tuning.md, Import).
        None => data
            .get(TUNING_DATA)
            .and_then(SlotData::tuning)
            .map_or(Tuning::EQUAL_12, |imported| imported.tuning()),
    };
    let count = whole(param(SCALES), MAX_SCALES).max(1);
    let pattern = match data.get(SCALES_DATA) {
        Some(SlotData::Pattern(pattern)) => Some(&**pattern),
        _ => None,
    };
    let mut scales = [Scale::CHROMATIC; MAX_SCALES];
    for (lane, scale) in scales.iter_mut().enumerate().take(count) {
        let classes = (0..CLASSES).fold(0u64, |bits, class| {
            // The slot at its default is every class in.
            let on = pattern.is_none_or(|pattern| pattern.step(lane, class).on);
            bits | (u64::from(on) << class)
        });
        let root = whole(param(ROOTS[lane]), tuning.count() - 1);
        *scale = Scale::new(root as u8, classes).fit(tuning.count());
    }
    ScaleTables {
        tuning,
        scales: ScaleSet::new(&scales[..count]).unwrap_or(ScaleSet::CHROMATIC),
    }
}

/// State for `core.pitch.scale`.
#[derive(Clone)]
struct ScaleModule {
    /// Select mode, rather than Step.
    select: bool,
    /// The active scale, from 0.
    active: usize,
    /// True after the start or a reset, until the next Next, which stays on
    /// scale 1 so a trigger that arrives after a reset plays it (clock.md and
    /// arrangement.md: after a reset, the first trigger plays the first step).
    waiting: bool,
    next_in: EdgeDetector,
    reset_in: EdgeDetector,
}

impl ScaleModule {
    fn new() -> Self {
        Self {
            select: false,
            active: 0,
            waiting: true,
            next_in: EdgeDetector::new(),
            reset_in: EdgeDetector::new(),
        }
    }
}

impl Module for ScaleModule {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let tables = ctx.scale_tables();
        let count = tables.scales.count();
        let mode = io.param(MODE);
        let ([next, select, reset], [root, changed, scale]) = io.split::<3, 3>();
        for i in 0..scale.len() {
            let before = self.active;
            let selecting = mode.map_or(i, self.select, |value| value >= 0.5);
            // Both edges are read on every frame, so a mode change finds them
            // in step.
            let stepped = self.next_in.rising(next[i]);
            let reset_now = self.reset_in.rising(reset[i]);
            if selecting {
                // `floor(select × scales)`, held to the scales; NaN gives the
                // first.
                let value = select[i] * count as f32;
                self.active = if value.is_nan() || value < 0.0 {
                    0
                } else {
                    (value as usize).min(count - 1)
                };
            } else if reset_now || stepped {
                // Reset comes before a Next on the same sample, so that Next
                // is the first after it and stays on scale 1.
                if reset_now {
                    self.active = 0;
                    self.waiting = true;
                }
                if stepped && !std::mem::take(&mut self.waiting) {
                    self.active = (self.active + 1) % count;
                }
            } else {
                // `scales` turned down below the active one.
                self.active = self.active.min(count - 1);
            }
            let view = tables.view(self.active);
            root[i] = view.tuning.pitch_of(view.scale.root(), 0);
            changed[i] = trigger(self.active != before);
            // A phase, so it reads as "which one of N" the way a Selector's
            // `select` does; `fraction` keeps `floor(x × N)` on the scale.
            scale[i] = fraction(self.active as u64, count as u64);
        }
    }

    /// The active scale, counted from 1 as the panel names the scales.
    fn displays(&self, values: &mut [f32]) {
        values[0] = (self.active + 1) as f32;
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == MODE {
            self.select = value >= 0.5;
        }
    }

    fn reset(&mut self) {
        self.active = 0;
        self.waiting = true;
        self.next_in.reset();
        self.reset_in.reset();
    }
}

#[cfg(test)]
mod tests;
