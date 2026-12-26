//! Mixing (MT-MIX-01, MT-MIX-02, FR-LIB-05): the Mixer and the Stereo
//! Mixer share their strips (`Strips`) and their sum (`Sum`).
//!
//! Spec: `docs/design/p1-modules.md`, Mixing and shaping.

use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, Param, ParamOptions, ParamSpec, PortDefault,
    PortIo, PortSpec, ProcessContext, SignalType, Widget, input_index, output_index, param_index,
};
use kudelma_rt::Smoothed;
use std::f32::consts::FRAC_PI_2;

/// One audio input of the mixer.
const fn mixer_input(name: &'static str, label: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Audio,
        description: "A signal to mix. Each side of a stereo cable is mixed on its own.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// One level knob of the mixer.
const fn mixer_level(name: &'static str, label: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description: "How loud this input is in the mix.",
        min: 0.0,
        max: 2.0,
        default: 1.0,
        // The fader mapping writes the dB in its text. The value and this
        // range stay a linear gain, so the unit stays empty.
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    // The usual mixing-fader taper: unity at three quarters of the travel
    // (module-faces.md, The Levels face).
    .fader()
    .smooth(0.005)
}

/// One mute toggle of the mixer.
const fn mixer_mute(name: &'static str, label: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description: "Silences this input. The input fades out over 5 ms.",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Off", "On"])
    .smooth(0.005)
}

/// One solo toggle of the mixer.
const fn mixer_solo(name: &'static str, label: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description: "While any input is soloed, only soloed inputs are heard. Mute still wins. Fades over 5 ms, as a mute does.",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Off", "On"])
}

/// Whether a strip is heard: the one rule for mute and solo, shared by the
/// sound and the face (p1-modules.md, Mixer). Mute wins over solo, and
/// while any strip is soloed only soloed strips are heard.
pub fn strip_heard(muted: bool, soloed: bool, any_solo: bool) -> bool {
    !muted && (soloed || !any_solo)
}

/// Where a Mixer's or a Stereo Mixer's strips are in its descriptor: the
/// first strip input, mute, and solo, each a run of [`MIXER_INPUTS`]. The
/// module owns this map, so the app reads strips without naming ports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripMap {
    /// The index of the first strip input, `in1`.
    pub in1: usize,
    /// The index of the first mute parameter.
    pub mute1: usize,
    /// The index of the first solo parameter.
    pub solo1: usize,
}

impl StripMap {
    /// The strip, from 0, that input port `port` feeds; `None` for another
    /// input.
    pub fn strip_of_input(&self, port: usize) -> Option<usize> {
        port.checked_sub(self.in1).filter(|&n| n < MIXER_INPUTS)
    }

    /// Which strips are set soloed, for the tile's line "Channel 2 soloed."
    pub fn soloed(&self, params: &[f32]) -> [bool; MIXER_INPUTS] {
        Self::run(params, self.solo1)
    }

    /// Which strips are heard at the set values, by [`strip_heard`], for
    /// the face's dark slots. Modulation of a mute or a solo is not read:
    /// the face shows the set state.
    pub fn heard(&self, params: &[f32]) -> [bool; MIXER_INPUTS] {
        let soloed = self.soloed(params);
        let muted = Self::run(params, self.mute1);
        let any_solo = soloed.iter().any(|&s| s);
        std::array::from_fn(|n| strip_heard(muted[n], soloed[n], any_solo))
    }

    /// The on states of the run of toggles from `first`.
    fn run(params: &[f32], first: usize) -> [bool; MIXER_INPUTS] {
        std::array::from_fn(|n| params.get(first + n).is_some_and(|&v| v >= 0.5))
    }
}

/// The strip map of a Mixer or a Stereo Mixer; `None` for any other module.
pub fn strip_map(descriptor: &ModuleDescriptor) -> Option<StripMap> {
    if descriptor.id == MIXER.id {
        Some(Mixer::STRIPS)
    } else if descriptor.id == stereo::STEREO_MIXER.id {
        Some(stereo::STRIPS)
    } else {
        None
    }
}

/// Number of inputs on the mixer.
pub const MIXER_INPUTS: usize = 4;

