//! Physics modules: simulated bodies that fall, bounce, swing, and wander
//! (docs/design/living-systems.md). The algorithms are in
//! `kudelma_dsp::systems`; these modules add ports, parameters, and guards.

use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget,
    param_index,
};
use kudelma_dsp::systems::bounce::Bounce as Ball;
use kudelma_dsp::systems::brownian::{Brownian as Particle, Settings};
use kudelma_dsp::systems::flow::Stepper;
use kudelma_dsp::systems::pendulum::{self, DoublePendulum, STEPS_PER_SWING};

/// How many slow swings Pendulum's scope shows: enough for the tip's path to
/// show how it tumbles (living-systems.md, Pendulum, rule 6).
const SCOPE_SWINGS: u16 = 4;

/// The shortest arc Bounce takes, in seconds. A shorter one would be a
/// buzz, so the ball rests instead (living-systems.md, Bounce).
const SHORTEST_ARC: f64 = 0.002;

/// `core.phys.bounce` (MT-MOD-05): a ball that keeps a share of its height
/// at each bounce, so its bounces speed up by a steady ratio and settle.
pub static BOUNCE: ModuleDescriptor = ModuleDescriptor {
    id: "core.phys.bounce",
    version: 1,
    name: "Bounce",
    category: "Physics",
    family: kudelma_core::Family::Modulation,
    description: "A ball that keeps a share of its height at each bounce. Its bounces come faster and faster until it rests.",
    inputs: &[PortSpec {
        name: "drop",
        label: "Drop",
        signal: SignalType::Gate,
        description: "A rising edge drops the ball from the top, even in the middle of a bounce. With no cable, \
                      starting the transport drops it.",
        default: PortDefault::Playing,
        range: PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[
        PortSpec {
            name: "height",
            label: "Height",
            signal: SignalType::Modulation,
            description: "The ball's height, from 1 at the top to 0 on the floor.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "bounce",
            label: "Bounce",
            signal: SignalType::Gate,
            description: "Fires each time the ball hits the floor.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "end",
            label: "End",
            signal: SignalType::Gate,
            description: "Fires once when the ball comes to rest.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "fall",
            label: "Fall",
            description: "How long the first fall from the top takes. Each arc after it is shorter.",
            min: 0.01,
            max: 10.0,
            default: 0.5,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "keep",
            label: "Keep",
            description: "At 60% each bounce reaches 60% of the last height. Each arc then lasts the square root \
                          of that share of the one before, so the bounces come faster.",
            min: 0.0,
            max: 0.95,
            default: 0.6,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Bounce::new(config))),
    panel: Panel::new(
        6,
        3,
        &[
            Widget::knob(0, 0, "fall"),
            Widget::knob(3, 0, "keep"),
            Widget::light(0, 0, "landed").beside("bounce"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "landed",
        label: "Landed",
        description: "Flashes each time the ball lands.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// State for `core.phys.bounce`.
#[derive(Clone)]
struct Bounce {
    ball: Ball,
    drop: EdgeDetector,
    fall: f32,
    keep: f32,
    sample_rate: f32,
    /// Whether the ball landed since the light last read it.
    landed: BlockFlag,
}

impl Bounce {
    const FALL: usize = param_index!(BOUNCE, "fall");
    const KEEP: usize = param_index!(BOUNCE, "keep");

    /// A ball at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            ball: Ball::new(),
            drop: EdgeDetector::new(),
            fall: BOUNCE.params[Self::FALL].default,
            keep: BOUNCE.params[Self::KEEP].default,
            sample_rate: config.sample_rate,
            landed: BlockFlag::default(),
        }
    }
}

impl Module for Bounce {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (fall, keep) = (io.param(Self::FALL), io.param(Self::KEEP));
        let ([drop], [height, bounce, end]) = io.split::<1, 3>();
        let rate = f64::from(self.sample_rate);
        for i in 0..drop.len() {
            if self.drop.rising(drop[i]) {
                self.ball.release();
            }
            let fall = f64::from(fall.at_or(i, self.fall)).clamp(0.01, 10.0);
            let keep = f64::from(keep.at_or(i, self.keep)).clamp(0.0, 0.95);
            let tick = self.ball.tick(1.0 / (fall * rate), keep, SHORTEST_ARC / fall);
            self.landed.record(tick.landed);
            height[i] = tick.height as f32;
            bounce[i] = trigger(tick.landed);
            end[i] = trigger(tick.settled);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.landed.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::FALL => self.fall = value,
            Self::KEEP => self.keep = value,
            _ => {}
        }
    }

    /// At rest on the floor (live patching spec, rule 7).
    fn reset(&mut self) {
        self.ball.reset();
        self.drop.reset();
        self.landed.clear();
    }
}

/// A port of Pendulum's: one of its two angles as a phase.
const fn angle_port(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Phase,
        description,
        default: PortDefault::Value(0.5),
        range: PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }
}

/// A port of Pendulum's: one of the tip's two coordinates.
const fn tip_port(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Modulation,
        description,
        default: PortDefault::Value(0.0),
        range: PortRange::Span(-1.0, 1.0),
        channels: Channels::PerChannel,
    }
}

/// `core.phys.pendulum` (MT-MOD-07): a double pendulum. Released low it
/// swings almost regularly; released high it tumbles, and never repeats.
pub static PENDULUM: ModuleDescriptor = ModuleDescriptor {
    id: "core.phys.pendulum",
    version: 1,
    name: "Pendulum",
    category: "Physics",
    family: kudelma_core::Family::Modulation,
    description: "Two arms hinged end to end, swinging under gravity. Released low they swing almost regularly; \
                  released high they tumble and never repeat.",
    inputs: &[PortSpec {
        name: "release",
        label: "Release",
        signal: SignalType::Gate,
        description: "A rising edge lifts both arms by the Lift and lets go, even mid-swing. With no cable, \
                      starting the transport releases them.",
        default: PortDefault::Playing,
        range: PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[
        angle_port(
            "angle1",
            "Angle 1",
            "The inner arm's angle as a phase: 0.5 hangs straight down, and 0 and 1 meet at the top.",
        ),
        angle_port(
            "angle2",
            "Angle 2",
            "The outer arm's angle as a phase: 0.5 hangs straight down, and 0 and 1 meet at the top.",
        ),
        tip_port(
            "x",
            "X",
            "Where the tip is across, from -1 at the left to 1 at the right.",
        ),
        tip_port(
            "y",
            "Y",
            "How high the tip is, from -1 hanging straight down to 1 straight up.",
        ),
    ],
    params: &[
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "How many small, slow swings it makes per second. A tumble takes its own time on top.",
            min: 0.01,
            max: 10.0,
            default: 0.5,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "lift",
            label: "Lift",
            description: "How high the arms are lifted before they are let go, as a share of a half turn. Low swings almost regularly; high \
                          tumbles. At 100% they start straight up and tip off at once.",
            min: 0.0,
            max: 1.0,
            default: 0.75,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "friction",
            label: "Friction",
            description: "How fast the swing dies away. At 0 it swings for ever; at 100% a small swing loses \
                          98% of its size each swing.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Pendulum::new(config))),
    panel: Panel::new(9, 9, &[
            Widget::xy_scope(0, 0, "x", "y")
                .trail_cycles("rate", SCOPE_SWINGS)
                .captioned("")
                .wide(9),
            Widget::knob(0, 6, "rate"),
            Widget::knob(3, 6, "lift"),
            Widget::knob(6, 6, "friction"),
        ]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for `core.phys.pendulum`.
#[derive(Clone)]
struct Pendulum {
    swing: Stepper<4>,
    release: EdgeDetector,
    rate: f32,
    lift: f32,
    friction: f32,
    sample_rate: f32,
}

impl Pendulum {
    const RATE: usize = param_index!(PENDULUM, "rate");
    const LIFT: usize = param_index!(PENDULUM, "lift");
    const FRICTION: usize = param_index!(PENDULUM, "friction");

    /// Hanging at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            swing: Stepper::new([0.0; 4]),
            release: EdgeDetector::new(),
            rate: PENDULUM.params[Self::RATE].default,
            lift: PENDULUM.params[Self::LIFT].default,
            friction: PENDULUM.params[Self::FRICTION].default,
            sample_rate: config.sample_rate,
        }
    }
}

impl Module for Pendulum {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (rate, lift, friction) = (io.param(Self::RATE), io.param(Self::LIFT), io.param(Self::FRICTION));
        let ([release], [angle1, angle2, x, y]) = io.split::<1, 4>();
        let per_frame = STEPS_PER_SWING / f64::from(self.sample_rate);
        for i in 0..release.len() {
            if self.release.rising(release[i]) {
                let lift = f64::from(lift.at_or(i, self.lift));
                self.swing = Stepper::new(pendulum::release(lift));
            }
            let rate = f64::from(rate.at_or(i, self.rate)).clamp(0.01, 10.0);
            let friction = f64::from(friction.at_or(i, self.friction)).clamp(0.0, 1.0);
            let flow = DoublePendulum { friction };
            let state = self.swing.advance(&flow, pendulum::STEP, rate * per_frame);
            let (tip_x, tip_y) = pendulum::tip(&state);
            angle1[i] = pendulum::phase(state[0]) as f32;
            angle2[i] = pendulum::phase(state[1]) as f32;
            x[i] = tip_x as f32;
            y[i] = tip_y as f32;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::RATE => self.rate = value,
            Self::LIFT => self.lift = value,
            Self::FRICTION => self.friction = value,
            _ => {}
        }
    }

    /// Hanging at rest (live patching spec, rule 7).
    fn reset(&mut self) {
        self.swing = Stepper::new([0.0; 4]);
        self.release.reset();
    }
}

/// `core.phys.wandering-particle` (MT-MOD-08): a particle in a box that wanders
/// smoothly, pushed at random and slowed by drag.
pub static BROWNIAN: ModuleDescriptor = ModuleDescriptor {
    id: "core.phys.wandering-particle",
    version: 1,
    name: "Wandering Particle",
    category: "Physics",
    family: kudelma_core::Family::Modulation,
    description: "Brownian motion: a particle that wanders smoothly between two walls: random pushes move it, and drag slows it. \
                  The seed makes it repeatable.",
    inputs: &[PortSpec {
        name: "reset",
        label: "Reset",
        signal: SignalType::Gate,
        description: "A rising edge puts the particle back in the middle, at rest, and starts its pushes again \
                      from the seed. With no cable, the transport's return to bar 1 resets it.",
        default: PortDefault::TransportReset,
        range: PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[
        PortSpec {
            name: "position",
            label: "Position",
            signal: SignalType::Modulation,
            description: "Where the particle is, from -1 to 1. The walls turn it back at both ends.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "velocity",
            label: "Velocity",
            signal: SignalType::Modulation,
            description: "How fast the particle moves and which way, above 0 while it rises. 1/3 is moving at \
                          Speed, and 1 is three times Speed or faster.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "speed",
            label: "Speed",
            description: "How fast the particle typically moves, in units of position per second. The box is 2 \
                          units wide.",
            min: 0.01,
            max: 10.0,
            default: 0.2,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "glide",
            label: "Glide",
            description: "How long a direction lasts before drag and new pushes turn it. Short is jittery, long \
                          sweeps.",
            min: 0.01,
            max: 10.0,
            default: 0.5,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        seed_param("Picks the pushes. The same seed gives the same path."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Brownian::new(config))),
    panel: Panel::new(6, 3, &[Widget::knob(0, 0, "speed"), Widget::knob(3, 0, "glide")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Wandering Particle's streams: one lane, its pushes.
pub(crate) const BROWNIAN_STREAMS: Streams = Streams::of(&BROWNIAN, 1).first_named("phys.brownian");

/// State for `core.phys.wandering-particle`.
#[derive(Clone)]
struct Brownian {
    particle: Particle,
    settings: Settings,
    reset: EdgeDetector,
    speed: f32,
    glide: f32,
    /// The speed and glide that `settings` holds.
    made_for: (f32, f32),
    sample_rate: f32,
    /// The knob's seed.
    seed: u32,
    /// The seed the stream last started from, modulated or not.
    active: u32,
    /// The voice and side the stream last started for.
    channel: usize,
}

impl Brownian {
    const SPEED: usize = param_index!(BROWNIAN, "speed");
    const GLIDE: usize = param_index!(BROWNIAN, "glide");
    const SEED: usize = param_index!(BROWNIAN, "seed");

    /// A particle at rest in the middle, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let (speed, glide) = (
            BROWNIAN.params[Self::SPEED].default,
            BROWNIAN.params[Self::GLIDE].default,
        );
        Self {
            particle: Particle::new(BROWNIAN_STREAMS.rng(1, 0, 0)),
            settings: Settings::new(f64::from(speed), f64::from(glide), config.sample_rate),
            reset: EdgeDetector::new(),
            speed,
            glide,
            made_for: (speed, glide),
            sample_rate: config.sample_rate,
            seed: 1,
            active: 1,
            channel: 0,
        }
    }
}

impl Module for Brownian {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != channel {
            self.channel = channel;
            self.particle.reseed(BROWNIAN_STREAMS.rng(self.active, channel, 0));
        }
        let (speed, glide, seed) = (io.param(Self::SPEED), io.param(Self::GLIDE), io.param(Self::SEED));
        let ([reset], [position, velocity]) = io.split::<1, 2>();
        for i in 0..reset.len() {
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.active = next;
                self.particle.reseed(BROWNIAN_STREAMS.rng(next, self.channel, 0));
            }
            if self.reset.rising(reset[i]) {
                self.particle
                    .restart(BROWNIAN_STREAMS.rng(self.active, self.channel, 0));
            }
            let now = (
                speed.at_or(i, self.speed).clamp(0.01, 10.0),
                glide.at_or(i, self.glide).clamp(0.01, 10.0),
            );
            if now != self.made_for {
                self.made_for = now;
                self.settings = Settings::new(f64::from(now.0), f64::from(now.1), self.sample_rate);
            }
            let (place, moving) = self.particle.tick(&self.settings);
            position[i] = place as f32;
            velocity[i] = (moving / (3.0 * f64::from(now.0))).clamp(-1.0, 1.0) as f32;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SPEED => self.speed = value,
            Self::GLIDE => self.glide = value,
            Self::SEED => {
                self.seed = seed_from(value);
                self.active = self.seed;
                self.particle.reseed(BROWNIAN_STREAMS.rng(self.seed, self.channel, 0));
            }
            _ => {}
        }
    }

    /// Back to rest in the middle, with the pushes from the seed (live
    /// patching spec, rule 7).
    fn reset(&mut self) {
        self.reset.reset();
        self.particle
            .restart(BROWNIAN_STREAMS.rng(self.active, self.channel, 0));
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &BOUNCE,
    &BROWNIAN,
    &PENDULUM,
];

#[cfg(test)]
mod tests;
