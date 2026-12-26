//! The Phaser (MT-FX-02): a chain of all-pass sections swept by an own
//! phase, mixed with the dry signal so notches move through the sound.
//! Spec: `docs/design/phaser.md`. Explainer:
//! `docs/learn/phasing-and-flanging.md`. The chain is
//! [`kudelma_dsp::filter::phaser`].
//!
//! `phase` is an own phase (ADR-0042): with no cable the module runs its
//! sweep at Rate in hertz, or at a note length from the transport, and a
//! cable replaces it (ADR-0066).

use crate::clock::{NOTE_LENGTHS, rate_beats, rate_index};
use crate::fade::Fading;
use crate::mix::stereo_port;
use kudelma_core::{
    Channels, FillsRole, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec,
    PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, input_index, output_index,
    param_index, roles,
};
use kudelma_dsp::filter::one_pole::Coefficients;
use kudelma_dsp::filter::phaser::{MOST_FEEDBACK, Phaser as Chain};
use kudelma_dsp::oscillator::sine;
use kudelma_dsp::phase::Phasor;
use kudelma_rt::Smoothed;

use super::{OUTPUT_TOP, output_level};

/// The stage counts, in choice order (rule 1).
const STAGES: &[&str] = &["2", "4", "6", "8", "10", "12"];
/// Rate mode Hertz.
const HERTZ: &[u32] = &[0];
/// Rate mode Notes.
const NOTES: &[u32] = &[1];
/// "1 bar", the default note.
const ONE_BAR: f32 = 6.0;
/// How long the continuous knobs glide, and how long a change of stage
/// count fades, in seconds (rules 4 and 8).
const GLIDE_SECONDS: f32 = 0.01;
/// The lowest frequency a section is set to, in hertz (rule 2).
const LOWEST_HZ: f32 = 20.0;
/// The highest, as a share of the sample rate (rule 2).
const HIGHEST_SHARE: f32 = 0.45;

/// `core.fx.phaser`.
pub static PHASER: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.phaser",
    version: 1,
    name: "Phaser",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Sweeps a chain of all-pass stages and mixes it with the dry sound, so notches move up and down through it.",
    inputs: &[
        stereo_port("in", "In", "The sound to phase.", Channels::Stereo),
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The sweep's phase. With nothing patched, the module's own phase at Rate or Note length.",
            default: PortDefault::OwnPhase,
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The dry sound and the swept stages, mixed.",
        Channels::Stereo,
    )],
    params: &[
        ParamSpec {
            name: "stages",
            label: "Stages",
            description: "How many all-pass stages: each two make one notch.",
            min: 0.0,
            max: (STAGES.len() - 1) as f32,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(STAGES),
        ParamSpec {
            name: "rate_mode",
            label: "Rate mode",
            description: "Whether the sweep's rate is set in hertz or as a note at the tempo.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Hertz", "Notes"]),
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "How many sweeps a second.",
            min: 0.01,
            max: 10.0,
            default: 0.5,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("rate_mode", HERTZ),
        ParamSpec {
            name: "note",
            label: "Note length",
            description: "How long one sweep lasts, as a note at the tempo.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: ONE_BAR,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("rate_mode", NOTES),
        ParamSpec {
            name: "centre",
            label: "Centre",
            description: "The stages' frequency in the middle of the sweep.",
            min: 100.0,
            max: 5_000.0,
            default: 800.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "depth",
            label: "Depth",
            description: "How far the sweep moves above and below Centre.",
            min: 0.0,
            max: 4.0,
            default: 2.0,
            unit: "oct",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "feedback",
            label: "Feedback",
            description: "How much of the stages' output comes back to their input: ringing peaks between the notches. Far below 0 the peaks are where the notches were.",
            min: -MOST_FEEDBACK,
            max: MOST_FEEDBACK,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .percent()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "stereo_offset",
            label: "Stereo offset",
            description: "How far the right side's sweep runs ahead of the left's.",
            min: 0.0,
            max: 180.0,
            default: 90.0,
            unit: "°",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "How much of the swept stages: half gives the deepest notches.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
        output_level("The level of the mixed sound.", OUTPUT_TOP, GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Phaser::new(config))),
    panel: Panel::new(
        22,
        6,
        &[
            Widget::select(0, 0, "stages").wide(7),
            Widget::two_way(7, 0, "rate_mode").wide(7),
            Widget::select(15, 0, "note").wide(7),
            Widget::knob(0, 3, "rate"),
            Widget::knob(3, 3, "centre"),
            Widget::knob(6, 3, "depth"),
            Widget::knob(9, 3, "feedback"),
            Widget::knob(12, 3, "stereo_offset").captioned("Stereo"),
            Widget::knob(16, 3, "mix"),
            Widget::knob(19, 3, "output"),
        ],
    )
    .spoken(spoken_line),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// The tile's spoken line until its face is built (rule 10): "Phaser, 4
/// stages. Centre 800 Hz, depth 2 oct, rate 0.5 Hz. Feedback 50%." In
/// Notes the rate is the note length, and with a cable in `phase` it says
/// "swept by a cable".
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let text = |index: usize| PHASER.params[index].value_text(params[index]);
    let rate = if read.is_cabled(Phaser::PHASE_IN) {
        "swept by a cable".to_owned()
    } else if params[Phaser::RATE_MODE] >= 0.5 {
        format!("one sweep per {}", NOTE_LENGTHS[rate_index(params[Phaser::NOTE])])
    } else {
        format!("rate {}", text(Phaser::RATE))
    };
    format!(
        "Phaser, {} stages. Centre {}, depth {}, {rate}. Feedback {}.",
        stage_count(params[Phaser::STAGES]),
        text(Phaser::CENTRE),
        text(Phaser::DEPTH),
        text(Phaser::FEEDBACK),
    )
}

/// A stage count's chains, one per side. A change of count fades to fresh
/// chains (rule 4).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Chains {
    stages: usize,
    sides: [Chain; 2],
}

