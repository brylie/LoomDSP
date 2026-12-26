//! The Ring Modulator (MT-SHAPE-03): multiplies the input by a second
//! signal, with one Mix knob from dry through amplitude modulation to ring
//! modulation. Spec: `docs/design/shapers.md`, Ring Modulator. Explainer:
//! `docs/learn/ring-modulation.md`.
//!
//! `modulator` is a switched input (ADR-0043): with nothing patched it plays the
//! module's own sine at Frequency, and Frequency says so (ADR-0078).

use kudelma_core::signal::pitch;
use kudelma_core::{
    Channels, FillsRole, MixWords, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, input_index, param_index,
    roles,
};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, SplitDraw};
use kudelma_dsp::blend::{Law, MemberFade};
use kudelma_dsp::oscillator::sine;
use kudelma_dsp::phase::Phasor;
use kudelma_rt::Smoothed;

/// How long the continuous parameters glide, in seconds (rule 4).
const GLIDE_SECONDS: f32 = 0.01;
/// How long `m` takes to move between the own sine and a cable when one
/// is plugged or pulled, in seconds (rule 28).
const SWITCH_SECONDS: f32 = 0.005;

/// Mix's words: "Dry", "AM" from 0.48 to 0.52, "70% ring", and "Ring"
/// (shapers.md, Ring Modulator parameters).
static MIX_WORDS: MixWords = MixWords {
    dry: "Dry",
    middle: "AM",
    wet: "Ring",
    middle_width: 0.02,
};

/// `core.fx.ring`: `out = in × (1 - mix + mix × m)`.
pub static RING: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.ring",
    version: 1,
    name: "Ring Modulator",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Multiplies the input by a second signal, from tremolo to metallic ring tones.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "Input",
            signal: SignalType::Audio,
            description: "The signal to modulate.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "modulator",
            label: "Modulator",
            signal: SignalType::Audio,
            description: "Multiplies the input. With nothing patched, the module's own sine at Frequency.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Output",
        signal: SignalType::Audio,
        description: "The modulated signal.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0 is the input alone, the middle is amplitude modulation, and 1 is ring modulation.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .mix_words(&MIX_WORDS)
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "frequency",
            label: "Frequency",
            description: "The frequency of the module's own sine.",
            min: 0.1,
            max: 20_000.0,
            default: 100.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS)
        .sets_unplugged("modulator", &["plays its own sine"], "replaces the own sine", &[]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Ring::new(config))),
    // The split face across the tile, the two knobs centred under it
    // (module-faces.md, The split face).
    panel: Panel::new(
        13,
        10,
        &[
            Widget::face(0, 0, 13, 7, &RING_FACE),
            Widget::knob(3, 7, "frequency"),
            Widget::knob(6, 7, "mix").wide(5),
        ],
    )
    .spoken(spoken_line),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// Ring Modulator's picture: an example tone at 440 Hz, and the difference
/// and the sum it splits into, Frequency away on each side. The handle is on
/// the sum: along for Frequency, up for Mix (module-faces.md, The split
/// face).
static RING_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Split,
    handles: &[Handle::both("frequency", "mix")],
    reads: &[],
    mode: None,
    draws: FaceDraw::Split(SplitDraw {
        tone: 440.0,
        spacing: "frequency",
        levels,
        replaced_by: "modulator",
    }),
};

/// The levels of a tone's three parts at the output, linear: what is left
/// of it, and each of the difference and the sum. `sin a × sin b` is half
/// the difference less half the sum, so from `in × (1 - mix + mix × m)` the
/// tone keeps `1 - mix` and each side takes `mix / 2` (shapers.md, rule 27).
fn levels(params: &[f32]) -> [f32; 2] {
    let mix = params[Ring::MIX];
    [1.0 - mix, mix * 0.5]
}

