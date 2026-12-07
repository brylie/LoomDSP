//! The Bit Reducer (MT-SHAPE-02): lowers the bit depth and the sample rate
//! for digital grit. Spec: `docs/design/shapers.md`, Bit Reducer. The hold,
//! the rounding, and the dither are in [`loom_dsp::reduce`]; Smooth is a
//! [`loom_dsp::filter::svf`] low-pass. Explainer:
//! `docs/learn/distortion-and-aliasing.md`.

use crate::osc::{channel_seed, stream_channel};
use loom_core::signal::pitch;
use loom_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec,
    PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_core::{FillsRole, roles};
use loom_dsp::blend::{Law, MemberFade};
use loom_dsp::decibels::db_to_gain;
use loom_dsp::filter::svf::{self, Svf};
use loom_dsp::reduce::{Dither, Hold, round_to, step_size};
use loom_rt::Smoothed;

/// How long Smooth's crossfade lasts, and how long the continuous
/// parameters glide, in seconds (rules 4 and 23).
const GLIDE_SECONDS: f32 = 0.01;
/// The jitter stream's seed, before the channel is mixed in (rule 22).
const JITTER_SEED: u32 = 0x4A17_7E21;
/// The dither stream's seed, before the channel is mixed in: distinct from
/// the jitter's, so the two never draw the same numbers (ruling 12).
const DITHER_SEED: u32 = 0xD174_E5A3;
/// Smooth's cutoff as a share of the rate, and its ceiling as a share of
/// the sample rate (rule 23).
const SMOOTH_SHARE: f32 = 0.45;
/// Smooth's lowest cutoff, in Hz (rule 23).
const SMOOTH_FLOOR_HZ: f32 = 20.0;
/// How far, as a share, the cutoff moves before Smooth's settings are
/// worked out again (rule 23, ruling 14).
const SMOOTH_MOVE: f32 = 0.001;

/// `loom.distort.reducer`: a sample-and-hold, then rounding.
pub static REDUCER: ModuleDescriptor = ModuleDescriptor {
    id: "loom.distort.reducer",
    version: 1,
    name: "Bit Reducer",
    category: "Distortion",
    family: loom_core::Family::FiltersAndEffects,
    description: "Lowers the bit depth and the sample rate for digital grit, like a bit crusher.",
    inputs: &[PortSpec {
        name: "in",
        label: "Input",
        signal: SignalType::Audio,
        description: "The signal to reduce.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Output",
        signal: SignalType::Audio,
        description: "The reduced signal.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "bits",
            label: "Bits",
            description: "How many bits each sample keeps. At 1 bit with Dither off, a sample quieter than half scale rounds to 0.",
            min: 1.0,
            max: 24.0,
            default: 8.0,
            unit: "bits",
            options: ParamOptions::DEFAULT,
        }
        .reads_whole("bit")
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "How often a sample is taken and held. At or above the sample rate, every sample is taken.",
            min: 20.0,
            max: 96_000.0,
            default: 8_000.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "jitter",
            label: "Jitter",
            description: "Moves the length of each hold at random, around the rate.",
            min: 0.0,
            max: 100.0,
            default: 0.0,
            unit: "%",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "dither",
            label: "Dither",
            description: "Adds a little noise before rounding. The grit sounds smoother and less buzzy. Silent input then gives hiss.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        ParamSpec {
            name: "smooth",
            label: "Smooth",
            description: "Softens the steps of the hold.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0 is the input alone, and 1 is the reduced signal alone.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "output",
            label: "Output",
            description: "The level after everything else.",
            min: -24.0,
            max: 24.0,
            default: 0.0,
            unit: "dB",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Reducer::new(config))),
    panel: Panel::new(
        11,
        8,
        &[
            Widget::toggle(2, 0, "smooth"),
            Widget::toggle(6, 0, "dither"),
            Widget::knob(0, 2, "rate"),
            Widget::knob(4, 2, "jitter"),
            Widget::knob(8, 2, "bits"),
            Widget::knob(2, 5, "mix"),
            Widget::knob(6, 5, "output"),
        ],
    )
    .spoken(spoken_line),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// A rate as the spoken line says it: whole hertz below 1 kHz, "500 Hz",
/// and kilohertz to a tenth from there, with no ".0": "8 kHz", "8.5 kHz".
fn rate_words(hz: f32) -> String {
    // Rounded first, so 999.6 Hz reads "1 kHz", not "1000 Hz".
    let whole = hz.round();
    if whole >= 1_000.0 {
        format!("{} kHz", (hz / 100.0).round() / 10.0)
    } else {
        format!("{whole} Hz")
    }
}