/// The open state (1 open, 0 muted) for a modulated mute value.
///
/// From 0.5 up is muted, as a whole-number parameter rounds. NaN counts as
/// open. *Why:* a NaN handed to the smoother would stay in its target for
/// good, and the mixer would stay NaN until it was reset.
fn open_state(mute: f32) -> f32 {
    if mute >= 0.5 { 0.0 } else { 1.0 }
}

/// `core.mix.mixer` (MT-MIX-01): four inputs, each with a level, a mute,
/// and a solo.
pub static MIXER: ModuleDescriptor = ModuleDescriptor {
    id: "core.mix.mixer",
    version: 1,
    name: "Mixer",
    category: "Mix",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Adds four signals, each with its own level, mute, and solo. For pan, use Stereo Mixer.",
    inputs: &[
        mixer_input("in1", "In 1"),
        mixer_input("in2", "In 2"),
        mixer_input("in3", "In 3"),
        mixer_input("in4", "In 4"),
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The sum of the inputs, each times its level, muted inputs silent.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        mixer_level("level1", "Level 1"),
        mixer_level("level2", "Level 2"),
        mixer_level("level3", "Level 3"),
        mixer_level("level4", "Level 4"),
        mixer_mute("mute1", "Mute 1"),
        mixer_mute("mute2", "Mute 2"),
        mixer_mute("mute3", "Mute 3"),
        mixer_mute("mute4", "Mute 4"),
        mixer_solo("solo1", "Solo 1"),
        mixer_solo("solo2", "Solo 2"),
        mixer_solo("solo3", "Solo 3"),
        mixer_solo("solo4", "Solo 4"),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Mixer::new(config))),
    // Four strips, each a fader whose slot is its meter, over M and S, and
    // the output's meter at the right (module-faces.md, Levels).
    panel: Panel::new(
        15,
        12,
        &[
            // Each strip is labelled once, by its number (principle 10).
            Widget::fader(0, 0, "level1").captioned("1").metering("in1"),
            Widget::fader(3, 0, "level2").captioned("2").metering("in2"),
            Widget::fader(6, 0, "level3").captioned("3").metering("in3"),
            Widget::fader(9, 0, "level4").captioned("4").metering("in4"),
            Widget::toggle(0, 8, "mute1").lettered("M").captioned(""),
            Widget::toggle(3, 8, "mute2").lettered("M").captioned(""),
            Widget::toggle(6, 8, "mute3").lettered("M").captioned(""),
            Widget::toggle(9, 8, "mute4").lettered("M").captioned(""),
            Widget::toggle(0, 10, "solo1").lettered("S").captioned(""),
            Widget::toggle(3, 10, "solo2").lettered("S").captioned(""),
            Widget::toggle(6, 10, "solo3").lettered("S").captioned(""),
            Widget::toggle(9, 10, "solo4").lettered("S").captioned(""),
            Widget::meter(12, 0, "out").high(8),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The level and mute of each input strip of a mixer, shared by Mixer and
/// Stereo Mixer: a smoothed level, and an open state (1 open, 0 muted) that
/// a mute fades. Each module names where its two runs of parameters start.
#[derive(Clone)]
pub(crate) struct Strips {
    levels: [Smoothed; MIXER_INPUTS],
    /// 1 while the input is open and 0 while it is muted, so a mute fades.
    open: [Smoothed; MIXER_INPUTS],
    /// The open state the mute toggles are set to, 1 or 0. A modulated mute
    /// replaces it for as long as the assignment is there, and removing the
    /// assignment returns to it.
    open_base: [f32; MIXER_INPUTS],
    /// The index of the first level parameter; the others follow it.
    level1: usize,
    /// The index of the first mute parameter; the others follow it.
    mute1: usize,
    /// Whether each solo toggle is set on. Always off where `solo1` is
    /// `None`.
    solo_base: [bool; MIXER_INPUTS],
    /// The index of the first solo parameter, for a mixer with solos; the
    /// Matrix has none.
    solo1: Option<usize>,
}

/// Which strips are soloed at one frame, and whether any is: worked out
/// once a frame for every strip.
#[derive(Clone, Copy, Default)]
pub(crate) struct Solos {
    /// Each strip's solo.
    pub(crate) each: [bool; MIXER_INPUTS],
    /// True when any strip is soloed.
    pub(crate) any: bool,
}

/// The modulated parameters of one call: levels, mutes, and solos.
pub(crate) struct StripParams<'a> {
    level: [Param<'a>; MIXER_INPUTS],
    mute: [Param<'a>; MIXER_INPUTS],
    solo: Option<[Param<'a>; MIXER_INPUTS]>,
}

impl Strips {
    /// Strips for `descriptor`, whose levels start at `level1` and whose
    /// mutes start at `mute1`, each run `MIXER_INPUTS` long.
    /// Each level and open state starts at its parameter's default.
    pub(crate) fn new(descriptor: &ModuleDescriptor, level1: usize, mute1: usize, config: &ModuleConfig) -> Self {
        let smoothed = |index: usize, value: f32| {
            Smoothed::new(
                value,
                config.sample_rate,
                descriptor.params[index].options.smooth_seconds,
            )
        };
        let open_default = |n: usize| 1.0 - descriptor.params[mute1 + n].default;
        Self {
            levels: std::array::from_fn(|n| smoothed(level1 + n, descriptor.params[level1 + n].default)),
            open: std::array::from_fn(|n| smoothed(mute1 + n, open_default(n))),
            open_base: std::array::from_fn(open_default),
            level1,
            mute1,
            solo_base: [false; MIXER_INPUTS],
            solo1: None,
        }
    }

    /// Adds the solo run that starts at `solo1` (Mixer and Stereo Mixer).
    pub(crate) fn with_solos(mut self, descriptor: &ModuleDescriptor, solo1: usize) -> Self {
        self.solo_base = std::array::from_fn(|n| descriptor.params[solo1 + n].default >= 0.5);
        self.solo1 = Some(solo1);
        self.aim_open();
        self
    }

    /// Sets each strip's open target from its set mute and the set solos,
    /// by the one rule (`strip_heard`), so a solo set before a reset is
    /// heard from the first frame: smoothing starts at the values
    /// (live-patching.md, rule 7).
    fn aim_open(&mut self) {
        let any_solo = self.solo_base.iter().any(|&s| s);
        for n in 0..MIXER_INPUTS {
            let heard = strip_heard(self.open_base[n] < 0.5, self.solo_base[n], any_solo);
            self.open[n].set_target(if heard { 1.0 } else { 0.0 });
        }
    }

    /// Which strip a parameter index belongs to, in the run of
    /// `MIXER_INPUTS` parameters that starts at `first`.
    fn strip_of(first: usize, index: usize) -> Option<usize> {
        index.checked_sub(first).filter(|&n| n < MIXER_INPUTS)
    }

    /// Takes a level or a mute; false for any other parameter.
    pub(crate) fn set_param(&mut self, index: usize, value: f32) -> bool {
        if let Some(n) = Self::strip_of(self.level1, index) {
            self.levels[n].set_target(value);
        } else if let Some(n) = Self::strip_of(self.mute1, index) {
            self.open_base[n] = 1.0 - value;
            self.aim_open();
        } else if let Some(n) = self.solo1.and_then(|first| Self::strip_of(first, index)) {
            self.solo_base[n] = value >= 0.5;
            self.aim_open();
        } else {
            return false;
        }
        true
    }

    /// The levels report their glide. The mutes do not, on purpose: they are
    /// whole numbers, so a fill started part-way would round to the old state,
    /// and `process` would reverse the fade until the fill crossed the middle.
    /// `open` keeps ticking under modulation, so the fade goes on from where it
    /// is with nothing reported (modulation spec, rule 9).
    pub(crate) fn param_glide(&self, index: usize) -> Option<f32> {
        Self::strip_of(self.level1, index).and_then(|n| self.levels[n].gliding())
    }

    /// Jumps every level and open state to its target, the open states
    /// aimed by the set mutes and solos first.
    pub(crate) fn reset(&mut self) {
        self.aim_open();
        for smoothed in self.levels.iter_mut().chain(self.open.iter_mut()) {
            let target = smoothed.target();
            smoothed.reset(target);
        }
    }

    /// The modulated levels, mutes, and solos of a call, one per strip.
    pub(crate) fn params<'a>(&self, io: &PortIo<'a>) -> StripParams<'a> {
        StripParams {
            level: std::array::from_fn(|n| io.param(self.level1 + n)),
            mute: std::array::from_fn(|n| io.param(self.mute1 + n)),
            solo: self.solo1.map(|first| std::array::from_fn(|n| io.param(first + n))),
        }
    }

    /// Whether each strip is soloed at frame `i`, and whether any is. A
    /// modulated solo counts from 0.5 up, as a whole-number parameter
    /// rounds; NaN counts as off.
    pub(crate) fn soloed(&self, i: usize, params: &StripParams<'_>) -> Solos {
        let each = match &params.solo {
            Some(solo) => std::array::from_fn(|n| solo[n].map_or(i, self.solo_base[n], |v| v >= 0.5)),
            None => [false; MIXER_INPUTS],
        };
        Solos {
            each,
            any: each.iter().any(|&s| s),
        }
    }

    /// Strip `n`'s level and open state at frame `i`, given `soloed` from
    /// [`Strips::soloed`] for the same frame. It ticks both once, so call it
    /// once a frame for each strip, however many sides it feeds.
    pub(crate) fn tick(&mut self, n: usize, i: usize, params: &StripParams<'_>, soloed: &Solos) -> (f32, f32) {
        // The smoother glides to the wanted state, so a modulated mute or a
        // solo fades like a knob mute does.
        let muted = params.mute[n].map_or(i, self.open_base[n], open_state) < 0.5;
        let want = if strip_heard(muted, soloed.each[n], soloed.any) {
            1.0
        } else {
            0.0
        };
        if want != self.open[n].target() {
            self.open[n].set_target(want);
        }
        (params.level[n].at_or(i, self.levels[n].tick()), self.open[n].tick())
    }
}

/// One side's sum of a mixer's strips (ADR-0037). Finite inputs hold at the
/// largest finite value when they overflow, at each step, so a mute of 0
/// cannot turn infinity into NaN. A non-finite input still passes through.
#[derive(Clone, Copy)]
pub(crate) struct Sum {
    /// The sum so far.
    pub(crate) value: f32,
    finite: bool,
}

impl Sum {
    /// Nothing summed yet.
    pub(crate) const ZERO: Self = Self {
        value: 0.0,
        finite: true,
    };

    /// Adds `input × level × open`.
    pub(crate) fn add(&mut self, input: f32, level: f32, open: f32) {
        self.finite &= input.is_finite();
        if self.finite {
            self.value = hold_finite(self.value + hold_finite(hold_finite(input * level) * open));
        } else {
            self.value += input * level * open;
        }
    }
}

#[derive(Clone)]
struct Mixer {
    strips: Strips,
}

impl Mixer {
    /// Index of `level1`. `level2` to `level4` follow it (checked below).
    const LEVEL1: usize = param_index!(MIXER, "level1");
    /// Index of `mute1`. `mute2` to `mute4` follow it (checked below).
    const MUTE1: usize = param_index!(MIXER, "mute1");
    /// Index of `solo1`. `solo2` to `solo4` follow it (checked below).
    const SOLO1: usize = param_index!(MIXER, "solo1");
    /// Where its strips are, for the app (module-faces.md, The Levels face).
    const STRIPS: StripMap = StripMap {
        in1: input_index!(MIXER, "in1"),
        mute1: Self::MUTE1,
        solo1: Self::SOLO1,
    };

    fn new(config: &ModuleConfig) -> Self {
        Self {
            strips: Strips::new(&MIXER, Self::LEVEL1, Self::MUTE1, config).with_solos(&MIXER, Self::SOLO1),
        }
    }
}

/// Fails the build unless each named run sits in order from its first index
/// in `descriptor`, as [`Strips`] reads them.
pub(crate) const fn assert_runs(indices: &[[usize; MIXER_INPUTS]], firsts: &[usize]) {
    let mut run = 0;
    while run < indices.len() {
        let mut n = 0;
        while n < MIXER_INPUTS {
            assert!(
                indices[run][n] == firsts[run] + n,
                "a mixer's strip inputs and its level, mute, pan, and solo parameters must each stay in order"
            );
            n += 1;
        }
        run += 1;
    }
}

// The Mixer reads its levels, mutes, and solos as runs of `MIXER_INPUTS`
// parameters, and its strip map its inputs as one, so each run must stay in
// order in the descriptor. A reorder
// that breaks a run is a build error.
const _: () = assert_runs(
    &[
        [
            param_index!(MIXER, "level1"),
            param_index!(MIXER, "level2"),
            param_index!(MIXER, "level3"),
            param_index!(MIXER, "level4"),
        ],
        [
            param_index!(MIXER, "mute1"),
            param_index!(MIXER, "mute2"),
            param_index!(MIXER, "mute3"),
            param_index!(MIXER, "mute4"),
        ],
        [
            param_index!(MIXER, "solo1"),
            param_index!(MIXER, "solo2"),
            param_index!(MIXER, "solo3"),
            param_index!(MIXER, "solo4"),
        ],
        [
            input_index!(MIXER, "in1"),
            input_index!(MIXER, "in2"),
            input_index!(MIXER, "in3"),
            input_index!(MIXER, "in4"),
        ],
    ],
    &[Mixer::LEVEL1, Mixer::MUTE1, Mixer::SOLO1, Mixer::STRIPS.in1],
);

impl Module for Mixer {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let params = self.strips.params(io);
        let (inputs, [out]) = io.split::<MIXER_INPUTS, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            let mut sum = Sum::ZERO;
            let soloed = self.strips.soloed(i, &params);
            for (n, input) in inputs.iter().enumerate() {
                let (level, open) = self.strips.tick(n, i, &params, &soloed);
                sum.add(input[i], level, open);
            }
            *out = sum.value;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        self.strips.set_param(index, value);
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        self.strips.param_glide(index)
    }

    fn reset(&mut self) {
        self.strips.reset();
    }
}

/// `core.mix.crossfade` (MT-MIX-02): a blend between two signals.
pub static CROSSFADE: ModuleDescriptor = ModuleDescriptor {
    id: "core.mix.crossfade",
    version: 1,
    name: "Crossfade",
    category: "Mix",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Blends two signals. Equal power keeps the loudness of audio steady; linear is exact for control signals.",
    inputs: &[
        PortSpec {
            name: "a",
            label: "A",
            signal: SignalType::Audio,
            description: "The signal heard when the mix is 0.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "b",
            label: "B",
            signal: SignalType::Audio,
            description: "The signal heard when the mix is 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "A blend of A and B.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0 is all A and 1 is all B.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.005),
        ParamSpec {
            name: "curve",
            label: "Curve",
            description: "How the two signals share the mix. Linear keeps the level of a sound blended with its own copy, \
                          such as a dry sound and an effect. Equal power keeps the level of two unrelated sounds, or of \
                          a dry sound and a long echo.",
            min: 0.0,
            max: 1.0,
            // Linear: most crossfades blend a sound with its own processed
            // copy, where equal power would rise 3 dB at the middle.
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Equal power", "Linear"]),
    ],
    role: ModuleRole::Dsp(|config| {
        Box::new(Crossfade {
            mix: Smoothed::new(
                0.5,
                config.sample_rate,
                CROSSFADE.params[Crossfade::MIX].options.smooth_seconds,
            ),
            linear: false,
        })
    }),
    panel: Panel::new(
        11,
        6,
        &[
            Widget::two_way(2, 0, "curve").wide(7),
            Widget::fader_horizontal(0, 3, "mix").wide(11),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

#[derive(Clone)]
struct Crossfade {
    mix: Smoothed,
    linear: bool,
}

impl Crossfade {
    const MIX: usize = param_index!(CROSSFADE, "mix");
    const LAW: usize = param_index!(CROSSFADE, "curve");
}

impl Module for Crossfade {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (modulated, law_mod) = (io.param(Self::MIX), io.param(Self::LAW));
        let ([a, b], [out]) = io.split::<2, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            let linear = law_mod.map_or(i, self.linear, |v| v >= 0.5);
            let mix = modulated.at_or(i, self.mix.tick()).clamp(0.0, 1.0);
            // `clamp` passes NaN through. Use the middle for that frame.
            let mix = if mix.is_nan() { 0.5 } else { mix };
            let (gain_a, gain_b) = if linear {
                (1.0 - mix, mix)
            } else {
                // Audio from two sources adds in power, so the gains follow
                // a quarter circle and the sum of their squares stays 1.
                let (sin, cos) = (mix * FRAC_PI_2).sin_cos();
                (cos, sin)
            };
            let sum = a[i] * gain_a + b[i] * gain_b;
            *out = if a[i].is_finite() && b[i].is_finite() {
                hold_finite(sum)
            } else {
                sum
            };
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MIX => self.mix.set_target(value),
            Self::LAW => self.linear = value >= 0.5,
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::MIX { self.mix.gliding() } else { None }
    }

    fn reset(&mut self) {
        let target = self.mix.target();
        self.mix.reset(target);
    }
}

/// A port on the stereo channel tools.
pub(crate) const fn stereo_port(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    channels: Channels,
) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal: SignalType::Audio,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels,
    }
}

/// `core.mix.stereo-join`: combines two mono signals into one stereo cable.
pub static JOIN: ModuleDescriptor = ModuleDescriptor {
    id: "core.mix.stereo-join",
    version: 1,
    name: "Stereo Join",
    category: "Mix",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Combines two signals into a stereo cable.",
    inputs: &[
        stereo_port("left", "Left", "The signal for the left side.", Channels::Downmix),
        stereo_port("right", "Right", "The signal for the right side.", Channels::Downmix),
    ],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The combined stereo signal.",
        Channels::Stereo,
    )],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Join)),
    panel: Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// A stateless stereo joiner.
