//! `test.sequence`: reads a curve and patterns.

use loom_core::{
    Channels, ChordRoot, CurvePoint, CurveSpec, DataDefault, DataKind, DataSlotSpec, FillsRole, LaneKind, Module,
    ModuleDescriptor, ModuleRole, Panel, PatternSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, roles,
};

/// Steps in each pattern slot of [`SEQUENCE`].
const STEPS: usize = 16;

/// `test.sequence`: reads a curve and patterns.
///
/// | Slot | Holds |
/// |---|---|
/// | `curve` | a curve with a `hold` marker |
/// | `shape` | a curve that wraps, and starts as a triangle |
/// | `pattern` | a lane of gates and values with attributes, a gate lane, a value lane, and a chord lane |
/// | `scale` | a gate lane with no attributes, and the first 3 steps on in a new module |
///
/// `position`, from 0 to 1, picks a point and a step. `out` is the sum of
/// the two curves' points there, and of the `hold` point. `steps` is the first
/// three lanes' step in `pattern` as one number, and the step in `scale`.
/// `chord` is the chord there as one number.
pub static SEQUENCE: ModuleDescriptor = ModuleDescriptor {
    id: "test.sequence",
    version: 1,
    name: "Test Sequence",
    category: "Test",
    family: loom_core::Family::Sources,
    description: "Reads its curves and patterns, for tests.",
    inputs: &[PortSpec {
        name: "position",
        label: "Position",
        description: "Where to read, from 0 to 1.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }],
    outputs: &[output("out"), output("steps"), output("chord")],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Sequence)),
    panel: Panel::EMPTY,
    displays: &[],
    data: &[
        slot(
            "curve",
            DataKind::Curve(CurveSpec {
                wrap: false,
                odd: false,
                markers: &["hold"],
            }),
            DataDefault::Empty,
        ),
        slot(
            "shape",
            DataKind::Curve(CurveSpec {
                wrap: true,
                odd: false,
                markers: &[],
            }),
            DataDefault::Curve(&[
                CurvePoint::new(0.0, 0.0),
                CurvePoint::new(0.5, 1.0),
                CurvePoint::new(1.0, 0.0),
            ]),
        ),
        slot(
            "pattern",
            DataKind::Pattern(PatternSpec {
                lanes: &[LaneKind::Both, LaneKind::Gates, LaneKind::Values, LaneKind::Chords],
                steps: STEPS,
                attributes: true,
            }),
            DataDefault::Empty,
        ),
        slot(
            "scale",
            DataKind::Pattern(PatternSpec {
                lanes: &[LaneKind::Gates],
                steps: STEPS,
                attributes: false,
            }),
            DataDefault::Gates(&[&[0, 1, 2]]),
        ),
    ],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// An output of [`SEQUENCE`].
const fn output(name: &'static str) -> PortSpec {
    PortSpec {
        name,
        label: name,
        description: "What the module read.",
        signal: SignalType::Audio,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// A data slot of [`SEQUENCE`].
const fn slot(name: &'static str, kind: DataKind, default: DataDefault) -> DataSlotSpec {
    DataSlotSpec {
        name,
        label: name,
        description: "Data for a test.",
        kind,
        saved: true,
        default,
    }
}

/// The module behind [`SEQUENCE`]. It has no state, so every copy is alike.
#[derive(Debug, Clone)]
struct Sequence;

impl Sequence {
    const POSITION_IN: usize = SEQUENCE.input_index("position").unwrap();
    const OUT: usize = SEQUENCE.output_index("out").unwrap();
    const STEPS_OUT: usize = SEQUENCE.output_index("steps").unwrap();
    const CHORD_OUT: usize = SEQUENCE.output_index("chord").unwrap();
    const CURVE: usize = SEQUENCE.data_index("curve").unwrap();
    const SHAPE: usize = SEQUENCE.data_index("shape").unwrap();
    const PATTERN: usize = SEQUENCE.data_index("pattern").unwrap();
    const SCALE: usize = SEQUENCE.data_index("scale").unwrap();
}

impl Module for Sequence {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (curve, shape) = (io.curve(Self::CURVE), io.curve(Self::SHAPE));
        let (pattern, scale) = (io.pattern(Self::PATTERN), io.pattern(Self::SCALE));
        let hold = curve.marker("hold").map_or(0.0, |point| curve.points()[point].y);
        for frame in 0..io.frames() {
            let position = io.input(Self::POSITION_IN)[frame].clamp(0.0, 1.0);
            let at = |curve: &loom_core::Curve| {
                let last = curve.points().len() - 1;
                curve.points()[(position * last as f32).round() as usize].y
            };
            io.output(Self::OUT)[frame] = at(curve) + at(shape) + hold;

            let step = ((position * STEPS as f32) as usize).min(STEPS - 1);
            let one = |lane| {
                let step = pattern.step(lane, step);
                let gates = f32::from(u8::from(step.on)) + f32::from(u8::from(step.accent)) * 2.0;
                gates + step.value * 4.0 + (1.0 - step.chance) * 8.0 + f32::from(step.repeat - 1) * 16.0
            };
            let scale = f32::from(u8::from(scale.step(0, step).on));
            io.output(Self::STEPS_OUT)[frame] = one(0) + one(1) * 100.0 + one(2) * 10_000.0 + scale * 0.125;

            io.output(Self::CHORD_OUT)[frame] = pattern.chord(3, step).map_or(0.0, |chord| {
                let root = match chord.root {
                    ChordRoot::Name(name) => f32::from(name.class()),
                    ChordRoot::Degree(degree) => f32::from(degree) * 100.0,
                    // A chord this build does not know is silent.
                    ChordRoot::Unknown(_) => return 0.0,
                };
                let Some(notes) = chord.shape.notes() else { return 0.0 };
                let voicing = chord.inversion.map_or(0.0, |inversion| f32::from(inversion) + 1.0);
                root + notes as f32 * 1_000.0 + voicing * 10_000.0
            });
        }
    }
}