/// The tile's spoken line, until its face is built (rule 26): "Bit
/// Reducer. 8 bits at 8 kHz, jitter 0%, mix 100%.", with ", dither" and
/// ", smooth" before the mix while they are on.
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let bits = REDUCER.params[Reducer::BITS].value_text(params[Reducer::BITS]);
    let rate = rate_words(params[Reducer::RATE]);
    let jitter = params[Reducer::JITTER].round() + 0.0;
    let mut line = format!("Bit Reducer. {bits} at {rate}, jitter {jitter}%");
    if params[Reducer::DITHER] >= 0.5 {
        line.push_str(", dither");
    }
    if params[Reducer::SMOOTH] >= 0.5 {
        line.push_str(", smooth");
    }
    let mix = (params[Reducer::MIX] * 100.0).round() + 0.0;
    line.push_str(&format!(", mix {mix}%."));
    line
}

/// Smooth's cutoff for a nominal `rate` (rule 23): `0.45 × rate`, held
/// between 20 Hz and `0.45 × f_s`.
#[inline]
fn smooth_cutoff(rate: f32, sample_rate: f32) -> f32 {
    (SMOOTH_SHARE * rate).clamp(SMOOTH_FLOOR_HZ, SMOOTH_SHARE * sample_rate)
}

/// State for `loom.distort.reducer`: one channel.
#[derive(Clone)]
struct Reducer {
    sample_rate: f32,
    bits: Smoothed,
    /// The rate as a pitch: it glides in pitch, as the knob's logarithmic
    /// position does, so the engine's glide and the module's match.
    rate: Smoothed,
    /// The rate's target in Hz, used as it is once the glide settles: a
    /// trip through pitch in `f32` reads 8 kHz back as 7999.9995 Hz, and
    /// the first hold would be a frame too long (rule 18).
    rate_hz: f32,
    jitter: Smoothed,
    mix: Smoothed,
    output: Smoothed,
    dither_on: bool,
    smooth_on: bool,
    hold: Hold,
    dither: Dither,
    /// The rounded sample the hold keeps (rule 17).
    held: f32,
    /// Smooth's low-pass, which runs while Smooth is off too (rule 23).
    filter: Svf,
    coefficients: svf::Coefficients,
    /// The cutoff the coefficients are for.
    cutoff: f32,
    /// Smooth's crossfade: member 0 is the plain hold, 1 the filtered one.
    fade: MemberFade,
    /// The stream index the seeds were mixed with (rule 22).
    channel: usize,
}

impl Reducer {
    const BITS: usize = REDUCER.param_index("bits").unwrap();
    const RATE: usize = REDUCER.param_index("rate").unwrap();
    const JITTER: usize = REDUCER.param_index("jitter").unwrap();
    const DITHER: usize = REDUCER.param_index("dither").unwrap();
    const SMOOTH: usize = REDUCER.param_index("smooth").unwrap();
    const MIX: usize = REDUCER.param_index("mix").unwrap();
    const OUTPUT: usize = REDUCER.param_index("output").unwrap();

    fn new(config: &ModuleConfig) -> Self {
        let params = REDUCER.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, params[index].options.smooth_seconds);
        let smooth_on = params[Self::SMOOTH].default >= 0.5;
        let cutoff = smooth_cutoff(params[Self::RATE].default, rate);
        let rate_default = params[Self::RATE].default;
        Self {
            sample_rate: rate,
            bits: smoothed(Self::BITS),
            rate: Smoothed::new(
                pitch::from_hz(rate_default),
                rate,
                params[Self::RATE].options.smooth_seconds,
            ),
            rate_hz: rate_default,
            jitter: smoothed(Self::JITTER),
            mix: smoothed(Self::MIX),
            output: smoothed(Self::OUTPUT),
            dither_on: params[Self::DITHER].default >= 0.5,
            smooth_on,
            hold: Hold::new(channel_seed(JITTER_SEED, 0)),
            dither: Dither::new(channel_seed(DITHER_SEED, 0)),
            held: 0.0,
            filter: Svf::new(),
            coefficients: svf::Coefficients::new(cutoff, core::f32::consts::SQRT_2, rate),
            cutoff,
            fade: MemberFade::new((GLIDE_SECONDS * rate).round() as u32, usize::from(smooth_on)),
            channel: 0,
        }
    }

    /// Starts both streams again from their seeds with `channel` mixed in,
    /// and keeps the hold's phase (rule 22).
    fn restart_streams(&mut self, channel: usize) {
        self.channel = channel;
        self.hold.restart(channel_seed(JITTER_SEED, channel));
        self.dither.restart(channel_seed(DITHER_SEED, channel));
    }
}