#[derive(Clone)]
struct Join;

impl Join {
    const LEFT_IN: usize = input_index!(JOIN, "left");
    const RIGHT_IN: usize = input_index!(JOIN, "right");
    const OUT: usize = output_index!(JOIN, "out");
}

impl Module for Join {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let [left, _] = io.stereo_input(Self::LEFT_IN);
        let [right, _] = io.stereo_input(Self::RIGHT_IN);
        let [out_left, out_right] = io.stereo_output(Self::OUT);
        out_left.copy_from_slice(left);
        out_right.copy_from_slice(right);
    }
}

/// `core.mix.stereo-split`: separates the sides of a stereo cable.
pub static SPLIT: ModuleDescriptor = ModuleDescriptor {
    id: "core.mix.stereo-split",
    version: 1,
    name: "Stereo Split",
    category: "Mix",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Separates a stereo cable into its two sides.",
    inputs: &[stereo_port("in", "In", "The stereo signal to split.", Channels::Stereo)],
    outputs: &[
        stereo_port("left", "Left", "The left side of the signal.", Channels::PerChannel),
        stereo_port("right", "Right", "The right side of the signal.", Channels::PerChannel),
    ],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Split)),
    panel: Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// A stateless stereo splitter.
#[derive(Clone)]
struct Split;

impl Split {
    const IN: usize = input_index!(SPLIT, "in");
    const LEFT_OUT: usize = output_index!(SPLIT, "left");
    const RIGHT_OUT: usize = output_index!(SPLIT, "right");
}

impl Module for Split {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let [left, right] = io.stereo_input(Self::IN);
        io.output(Self::LEFT_OUT).copy_from_slice(left);
        io.output(Self::RIGHT_OUT).copy_from_slice(right);
    }
}

mod mid_side;
mod pan;
mod stereo;
mod strip;
mod width;
pub use mid_side::{MID_SIDE_JOIN, MID_SIDE_SPLIT};
pub use pan::PAN;
pub use stereo::STEREO_MIXER;
pub use width::WIDTH;

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &MIXER,
    &STEREO_MIXER,
    &CROSSFADE,
    &JOIN,
    &SPLIT,
    &PAN,
    &WIDTH,
    &MID_SIDE_SPLIT,
    &MID_SIDE_JOIN,
];

#[cfg(test)]
mod tests;
