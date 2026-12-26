//! Field modules: planes and spaces that a probe reads
//! (docs/design/living-systems.md). The algorithms are in
//! `kudelma_dsp::systems`; these modules add ports, parameters, and guards.

mod cells_face;

use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, StateSink,
    Widget, param_index,
};
use kudelma_dsp::systems::voronoi::{MOST_SEEDS, Voronoi as Plane, wrap};

/// One coordinate of the probe, from edge to edge of the plane.
const fn place_param(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: -1.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .signed()
}

/// `core.field.drifting-cells` (MT-MOD-09): a plane divided into cells around
/// wandering seed points, read at a probe.
pub static VORONOI: ModuleDescriptor = ModuleDescriptor {
    id: "core.field.drifting-cells",
    version: 1,
    name: "Drifting Cells",
    category: "Field",
    family: kudelma_core::Family::Modulation,
    description: "A Voronoi field: a plane divided into cells around seed points that wander. A probe reads which cell it is in \
                  and how far it is from the edge, and fires a trigger when it crosses into another cell.",
    inputs: &[
        PortSpec {
            name: "x",
            label: "X",
            signal: SignalType::Modulation,
            description: "Added to the X setting: moves the probe left and right. The plane runs from -1 to 1 and wraps, so 1 meets -1.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(-1.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "y",
            label: "Y",
            signal: SignalType::Modulation,
            description: "Added to the Y setting: moves the probe down and up. The plane runs from -1 to 1 and wraps, so 1 meets -1.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(-1.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge puts every seed point back at its start, so the cells wander the same way \
                          again. With no cable, the transport's return to bar 1 resets it.",
            default: PortDefault::TransportReset,
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "cell",
            label: "Cell",
            signal: SignalType::Modulation,
            description: "Which cell the probe is in, in steps from 0 for the first seed point to 1 for the last.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "edge",
            label: "Edge",
            signal: SignalType::Modulation,
            description: "How far the probe is from the edge of its cell: 0 on the edge, near 1 in the middle of \
                          an average cell.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "cross",
            label: "Cross",
            signal: SignalType::Gate,
            description: "Fires when the probe crosses into another cell, whether the probe moved or the cells did.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "seeds",
            label: "Seeds",
            description: "How many seed points, and so how many cells. Adding one keeps the others where they are.",
            min: 2.0,
            max: MOST_SEEDS as f32,
            default: 8.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "drift",
            label: "Drift",
            description: "How fast the seed points wander: how many new random turns each takes per second.",
            min: 0.001,
            max: 10.0,
            default: 0.05,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        place_param(
            "x",
            "X",
            "Where the probe stands, left and right. The X jack adds to it.",
        ),
        place_param("y", "Y", "Where the probe stands, down and up. The Y jack adds to it."),
        seed_param("Picks where the seed points start and how they wander. The same seed gives the same cells."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(VoronoiField::new(config))),
    panel: Panel::new(
        12,
        15,
        &[
            Widget::face(0, 0, 12, 12, &cells_face::FACE),
            Widget::knob(0, 12, "drift"),
            Widget::number(3, 12, "seeds").wide(3),
            Widget::knob(6, 12, "x"),
            Widget::knob(9, 12, "y"),
            Widget::light(0, 0, "cross").beside("cross"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "cross",
        label: "Cross",
        description: "Flashes each time the probe crosses into another cell.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Drifting Cells's streams: one lane, the seed word of its seed points.
pub(crate) const VORONOI_STREAMS: Streams = Streams::of(&VORONOI, 1).first_named("field.voronoi");

/// State for `core.field.drifting-cells`.
#[derive(Clone)]
struct VoronoiField {
    plane: Plane,
    reset: EdgeDetector,
    seeds: usize,
    drift: f32,
    /// Where the probe stands before its jacks.
    place: [f32; 2],
    sample_rate: f32,
    /// The knob's seed.
    seed: u32,
    /// The seed the seed points last came from, modulated or not.
    active: u32,
    /// The voice and side the seed points are for.
    channel: usize,
    /// Whether the probe crossed since the light last read it.
    crossed: BlockFlag,
    /// The last frame's probe on the plane and its seed count, for the face.
    shown: ([f32; 2], usize),
    /// Frames since the face was last given a picture.
    unshown: u32,
}

impl VoronoiField {
    const SEEDS: usize = param_index!(VORONOI, "seeds");
    const DRIFT: usize = param_index!(VORONOI, "drift");
    const X: usize = param_index!(VORONOI, "x");
    const Y: usize = param_index!(VORONOI, "y");
    const SEED: usize = param_index!(VORONOI, "seed");
    /// Pictures a second for the face: one for each frame of a usual screen.
    const PICTURES: f32 = 60.0;

    /// Every seed point at its start, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            plane: Plane::new(VORONOI_STREAMS.word(1, 0, 0)),
            reset: EdgeDetector::new(),
            seeds: VORONOI.params[Self::SEEDS].default as usize,
            drift: VORONOI.params[Self::DRIFT].default,
            place: [0.0; 2],
            sample_rate: config.sample_rate,
            seed: 1,
            active: 1,
            channel: 0,
            crossed: BlockFlag::default(),
            shown: ([0.0; 2], VORONOI.params[Self::SEEDS].default as usize),
            unshown: 0,
        }
    }

    /// Takes the seed points of `seed` for this voice and side.
    fn reseed(&mut self, seed: u32) {
        self.active = seed;
        self.plane.set_seed(VORONOI_STREAMS.word(seed, self.channel, 0));
    }
}

/// A seed count from a parameter value: whole, from 2 to [`MOST_SEEDS`].
fn seeds_from(value: f32) -> usize {
    if value.is_finite() {
        value.round().clamp(2.0, MOST_SEEDS as f32) as usize
    } else {
        VORONOI.params[VoronoiField::SEEDS].default as usize
    }
}

impl Module for VoronoiField {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != channel {
            self.channel = channel;
            self.reseed(self.active);
        }
        let (seeds, drift, seed) = (io.param(Self::SEEDS), io.param(Self::DRIFT), io.param(Self::SEED));
        let place = [io.param(Self::X), io.param(Self::Y)];
        let ([x, y, reset], [cell, edge, cross]) = io.split::<3, 3>();
        let frame = 1.0 / f64::from(self.sample_rate);
        for i in 0..x.len() {
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.reseed(next);
            }
            if self.reset.rising(reset[i]) {
                self.plane.reset();
            }
            let count = seeds.map_or(i, self.seeds, seeds_from);
            let drift = drift.at_or(i, self.drift);
            let drift = if drift.is_finite() {
                drift.clamp(0.001, 10.0)
            } else {
                self.drift
            };
            // A jack adds to its setting. One that is not a finite number is
            // left out.
            let along = |axis: usize, jack: f32| {
                let set = place[axis].at_or(i, self.place[axis]);
                [set, jack]
                    .into_iter()
                    .filter(|v| v.is_finite())
                    .map(f64::from)
                    .sum::<f64>()
            };
            let probe = (along(0, x[i]), along(1, y[i]));
            self.shown = ([wrap(probe.0) as f32, wrap(probe.1) as f32], count);
            let tick = self.plane.tick(probe, count, f64::from(drift) * frame);
            self.crossed.record(tick.crossed);
            cell[i] = (tick.cell as f64 / (count - 1) as f64) as f32;
            edge[i] = (tick.edge * (count as f64).sqrt()).min(1.0) as f32;
            cross[i] = trigger(tick.crossed);
        }
        self.unshown = self.unshown.saturating_add(x.len() as u32);
    }

    /// Gives the face one whole picture about 60 times a second: every seed
    /// point's place, those past Seeds not a number, then the probe. It only
    /// reads the plane, so the sound is the same without it.
    fn state_points(&mut self, sink: &mut StateSink<'_>) {
        if (self.unshown as f32) < self.sample_rate / Self::PICTURES {
            return;
        }
        self.unshown = 0;
        let (probe, count) = self.shown;
        for index in 0..MOST_SEEDS {
            let (x, y) = self.plane.place(index);
            sink.point(if index < count {
                [x as f32, y as f32]
            } else {
                [f32::NAN; 2]
            });
        }
        sink.point(probe);
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.crossed.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SEEDS => self.seeds = seeds_from(value),
            Self::DRIFT => self.drift = value,
            Self::X => self.place[0] = value,
            Self::Y => self.place[1] = value,
            Self::SEED => {
                self.seed = seed_from(value);
                self.reseed(self.seed);
            }
            _ => {}
        }
    }

    /// Every seed point back at its start (live patching spec, rule 7).
    fn reset(&mut self) {
        self.reset.reset();
        self.plane.reset();
        self.crossed.clear();
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &VORONOI,
];

#[cfg(test)]
mod tests;
