//! `core.mix.stereo` (MT-MIX-01): the Mixer's four strips, each with a pan,
//! into one stereo output.
//!
//! Spec: `docs/design/p1-modules.md`, Stereo Mixer.

use super::strip::PanStrip;
use super::{MIXER_INPUTS, Strips, Sum, assert_runs, mixer_level, mixer_mute, mixer_solo, stereo_port};
use kudelma_core::{
    Centred, Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, Param, ParamOptions, ParamSpec,
    PortIo, ProcessContext, Widget, input_index, output_index, param_index,
};

/// The words a pan reads in: "L 40%", "Centre", "R 40%". *Why letters:*
/// a focused knob shows its value whole in its 3 units, and "Right 100%"
/// does not fit. L and R are the usual marks on a mixer's pan. A player
/// may also type "Left 40" or "Right 40".
pub(super) const PAN_WORDS: Centred = Centred {
    below: "L",
    centre: "Centre",
    above: "R",
    below_typed: "Left",
    above_typed: "Right",
};

/// One input of the Stereo Mixer.
const fn stereo_mixer_input(name: &'static str, label: &'static str) -> kudelma_core::PortSpec {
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

/// `core.mix.stereo` (MT-MIX-01): four inputs, each with a level, a mute,
/// a solo, and a pan, mixed into a stereo output.
pub static STEREO_MIXER: ModuleDescriptor = ModuleDescriptor {
    id: "core.mix.stereo",
    version: 1,
    name: "Stereo Mixer",
    category: "Mix",
    family: kudelma_core::Family::LevelAndRouting,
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
        mixer_solo("solo1", "Solo 1"),
        mixer_solo("solo2", "Solo 2"),
        mixer_solo("solo3", "Solo 3"),
        mixer_solo("solo4", "Solo 4"),
    ],
    role: ModuleRole::Dsp(|config| Box::new(StereoMixer::new(config))),
    // The Mixer's strips with a pan bar on top, so a strip reads top to
    // bottom: pan, fader, number, M, S (module-faces.md, Levels).
    panel: Panel::new(
        15,
        14,
        &[
            Widget::fader_horizontal(0, 0, "pan1").wide(3).high(2).captioned(""),
            Widget::fader_horizontal(3, 0, "pan2").wide(3).high(2).captioned(""),
            Widget::fader_horizontal(6, 0, "pan3").wide(3).high(2).captioned(""),
            Widget::fader_horizontal(9, 0, "pan4").wide(3).high(2).captioned(""),
            Widget::fader(0, 2, "level1").captioned("1").metering("in1"),
            Widget::fader(3, 2, "level2").captioned("2").metering("in2"),
            Widget::fader(6, 2, "level3").captioned("3").metering("in3"),
            Widget::fader(9, 2, "level4").captioned("4").metering("in4"),
            Widget::toggle(0, 10, "mute1").lettered("M").captioned(""),
            Widget::toggle(3, 10, "mute2").lettered("M").captioned(""),
            Widget::toggle(6, 10, "mute3").lettered("M").captioned(""),
            Widget::toggle(9, 10, "mute4").lettered("M").captioned(""),
            Widget::toggle(0, 12, "solo1").lettered("S").captioned(""),
            Widget::toggle(3, 12, "solo2").lettered("S").captioned(""),
            Widget::toggle(6, 12, "solo3").lettered("S").captioned(""),
            Widget::toggle(9, 12, "solo4").lettered("S").captioned(""),
            Widget::meter(12, 2, "out").high(8),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The Stereo Mixer's state: the Mixer's strips, and a pan strip for each.
#[derive(Clone)]
struct StereoMixer {
    strips: Strips,
    /// Each input's pan position and its glide between pan and balance.
    pans: [PanStrip; MIXER_INPUTS],
    /// False until the first call, which sets each width at once, so a
    /// patch that opens with a stereo cable does not glide from a pan.
    started: bool,
}

/// Where the Stereo Mixer's strips are, for the app (module-faces.md, The
/// Levels face).
pub(super) const STRIPS: super::StripMap = super::StripMap {
    in1: StereoMixer::IN1,
    mute1: StereoMixer::MUTE1,
    solo1: StereoMixer::SOLO1,
};

impl StereoMixer {
    /// Index of `in1`. `in2` to `in4` follow it (checked below).
    const IN1: usize = input_index!(STEREO_MIXER, "in1");
    const OUT: usize = output_index!(STEREO_MIXER, "out");
    /// Index of `level1`. `level2` to `level4` follow it (checked below).
    const LEVEL1: usize = param_index!(STEREO_MIXER, "level1");
    /// Index of `mute1`. `mute2` to `mute4` follow it (checked below).
    const MUTE1: usize = param_index!(STEREO_MIXER, "mute1");
    /// Index of `pan1`. `pan2` to `pan4` follow it (checked below).
    const PAN1: usize = param_index!(STEREO_MIXER, "pan1");
    /// Index of `solo1`. `solo2` to `solo4` follow it (checked below).
    const SOLO1: usize = param_index!(STEREO_MIXER, "solo1");

    fn new(config: &ModuleConfig) -> Self {
        let pan = |n: usize| {
            PanStrip::new(
                config.sample_rate,
                STEREO_MIXER.params[Self::PAN1 + n].options.smooth_seconds,
            )
        };
        Self {
            strips: Strips::new(&STEREO_MIXER, Self::LEVEL1, Self::MUTE1, config)
                .with_solos(&STEREO_MIXER, Self::SOLO1),
            pans: std::array::from_fn(pan),
            started: false,
        }
    }

    /// Which strip a pan parameter index belongs to.
    fn pan_of(index: usize) -> Option<usize> {
        Strips::strip_of(Self::PAN1, index)
    }
}

// The four runs of `MIXER_INPUTS` parameters, and the inputs, must each stay
// in order. A reorder that breaks one is a build error.
const _: () = {
    assert_runs(
        &[
            [
                param_index!(STEREO_MIXER, "level1"),
                param_index!(STEREO_MIXER, "level2"),
                param_index!(STEREO_MIXER, "level3"),
                param_index!(STEREO_MIXER, "level4"),
            ],
            [
                param_index!(STEREO_MIXER, "mute1"),
                param_index!(STEREO_MIXER, "mute2"),
                param_index!(STEREO_MIXER, "mute3"),
                param_index!(STEREO_MIXER, "mute4"),
            ],
            [
                param_index!(STEREO_MIXER, "pan1"),
                param_index!(STEREO_MIXER, "pan2"),
                param_index!(STEREO_MIXER, "pan3"),
                param_index!(STEREO_MIXER, "pan4"),
            ],
            [
                param_index!(STEREO_MIXER, "solo1"),
                param_index!(STEREO_MIXER, "solo2"),
                param_index!(STEREO_MIXER, "solo3"),
                param_index!(STEREO_MIXER, "solo4"),
            ],
        ],
        &[
            StereoMixer::LEVEL1,
            StereoMixer::MUTE1,
            StereoMixer::PAN1,
            StereoMixer::SOLO1,
        ],
    );
    let inputs = [
        input_index!(STEREO_MIXER, "in1"),
        input_index!(STEREO_MIXER, "in2"),
        input_index!(STEREO_MIXER, "in3"),
        input_index!(STEREO_MIXER, "in4"),
    ];
    let mut n = 0;
    while n < MIXER_INPUTS {
        assert!(
            inputs[n] == StereoMixer::IN1 + n,
            "the Stereo Mixer's inputs must stay in order"
        );
        n += 1;
    }
};

impl Module for StereoMixer {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let params = self.strips.params(io);
        let pan_mod: [Param<'_>; MIXER_INPUTS] = std::array::from_fn(|n| io.param(Self::PAN1 + n));
        let inputs: [[&[f32]; 2]; MIXER_INPUTS] = std::array::from_fn(|n| io.stereo_input(Self::IN1 + n));
        for (n, strip) in self.pans.iter_mut().enumerate() {
            strip.follow_width(io.is_stereo_input(Self::IN1 + n), self.started);
        }
        self.started = true;
        let [out_left, out_right] = io.stereo_output(Self::OUT);
        for (i, (out_left, out_right)) in out_left.iter_mut().zip(out_right.iter_mut()).enumerate() {
            let (mut left, mut right) = (Sum::ZERO, Sum::ZERO);
            let soloed = self.strips.soloed(i, &params);
            for (n, [in_left, in_right]) in inputs.iter().enumerate() {
                // Each smoother ticks once a frame, for both sides.
                let (level, open) = self.strips.tick(n, i, &params, &soloed);
                let position = pan_mod[n].at_or(i, self.pans[n].tick_pan());
                let (gain_left, gain_right) = self.pans[n].gains(position);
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
            self.pans[n].set_pan(value);
        }
    }

    /// The levels and the pans report their glide.
    fn param_glide(&self, index: usize) -> Option<f32> {
        match Self::pan_of(index) {
            Some(n) => self.pans[n].glide(),
            None => self.strips.param_glide(index),
        }
    }

    fn reset(&mut self) {
        self.strips.reset();
        for strip in &mut self.pans {
            strip.reset();
        }
    }
}