impl Chains {
    /// Chains at rest for `stages` sections.
    fn new(stages: usize) -> Self {
        Self {
            stages,
            sides: [Chain::new(); 2],
        }
    }
}

/// The stage count of a `stages` value: 2 to 12, even. NaN gives 2.
fn stage_count(value: f32) -> usize {
    let index = if value.is_nan() { 0.0 } else { value.round() };
    2 * (index.clamp(0.0, (STAGES.len() - 1) as f32) as usize + 1)
}

/// State for `core.fx.phaser`: both sides at once.
#[derive(Clone)]
struct Phaser {
    sample_rate: f32,
    chains: Fading<Chains>,
    stages: f32,
    rate_mode: f32,
    rate: f32,
    note: f32,
    /// The centre in pitch units, so it glides evenly in octaves.
    centre: Smoothed,
    depth: Smoothed,
    feedback: Smoothed,
    offset: Smoothed,
    mix: Smoothed,
    output: Smoothed,
    /// The own phase in Hertz. While the sweep follows the transport or a
    /// cable it holds the last phase used, so Hertz goes on from there.
    phasor: Phasor,
}

impl Phaser {
    const IN: usize = input_index!(PHASER, "in");
    const PHASE_IN: usize = input_index!(PHASER, "phase");
    const OUT: usize = output_index!(PHASER, "out");
    const STAGES: usize = param_index!(PHASER, "stages");
    const RATE_MODE: usize = param_index!(PHASER, "rate_mode");
    const RATE: usize = param_index!(PHASER, "rate");
    const NOTE: usize = param_index!(PHASER, "note");
    const CENTRE: usize = param_index!(PHASER, "centre");
    const DEPTH: usize = param_index!(PHASER, "depth");
    const FEEDBACK: usize = param_index!(PHASER, "feedback");
    const OFFSET: usize = param_index!(PHASER, "stereo_offset");
    const MIX: usize = param_index!(PHASER, "mix");
    const OUTPUT: usize = param_index!(PHASER, "output");

    fn new(config: &ModuleConfig) -> Self {
        let params = PHASER.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, GLIDE_SECONDS);
        let stages = params[Self::STAGES].default;
        Self {
            sample_rate: rate,
            chains: Fading::new(Chains::new(stage_count(stages)), (GLIDE_SECONDS * rate).round() as u32),
            stages,
            rate_mode: params[Self::RATE_MODE].default,
            rate: params[Self::RATE].default,
            note: params[Self::NOTE].default,
            centre: Smoothed::new(
                kudelma_core::signal::pitch::from_hz(params[Self::CENTRE].default),
                rate,
                GLIDE_SECONDS,
            ),
            depth: smoothed(Self::DEPTH),
            feedback: smoothed(Self::FEEDBACK),
            offset: smoothed(Self::OFFSET),
            mix: smoothed(Self::MIX),
            output: smoothed(Self::OUTPUT),
            phasor: Phasor::new(),
        }
    }

    /// The section setting for sweep value `w` (−1 to 1) at `centre_hz`
    /// and `depth` octaves, held between 20 Hz and 0.45 of the rate
    /// (rule 2).
    #[inline]
    fn coefficients(&self, centre_hz: f32, depth: f32, w: f32) -> Coefficients {
        let hz = centre_hz * (depth * w).exp2();
        let hz = if hz.is_nan() { centre_hz } else { hz };
        Coefficients::new(hz.clamp(LOWEST_HZ, HIGHEST_SHARE * self.sample_rate), self.sample_rate)
    }
}

/// A value that is not finite as `fallback`, and any other held to
/// `low..=high`.
#[inline]
fn held(value: f32, fallback: f32, low: f32, high: f32) -> f32 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        fallback
    }
}