/// A frequency as the spoken line says it, in the knob's steps with no
/// trailing zeros: "0.25 Hz" below 10 Hz, "100 Hz" below 1 kHz, and
/// kilohertz to a tenth from there, "1.5 kHz" and "8 kHz".
fn frequency_words(hz: f32) -> String {
    let hz = f64::from(hz);
    if hz.round() >= 1_000.0 {
        format!("{} kHz", (hz / 100.0).round() / 10.0)
    } else if hz >= 9.995 {
        format!("{} Hz", hz.round())
    } else {
        format!("{} Hz", (hz * 100.0).round() / 100.0)
    }
}

/// The tile's spoken line, until its face is built (rule 34): "Ring
/// Modulator, ring mix. Own sine 100 Hz." The mix's value text in lower
/// case comes before "mix". At mix 0 the line stops after "dry mix.", and
/// with a cable in `modulator` it says "Modulated by a cable. Frequency not
/// used." in place of the own sine.
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    // "AM" is a name and keeps its capitals: "AM mix".
    let mix = RING.params[Ring::MIX].value_text(params[Ring::MIX]);
    let mix = if mix == MIX_WORDS.middle {
        mix
    } else {
        mix.to_lowercase()
    };
    let mut line = format!("Ring Modulator, {mix} mix.");
    if params[Ring::MIX] <= RING.params[Ring::MIX].min {
        return line;
    }
    if read.is_cabled(Ring::MOD_IN) {
        line.push_str(" Modulated by a cable. Frequency not used.");
    } else {
        line.push_str(&format!(" Own sine {}.", frequency_words(params[Ring::FREQUENCY])));
    }
    line
}

/// State for `core.fx.ring`: one channel.
#[derive(Clone)]
struct Ring {
    sample_rate: f32,
    mix: Smoothed,
    /// The frequency as a pitch: it glides in pitch, as the knob's
    /// logarithmic position does.
    frequency: Smoothed,
    /// The frequency's target in Hz, used as it is once the glide settles.
    frequency_hz: f32,
    /// The own sine's phase (rule 29). It runs while a cable is in, so the
    /// sine is ready when the cable is pulled (rule 28).
    phasor: Phasor,
    /// Which source `m` plays: member 0 is the own sine, 1 the cable. It
    /// fades over 5 ms when the source changes (rule 28).
    source: MemberFade,
    /// False after `new` and `reset`, until the first call takes its
    /// source with no fade (rule 28).
    started: bool,
    /// The source the last frame faded toward: `OWN` or `CABLE`.
    target: usize,
    /// The cable member's value on the last frame, with its offset.
    last_cable: f32,
    /// Added to the cable member so it does not step when the source
    /// changes. A voice that falls past a narrower bundle reads the
    /// default 0 at once, with no engine fade, and the fade away from the
    /// cable starts from its last value instead (rule 28). The offset
    /// moves to 0 in a straight line over the switch.
    cable_offset: f32,
    /// How far `cable_offset` moves toward 0 each frame.
    offset_step: f32,
    /// Frames left until `cable_offset` is exactly 0.
    offset_frames: u32,
}

impl Ring {
    const IN: usize = input_index!(RING, "in");
    const MOD_IN: usize = input_index!(RING, "modulator");
    const MIX: usize = param_index!(RING, "mix");
    const FREQUENCY: usize = param_index!(RING, "frequency");
    /// The member of `source` that plays the own sine.
    const OWN: usize = 0;
    /// The member of `source` that plays the cable.
    const CABLE: usize = 1;

    fn new(config: &ModuleConfig) -> Self {
        let params = RING.params;
        let rate = config.sample_rate;
        let frequency = params[Self::FREQUENCY].default;
        Self {
            sample_rate: rate,
            mix: Smoothed::new(
                params[Self::MIX].default,
                rate,
                params[Self::MIX].options.smooth_seconds,
            ),
            frequency: Smoothed::new(
                pitch::from_hz(frequency),
                rate,
                params[Self::FREQUENCY].options.smooth_seconds,
            ),
            frequency_hz: frequency,
            phasor: Phasor::new(),
            source: MemberFade::new((SWITCH_SECONDS * rate).round() as u32, Self::OWN),
            started: false,
            target: Self::OWN,
            last_cable: 0.0,
            cable_offset: 0.0,
            offset_step: 0.0,
            offset_frames: 0,
        }
    }
}

