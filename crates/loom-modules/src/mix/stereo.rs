//! `loom.mix.stereo` (MT-MIX-01): the Mixer's four strips, each with a pan,
//! into one stereo output.
//!
//! Spec: `docs/design/p1-modules.md`, Stereo Mixer.

use super::{MIXER_INPUTS, Strips, Sum, assert_runs, mixer_level, mixer_mute, stereo_port};
use loom_core::cable_fade::CABLE_FADE_SECONDS;
use loom_core::{
    Centred, Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, Param, ParamOptions, ParamSpec,
    PortIo, ProcessContext, Widget,
};
use loom_dsp::blend::{balance, pan};
use loom_rt::Smoothed;

/// The words a pan reads in: "L 40%", "Centre", "R 40%". *Why letters:*
/// a focused knob shows its value whole in its 3 units, and "Right 100%"
/// does not fit. L and R are the usual marks on a mixer's pan. A player
/// may also type "Left 40" or "Right 40".
const PAN_WORDS: Centred = Centred {
    below: "L",
    centre: "Centre",
    above: "R",
    below_typed: "Left",
    above_typed: "Right",
};

/// One input of the Stereo Mixer.
const fn stereo_mixer_input(name: &'static str, label: &'static str) -> loom_core::PortSpec {
    stereo_port(
        name,
        label,
        "A signal to mix, mono or stereo. A mono cable is panned and a stereo cable is balanced.",
        Channels::Stereo,
    )
}

/// One pan knob of the Stereo Mixer.
const fn stereo_mixer_pan(name: &'static str, label: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description: "Where this input sits between left and right. Pan for a mono cable, balance for a stereo cable.",
        min: -1.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .centred(&PAN_WORDS)
    .smooth(0.005)
}

