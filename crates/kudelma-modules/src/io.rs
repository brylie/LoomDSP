//! Modules the engine runs itself: the unit delay and the audio output.

use kudelma_core::{
    Channels, ModuleDescriptor, ModuleRole, Panel, PortDefault, PortSpec, SignalType, output_index, param_index,
};

/// `core.route.one-sample-delay`: delays its input by exactly one sample.
///
/// Put one in a feedback loop to choose where the loop's delay sits. A loop
/// without one gets a delay inserted automatically (ADR-0002). See
/// `docs/learn/feedback-loops.md`.
pub static UNIT_DELAY: ModuleDescriptor = ModuleDescriptor {
    id: "core.route.one-sample-delay",
    version: 1,
    name: "1-Sample Delay",
    category: "Route",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Delays the input by one sample. Marks where a feedback loop is broken.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "The signal to delay.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The input, one sample later.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::UnitDelay,
    panel: Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// `core.io.audio-out`: sends audio to the speakers or host.
pub static AUDIO_OUT: ModuleDescriptor = ModuleDescriptor {
    id: "core.io.audio-out",
    version: 1,
    name: "Audio Out",
    category: "I/O",
    family: kudelma_core::Family::Interface,
    description: "Sends a mono or stereo signal to the audio output, at the level you set.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "The signal to play. A mono cable plays on both sides.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Stereo,
    }],
    outputs: &[],
    params: &[kudelma_core::ParamSpec {
        name: "level",
        label: "Level",
        description: "How loud this module plays, before output safety. At 0 dB the sound is unchanged.",
        min: 0.0,
        max: 2.0,
        default: 1.0,
        // Set in decibels, kept as a linear gain, as Audio In's Gain is.
        unit: "",
        options: kudelma_core::ParamOptions::DEFAULT,
    }
    .decibels()
    .smooth(0.005)],
    role: ModuleRole::AudioOutput(Some(|config| {
        Box::new(AudioOut {
            level: kudelma_rt::Smoothed::new(
                AUDIO_OUT.params[AudioOut::LEVEL].default,
                config.sample_rate,
                AUDIO_OUT.params[AudioOut::LEVEL].options.smooth_seconds,
            ),
            frames: vec![1.0; config.max_block].into_boxed_slice(),
            len: 0,
        })
    })),
    // Its level, in the row of its one jack, so the tile stays as it was
    // (module-faces.md, The meter in a port row).
    panel: Panel::new(0, 0, &[kudelma_core::Widget::port_meter("in")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The level Audio Out plays at. The engine reads the cable itself and
/// multiplies it by [`output_level`](kudelma_core::Module::output_level), so
/// this adds no copy and no delay (output-safety.md, rule 12).
struct AudioOut {
    level: kudelma_rt::Smoothed,
    /// The level of each frame of the last call, `len` of them.
    frames: Box<[f32]>,
    len: usize,
}

impl AudioOut {
    const LEVEL: usize = param_index!(AUDIO_OUT, "level");
}

impl kudelma_core::Module for AudioOut {
    fn process(&mut self, _: &kudelma_core::ProcessContext<'_>, io: &mut kudelma_core::PortIo<'_>) {
        let level = io.param(Self::LEVEL);
        self.len = io.frames().min(self.frames.len());
        for (i, out) in self.frames[..self.len].iter_mut().enumerate() {
            *out = level.at_or(i, self.level.tick());
        }
    }

    fn output_level(&self) -> &[f32] {
        &self.frames[..self.len]
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::LEVEL {
            self.level.set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::LEVEL {
            self.level.gliding()
        } else {
            None
        }
    }

    fn reset(&mut self) {
        self.level.reset(self.level.target());
    }

    fn copy_state_from(&mut self, other: &dyn kudelma_core::Module) -> bool {
        // By hand: the frames are a buffer, and a new block fills them.
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.level.clone_from(&other.level);
        true
    }
}

/// `core.io.audio-in`: brings the selected input pair into a patch.
pub static AUDIO_IN: ModuleDescriptor = ModuleDescriptor {
    id: "core.io.audio-in",
    version: 1,
    name: "Audio In",
    category: "I/O",
    family: kudelma_core::Family::Interface,
    description: "Brings a pair of channels from the selected audio input into the patch.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The selected input pair, scaled by gain and mute.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Stereo,
    }],
    params: &[
        kudelma_core::ParamSpec {
            name: "pair",
            label: "Pair",
            description: "The input channel pair to read.",
            min: 1.0,
            max: 4.0,
            default: 1.0,
            unit: "",
            options: kudelma_core::ParamOptions::DEFAULT,
        }
        .integer()
        // The channels each pair reads, as on an interface (principle 10).
        .choices(&["1-2", "3-4", "5-6", "7-8"]),
        kudelma_core::ParamSpec {
            name: "gain",
            label: "Gain",
            description: "Scales the input level.",
            min: 0.0,
            max: 4.0,
            default: 1.0,
            // A fixed level trim, so it reads in decibels (modulation.md,
            // Parameter mapping). The value stays a linear gain.
            unit: "",
            options: kudelma_core::ParamOptions::DEFAULT,
        }
        .decibels()
        .smooth(0.005),
        kudelma_core::ParamSpec {
            name: "mute",
            label: "Mute",
            description: "Fades the input to silence.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: kudelma_core::ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
    ],
    role: ModuleRole::Dsp(|config| {
        Box::new(AudioIn {
            pair: 1,
            gain: kudelma_rt::Smoothed::new(
                AUDIO_IN.params[AudioIn::GAIN].default,
                config.sample_rate,
                AUDIO_IN.params[AudioIn::GAIN].options.smooth_seconds,
            ),
            open: kudelma_rt::Smoothed::new(1.0, config.sample_rate, 0.005),
            mute: false,
            active: false,
        })
    }),
    panel: Panel::new(
        14,
        3,
        &[
            kudelma_core::Widget::select(0, 0, "pair").wide(5),
            kudelma_core::Widget::light(5, 0, "active"),
            kudelma_core::Widget::knob(8, 0, "gain"),
            kudelma_core::Widget::toggle(11, 0, "mute").lettered("Mute").high(3),
            // After Gain and Mute, in the row of `out`.
            kudelma_core::Widget::port_meter("out"),
        ],
    ),
    displays: &[kudelma_core::DisplaySpec {
        name: "active",
        label: "Active",
        description: "Lit when the selected input pair carries sound.",
        kind: kudelma_core::DisplayKind::Level,
        range: kudelma_core::DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Input source state; the engine supplies the same frames to every instance.
#[derive(Clone)]
struct AudioIn {
    pair: usize,
    gain: kudelma_rt::Smoothed,
    open: kudelma_rt::Smoothed,
    mute: bool,
    active: bool,
}

impl AudioIn {
    const PAIR: usize = param_index!(AUDIO_IN, "pair");
    const GAIN: usize = param_index!(AUDIO_IN, "gain");
    const MUTE: usize = param_index!(AUDIO_IN, "mute");
    const OUT: usize = output_index!(AUDIO_IN, "out");
}

impl kudelma_core::Module for AudioIn {
    fn process(&mut self, ctx: &kudelma_core::ProcessContext<'_>, io: &mut kudelma_core::PortIo<'_>) {
        let pair = io.param(Self::PAIR);
        let gain = io.param(Self::GAIN);
        let mute = io.param(Self::MUTE);
        let (input, channels) = ctx.audio_input();
        let [left, right] = io.stereo_output(Self::OUT);
        self.active = false;
        for (i, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let pair = pair.map_or(i, self.pair, |value| value.round().clamp(1.0, 4.0) as usize);
            let first = (pair - 1) * 2;
            let want = mute.map_or(i, self.mute, |value| value >= 0.5);
            let open = if want { 0.0 } else { 1.0 };
            if open != self.open.target() {
                self.open.set_target(open);
            }
            let gain = gain.at_or(i, self.gain.tick()) * self.open.tick();
            if let Some(frame) = input.get(i).filter(|_| first < channels) {
                let input_left = frame[first];
                let input_right = if channels == 1 {
                    input_left
                } else {
                    frame
                        .get(first + 1)
                        .filter(|_| first + 1 < channels)
                        .copied()
                        .unwrap_or(0.0)
                };
                *left = input_left * gain;
                *right = input_right * gain;
                self.active |= input_left != 0.0 || input_right != 0.0;
            } else {
                *left = 0.0;
                *right = 0.0;
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::PAIR => self.pair = value.round().clamp(1.0, 4.0) as usize,
            Self::GAIN => self.gain.set_target(value),
            Self::MUTE => {
                self.mute = value >= 0.5;
                self.open.set_target(if self.mute { 0.0 } else { 1.0 });
            }
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::GAIN { self.gain.gliding() } else { None }
    }

    fn reset(&mut self) {
        self.gain.reset(self.gain.target());
        self.open.reset(self.open.target());
        self.active = false;
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = f32::from(self.active);
    }

    fn copy_state_from(&mut self, other: &dyn kudelma_core::Module) -> bool {
        kudelma_core::copy_state(self, other)
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &UNIT_DELAY,
    &AUDIO_OUT,
    &AUDIO_IN,
];