impl Module for Phaser {
    /// Takes the running state of another instance (ADR-0022): the chains,
    /// the fade, and the own phase go on where they were.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (stages_p, rate_mode_p, rate_p, note_p) = (
            io.param(Self::STAGES),
            io.param(Self::RATE_MODE),
            io.param(Self::RATE),
            io.param(Self::NOTE),
        );
        let (centre_p, depth_p, feedback_p, offset_p) = (
            io.param(Self::CENTRE),
            io.param(Self::DEPTH),
            io.param(Self::FEEDBACK),
            io.param(Self::OFFSET),
        );
        let (mix_p, output_p) = (io.param(Self::MIX), io.param(Self::OUTPUT));
        // A voice past a narrower `phase` cable counts as unplugged.
        let cabled = !io.uses_default(Self::PHASE_IN);
        let transport = ctx.transport();
        let quarters = transport.quarters_per_bar();
        let [phase_in, _] = io.stereo_input(Self::PHASE_IN);
        let [left_in, right_in] = io.stereo_input(Self::IN);
        let [left_out, right_out] = io.stereo_output(Self::OUT);
        for i in 0..left_out.len() {
            let x = [kudelma_dsp::guard(left_in[i]), kudelma_dsp::guard(right_in[i])];

            // The sweep's phase (rule 5).
            let notes = rate_mode_p.at_or(i, self.rate_mode) >= 0.5;
            let p = if cabled {
                let p = f64::from(kudelma_dsp::phase::wrap(kudelma_dsp::guard(phase_in[i])));
                self.phasor.set(p);
                p
            } else if notes {
                let beats = rate_beats(rate_index(note_p.at_or(i, self.note)), quarters);
                let p = f64::from(transport.phase_at(i, beats));
                self.phasor.set(p);
                p
            } else {
                let hz = held(rate_p.at_or(i, self.rate), 0.5, 0.0, 1_000.0);
                let p = self.phasor.phase();
                self.phasor.advance(Phasor::step_for(hz, self.sample_rate));
                p
            };
            let offset = held(offset_p.at_or(i, self.offset.tick()), 0.0, 0.0, 180.0) / 360.0;
            let sweeps = [sine(p as f32), sine((p + f64::from(offset)) as f32)];

            let centre = centre_p.map_or(i, self.centre.tick(), kudelma_core::signal::pitch::from_hz);
            let centre_hz = held(
                kudelma_core::signal::pitch::to_hz(centre),
                800.0,
                1.0,
                0.5 * self.sample_rate,
            );
            let depth = held(depth_p.at_or(i, self.depth.tick()), 0.0, 0.0, 4.0);
            let feedback = held(
                feedback_p.at_or(i, self.feedback.tick()),
                0.0,
                -MOST_FEEDBACK,
                MOST_FEEDBACK,
            );
            let mix = held(mix_p.at_or(i, self.mix.tick()), 0.0, 0.0, 1.0);
            let output = held(output_p.at_or(i, self.output.tick()), 0.0, 0.0, OUTPUT_TOP);
            let coefficients = [
                self.coefficients(centre_hz, depth, sweeps[0]),
                self.coefficients(centre_hz, depth, sweeps[1]),
            ];

            let stages = stage_count(stages_p.at_or(i, self.stages));
            let target = self
                .chains
                .target(|chains| chains.stages == stages, |_| Chains::new(stages));
            let blend = self.chains.tick(target);
            let mut wet = [0.0; 2];
            let fading = blend.from != blend.to;
            let members = [(blend.to, blend.gain_to), (blend.from, blend.gain_from)];
            for &(member, gain) in &members[..if fading { 2 } else { 1 }] {
                let chains = self.chains.side_mut(member);
                let count = chains.stages;
                for side in 0..2 {
                    wet[side] += gain * chains.sides[side].tick(x[side], coefficients[side], count, feedback);
                }
            }
            // Linear mix (rule 3).
            left_out[i] = output * ((1.0 - mix) * x[0] + mix * wet[0]);
            right_out[i] = output * ((1.0 - mix) * x[1] + mix * wet[1]);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::STAGES => self.stages = value,
            Self::RATE_MODE => self.rate_mode = value,
            Self::RATE => self.rate = value,
            Self::NOTE => self.note = value,
            Self::CENTRE => self.centre.set_target(kudelma_core::signal::pitch::from_hz(value)),
            Self::DEPTH => self.depth.set_target(value),
            Self::FEEDBACK => self.feedback.set_target(value),
            Self::OFFSET => self.offset.set_target(value),
            Self::MIX => self.mix.set_target(value),
            Self::OUTPUT => self.output.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::CENTRE => self.centre.gliding().map(kudelma_core::signal::pitch::to_hz),
            Self::DEPTH => self.depth.gliding(),
            Self::FEEDBACK => self.feedback.gliding(),
            Self::OFFSET => self.offset.gliding(),
            Self::MIX => self.mix.gliding(),
            Self::OUTPUT => self.output.gliding(),
            _ => None,
        }
    }

    /// Clears the chains, starts the own phase at 0, and snaps the knobs
    /// to their targets.
    fn reset(&mut self) {
        self.chains.reset(Chains::new(stage_count(self.stages)));
        self.phasor = Phasor::new();
        for smoothed in [
            &mut self.centre,
            &mut self.depth,
            &mut self.feedback,
            &mut self.offset,
            &mut self.mix,
            &mut self.output,
        ] {
            smoothed.reset(smoothed.target());
        }
    }
}

#[cfg(test)]
mod tests;
