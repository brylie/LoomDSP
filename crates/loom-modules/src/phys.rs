//! Physics modules: simulated bodies that fall, bounce, and wander
//! (docs/design/living-systems.md). The algorithms are in
//! `loom_dsp::systems`; these modules add ports, parameters, and guards.

use crate::rand::{BROWNIAN_STREAM, seed_from, seed_param, stream};
use loom_core::signal::{EdgeDetector, trigger};
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, TriggerFlag, Widget,
};
use loom_dsp::systems::bounce::Bounce as Ball;
use loom_dsp::systems::brownian::{Brownian as Particle, Settings};

/// The shortest arc Bounce takes, in seconds. A shorter one would be a
/// buzz, so the ball rests instead (living-systems.md, Bounce).
const SHORTEST_ARC: f64 = 0.002;

/// `loom.phys.bounce` (MT-MOD-05): a ball that keeps a share of its height
/// at each bounce, so its bounces speed up by a steady ratio and settle.
pub static BOUNCE: ModuleDescriptor = ModuleDescriptor {
    id: "loom.phys.bounce",
    version: 1,
    name: "Bounce",
    category: "Physics",
    family: loom_core::Family::Modulation,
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
        9,
        3,
        &[
            Widget::knob(0, 0, "fall"),
            Widget::knob(3, 0, "keep"),
            Widget::light(6, 0, "landed").beside_knobs(),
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

/// State for `loom.phys.bounce`.
#[derive(Clone)]
struct Bounce {
    ball: Ball,
    drop: EdgeDetector,
    fall: f32,
    keep: f32,
    sample_rate: f32,
    /// Whether the ball landed since the light last read it.
    landed: TriggerFlag,
}

impl Bounce {
    const FALL: usize = BOUNCE.param_index("fall").unwrap();
    const KEEP: usize = BOUNCE.param_index("keep").unwrap();

    /// A ball at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            ball: Ball::new(),
            drop: EdgeDetector::new(),
            fall: BOUNCE.params[Self::FALL].default,
            keep: BOUNCE.params[Self::KEEP].default,
            sample_rate: config.sample_rate,
            landed: TriggerFlag::default(),
        }
    }
}

impl Module for Bounce {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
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

/// `loom.phys.brownian` (MT-MOD-08): a particle in a box that wanders
/// smoothly, pushed at random and slowed by drag.
pub static BROWNIAN: ModuleDescriptor = ModuleDescriptor {
    id: "loom.phys.brownian",
    version: 1,
    name: "Brownian",
    category: "Physics",
    family: loom_core::Family::Modulation,
    description: "A particle that wanders smoothly between two walls: random pushes move it, and drag slows it. \
                  The seed makes it repeatable.",
    inputs: &[PortSpec {
        name: "reset",
        label: "Reset",
        signal: SignalType::Gate,
        description: "A rising edge puts the particle back in the middle, at rest, and starts its pushes again \
                      from the seed.",
        default: PortDefault::Value(0.0),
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

/// State for `loom.phys.brownian`.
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
    const SPEED: usize = BROWNIAN.param_index("speed").unwrap();
    const GLIDE: usize = BROWNIAN.param_index("glide").unwrap();
    const SEED: usize = BROWNIAN.param_index("seed").unwrap();

    /// A particle at rest in the middle, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let (speed, glide) = (
            BROWNIAN.params[Self::SPEED].default,
            BROWNIAN.params[Self::GLIDE].default,
        );
        Self {
            particle: Particle::new(stream(1, 0, BROWNIAN_STREAM)),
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
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != channel {
            self.channel = channel;
            self.particle.reseed(stream(self.active, channel, BROWNIAN_STREAM));
        }
        let (speed, glide, seed) = (io.param(Self::SPEED), io.param(Self::GLIDE), io.param(Self::SEED));
        let ([reset], [position, velocity]) = io.split::<1, 2>();
        for i in 0..reset.len() {
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.active = next;
                self.particle.reseed(stream(next, self.channel, BROWNIAN_STREAM));
            }
            if self.reset.rising(reset[i]) {
                self.particle
                    .restart(stream(self.active, self.channel, BROWNIAN_STREAM));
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
                self.particle.reseed(stream(self.seed, self.channel, BROWNIAN_STREAM));
            }
            _ => {}
        }
    }

    /// Back to rest in the middle, with the pushes from the seed (live
    /// patching spec, rule 7).
    fn reset(&mut self) {
        self.reset.reset();
        self.particle
            .restart(stream(self.active, self.channel, BROWNIAN_STREAM));
    }
}

#[cfg(test)]
mod tests;