impl Module for Ring {
    /// Takes the running state of another instance (ADR-0022): the own
    /// sine's phase and the source's fade go on where they were.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        // A voice past a narrower `modulator` bundle reads the default too, so it
        // plays the own sine (rule 28).
        let target = if io.uses_default(Self::MOD_IN) {
            Self::OWN
        } else {
            Self::CABLE
        };
        if !self.started {
            self.source.reset(target);
            self.started = true;
            // The first source is no change, so it gets no offset.
            self.target = target;
        }
        let (mix_p, frequency_p) = (io.param(Self::MIX), io.param(Self::FREQUENCY));
        // `split` binds by position: `in`, then `modulator`, then `out`.
        const { assert!(Self::IN == 0 && Self::MOD_IN == 1) };
        let ([input, modulator], [out]) = io.split::<2, 1>();
        if target != self.target
            && let Some(&first) = modulator.first()
        {
            // The cable member goes on from where it was, and the offset
            // that keeps it there falls to 0 over the switch.
            let frames = (SWITCH_SECONDS * self.sample_rate).round().max(1.0);
            self.cable_offset = self.last_cable - kudelma_dsp::guard(first);
            self.offset_step = self.cable_offset / frames;
            self.offset_frames = frames as u32;
        }
        self.target = target;
        for i in 0..input.len() {
            let dry = kudelma_dsp::guard(input[i]);
            // The frequency glides in pitch, and once it settles it is the
            // target in Hz exactly. An assigned frequency arrives in Hz.
            let pitch = self.frequency.tick();
            let glided = if self.frequency.gliding().is_some() {
                pitch::to_hz(pitch)
            } else {
                self.frequency_hz
            };
            let hz = kudelma_dsp::guard(frequency_p.at_or(i, glided)).clamp(0.1, 20_000.0);
            let own = sine(self.phasor.phase() as f32);
            self.phasor.advance(Phasor::step_for(hz, self.sample_rate));

            let cable = kudelma_dsp::guard(modulator[i]) + self.cable_offset;
            self.last_cable = cable;
            if self.offset_frames > 0 {
                self.offset_frames -= 1;
                self.cable_offset = if self.offset_frames == 0 {
                    0.0
                } else {
                    self.cable_offset - self.offset_step
                };
            }
            let blend = self.source.tick_with(target, Law::Linear);
            let member = |m: usize| if m == Self::OWN { own } else { cable };
            let mut m = blend.gain_to * member(blend.to);
            if blend.from != blend.to {
                m += blend.gain_from * member(blend.from);
            }

            let mix = kudelma_dsp::guard(mix_p.at_or(i, self.mix.tick())).clamp(0.0, 1.0);
            out[i] = dry * (1.0 - mix + mix * m);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MIX => self.mix.set_target(value),
            Self::FREQUENCY => {
                self.frequency.set_target(pitch::from_hz(value));
                self.frequency_hz = value;
            }
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::MIX => self.mix.gliding(),
            Self::FREQUENCY => self.frequency.gliding().map(pitch::to_hz),
            _ => None,
        }
    }

    /// The own sine's phase to 0, the glides settled, and the next call
    /// takes its source with no fade (rules 28 and 29).
    fn reset(&mut self) {
        for smoothed in [&mut self.mix, &mut self.frequency] {
            smoothed.reset(smoothed.target());
        }
        self.phasor = Phasor::new();
        self.started = false;
        self.last_cable = 0.0;
        self.cable_offset = 0.0;
        self.offset_frames = 0;
    }
}

#[cfg(test)]
mod tests;