impl Module for Reducer {
    /// Takes the running state of another instance (ADR-0022). The copy
    /// keeps the other's stream index, so the first frame on another channel
    /// or voice restarts its streams with its own (rule 22).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let channel = stream_channel(ctx);
        if channel != self.channel {
            self.restart_streams(channel);
        }
        let (bits_p, rate_p, jitter_p) = (io.param(Self::BITS), io.param(Self::RATE), io.param(Self::JITTER));
        let (dither_p, smooth_p) = (io.param(Self::DITHER), io.param(Self::SMOOTH));
        let (mix_p, output_p) = (io.param(Self::MIX), io.param(Self::OUTPUT));
        // `split` binds by position: `in`, then `out`.
        let ([input], [out]) = io.split::<1, 1>();
        for i in 0..input.len() {
            let dry = loom_dsp::guard(input[i]);
            // The guards are a defence: the engine maps every assigned
            // value through the parameter, so none is NaN or infinite. If
            // one were, it would play as 0, held to the range, and not stay
            // in the hold or Smooth's filter (rule 3).
            let bits = loom_dsp::guard(bits_p.at_or(i, self.bits.tick())).clamp(1.0, 24.0);
            // The rate glides in pitch, and once it settles it is the
            // target in Hz exactly. An assigned rate arrives in Hz and is
            // used as it is, so a depth 0 assignment plays the same bits.
            let pitch = self.rate.tick();
            let glided = if self.rate.gliding().is_some() {
                pitch::to_hz(pitch)
            } else {
                self.rate_hz
            };
            let rate = rate_p.at_or(i, glided);
            let rate = loom_dsp::guard(rate).clamp(20.0, 96_000.0);
            let jitter = loom_dsp::guard(jitter_p.at_or(i, self.jitter.tick())).clamp(0.0, 100.0) / 100.0;
            let dithering = dither_p.at_or(i, f32::from(u8::from(self.dither_on))) >= 0.5;
            let smoothing = smooth_p.at_or(i, f32::from(u8::from(self.smooth_on))) >= 0.5;

            // A sample is taken, then rounded with this frame's step, and the
            // rounded value is held (rule 17). The dither is drawn at every
            // take, on or off, so turning it on does not shift the stream.
            if self.hold.tick(Hold::step(rate, self.sample_rate), jitter) {
                let q = step_size(bits);
                let noise = self.dither.draw(q);
                self.held = round_to(if dithering { dry + noise } else { dry }, q);
            }

            // Smooth follows the nominal rate, and runs while it is off, so
            // turning it on fades from a live state (rule 23).
            let cutoff = smooth_cutoff(rate, self.sample_rate);
            if (cutoff - self.cutoff).abs() > SMOOTH_MOVE * self.cutoff {
                self.cutoff = cutoff;
                self.coefficients = svf::Coefficients::new(cutoff, core::f32::consts::SQRT_2, self.sample_rate);
            }
            let filtered = self.filter.tick(self.held, self.coefficients).low;
            let blend = self.fade.tick_with(usize::from(smoothing), Law::Linear);
            let member = |m: usize| if m == 0 { self.held } else { filtered };
            let mut wet = blend.gain_to * member(blend.to);
            if blend.from != blend.to {
                wet += blend.gain_from * member(blend.from);
            }

            let mix = loom_dsp::guard(mix_p.at_or(i, self.mix.tick())).clamp(0.0, 1.0);
            let gain = db_to_gain(loom_dsp::guard(output_p.at_or(i, self.output.tick())));
            out[i] = gain * ((1.0 - mix) * dry + mix * wet);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::BITS => self.bits.set_target(value),
            Self::RATE => {
                self.rate.set_target(pitch::from_hz(value));
                self.rate_hz = value;
            }
            Self::JITTER => self.jitter.set_target(value),
            Self::DITHER => self.dither_on = value >= 0.5,
            Self::SMOOTH => self.smooth_on = value >= 0.5,
            Self::MIX => self.mix.set_target(value),
            Self::OUTPUT => self.output.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::BITS => self.bits.gliding(),
            Self::RATE => self.rate.gliding().map(pitch::to_hz),
            Self::JITTER => self.jitter.gliding(),
            Self::MIX => self.mix.gliding(),
            Self::OUTPUT => self.output.gliding(),
            _ => None,
        }
    }

    /// The phase to 1, so the next frame is taken; both streams from their
    /// seeds; the filter and the crossfade cleared (rule 25).
    fn reset(&mut self) {
        for smoothed in [
            &mut self.bits,
            &mut self.rate,
            &mut self.jitter,
            &mut self.mix,
            &mut self.output,
        ] {
            smoothed.reset(smoothed.target());
        }
        self.hold.reset();
        self.dither.reset();
        self.held = 0.0;
        self.filter.reset();
        self.cutoff = smooth_cutoff(self.rate_hz, self.sample_rate);
        self.coefficients = svf::Coefficients::new(self.cutoff, core::f32::consts::SQRT_2, self.sample_rate);
        self.fade.reset(usize::from(self.smooth_on));
    }
}

#[cfg(test)]
mod tests;