/// `loom.mix.stereo` (MT-MIX-01): four inputs, each with a level, a mute,
/// and a pan, mixed into a stereo output.
pub static STEREO_MIXER: ModuleDescriptor = ModuleDescriptor {
    id: "loom.mix.stereo",
    version: 1,
    name: "Stereo Mixer",
    category: "Mix",
    family: loom_core::Family::LevelAndRouting,
    description: "Adds four signals into a stereo mix, each with its own level, mute, and pan, which balances a stereo input. For a mix with no pan, use Mixer.",
    inputs: &[
        stereo_mixer_input("in1", "In 1"),
        stereo_mixer_input("in2", "In 2"),
        stereo_mixer_input("in3", "In 3"),
        stereo_mixer_input("in4", "In 4"),
    ],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The stereo sum of the inputs, each times its level and placed by its pan, muted inputs silent.",
        Channels::Stereo,
    )],
    params: &[
        mixer_level("level1", "Level 1"),
        mixer_level("level2", "Level 2"),
        mixer_level("level3", "Level 3"),
        mixer_level("level4", "Level 4"),
        mixer_mute("mute1", "Mute 1"),
        mixer_mute("mute2", "Mute 2"),
        mixer_mute("mute3", "Mute 3"),
        mixer_mute("mute4", "Mute 4"),
        stereo_mixer_pan("pan1", "Pan 1"),
        stereo_mixer_pan("pan2", "Pan 2"),
        stereo_mixer_pan("pan3", "Pan 3"),
        stereo_mixer_pan("pan4", "Pan 4"),
    ],
    role: ModuleRole::Dsp(|config| Box::new(StereoMixer::new(config))),
    // The Mixer's four strips, each with a pan knob under its mute.
    panel: Panel::new(
        12,
        11,
        &[
            Widget::fader(0, 0, "level1").wide(3).captioned("1"),
            Widget::fader(3, 0, "level2").wide(3).captioned("2"),
            Widget::fader(6, 0, "level3").wide(3).captioned("3"),
            Widget::fader(9, 0, "level4").wide(3).captioned("4"),
            Widget::toggle(0, 6, "mute1").captioned(""),
            Widget::toggle(3, 6, "mute2").captioned(""),
            Widget::toggle(6, 6, "mute3").captioned(""),
            Widget::toggle(9, 6, "mute4").captioned(""),
            Widget::knob(0, 8, "pan1").captioned("Pan"),
            Widget::knob(3, 8, "pan2").captioned("Pan"),
            Widget::knob(6, 8, "pan3").captioned("Pan"),
            Widget::knob(9, 8, "pan4").captioned("Pan"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The Stereo Mixer's state: the Mixer's strips, a smoothed pan position
/// for each, and how far each input has moved from a pan to a balance.
#[derive(Clone)]
struct StereoMixer {
    strips: Strips,
    /// Each pan as a position from -1 to 1, smoothed before its gains.
    pans: [Smoothed; MIXER_INPUTS],
    /// 0 while an input reads a mono cable and 1 while it reads a stereo
    /// one, gliding over the cable fade when the width changes.
    widths: [Smoothed; MIXER_INPUTS],
    /// False until the first call, which sets each width at once, so a
    /// patch that opens with a stereo cable does not glide from a pan.
    started: bool,
}

impl StereoMixer {
    /// Index of `in1`. `in2` to `in4` follow it (checked below).
    const IN1: usize = STEREO_MIXER.input_index("in1").unwrap();
    const OUT: usize = STEREO_MIXER.output_index("out").unwrap();
    /// Index of `level1`. `level2` to `level4` follow it (checked below).
    const LEVEL1: usize = STEREO_MIXER.param_index("level1").unwrap();
    /// Index of `mute1`. `mute2` to `mute4` follow it (checked below).
    const MUTE1: usize = STEREO_MIXER.param_index("mute1").unwrap();
    /// Index of `pan1`. `pan2` to `pan4` follow it (checked below).
    const PAN1: usize = STEREO_MIXER.param_index("pan1").unwrap();

    fn new(config: &ModuleConfig) -> Self {
        let pan = |n: usize| {
            Smoothed::new(
                0.0,
                config.sample_rate,
                STEREO_MIXER.params[Self::PAN1 + n].options.smooth_seconds,
            )
        };
        Self {
            strips: Strips::new(&STEREO_MIXER, Self::LEVEL1, Self::MUTE1, config),
            pans: std::array::from_fn(pan),
            widths: std::array::from_fn(|_| Smoothed::new(0.0, config.sample_rate, CABLE_FADE_SECONDS)),
            started: false,
        }
    }

    /// Which strip a pan parameter index belongs to.
    fn pan_of(index: usize) -> Option<usize> {
        Strips::strip_of(Self::PAN1, index)
    }
}

// The three runs of `MIXER_INPUTS` parameters, and the inputs, must each stay
// in order. A reorder that breaks one is a build error.
const _: () = {
    assert_runs(
        &STEREO_MIXER,
        &[
            ["level1", "level2", "level3", "level4"],
            ["mute1", "mute2", "mute3", "mute4"],
            ["pan1", "pan2", "pan3", "pan4"],
        ],
        &[StereoMixer::LEVEL1, StereoMixer::MUTE1, StereoMixer::PAN1],
    );
    let names = ["in1", "in2", "in3", "in4"];
    let mut n = 0;
    while n < MIXER_INPUTS {
        assert!(
            matches!(STEREO_MIXER.input_index(names[n]), Some(i) if i == StereoMixer::IN1 + n),
            "the Stereo Mixer's inputs must stay in order"
        );
        n += 1;
    }
};

impl Module for StereoMixer {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let params = self.strips.params(io);
        let pan_mod: [Param<'_>; MIXER_INPUTS] = std::array::from_fn(|n| io.param(Self::PAN1 + n));
        let inputs: [[&[f32]; 2]; MIXER_INPUTS] = std::array::from_fn(|n| io.stereo_input(Self::IN1 + n));
        for (n, width) in self.widths.iter_mut().enumerate() {
            let want = if io.is_stereo_input(Self::IN1 + n) { 1.0 } else { 0.0 };
            if !self.started {
                width.reset(want);
            } else if want != width.target() {
                width.set_target(want);
            }
        }
        self.started = true;
        let [out_left, out_right] = io.stereo_output(Self::OUT);
        for (i, (out_left, out_right)) in out_left.iter_mut().zip(out_right.iter_mut()).enumerate() {
            let (mut left, mut right) = (Sum::ZERO, Sum::ZERO);
            for (n, [in_left, in_right]) in inputs.iter().enumerate() {
                // Each smoother ticks once a frame, for both sides.
                let (level, open) = self.strips.tick(n, i, &params);
                let position = pan_mod[n].at_or(i, self.pans[n].tick());
                let width = self.widths[n].tick();
                let (pan_left, pan_right) = pan(position);
                let (balance_left, balance_right) = balance(position);
                let gain_left = pan_left + (balance_left - pan_left) * width;
                let gain_right = pan_right + (balance_right - pan_right) * width;
                left.add(in_left[i], level * gain_left, open);
                right.add(in_right[i], level * gain_right, open);
            }
            *out_left = left.value;
            *out_right = right.value;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if !self.strips.set_param(index, value)
            && let Some(n) = Self::pan_of(index)
        {
            self.pans[n].set_target(value);
        }
    }

    /// The levels and the pans report their glide.
    fn param_glide(&self, index: usize) -> Option<f32> {
        match Self::pan_of(index) {
            Some(n) => self.pans[n].gliding(),
            None => self.strips.param_glide(index),
        }
    }

    fn reset(&mut self) {
        self.strips.reset();
        for smoothed in self.pans.iter_mut().chain(self.widths.iter_mut()) {
            let target = smoothed.target();
            smoothed.reset(target);
        }
    }
}
