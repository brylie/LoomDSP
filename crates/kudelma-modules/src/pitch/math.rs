//! Pitch Math (MT-PITCH-01): moves a pitch by scale steps, octaves,
//! semitones, and a frequency ratio, adds a second pitch, and gives a pair
//! spread around the result (`docs/design/note-effects.md`, Pitch math).
//!
//! It runs once per voice: its inputs are `Downmix`, so a note bundle makes
//! the engine copy it (note effects, rule 4). The scale steps are
//! `kudelma_theory::snap::steps_from`, in cents, in `f64`, on the scale the
//! `scale` setting picks (note effects, rule 5).

use super::picture::LINE_ROWS;
use super::{own_scale, own_scale_slot, scale_param, step_pitch};
use kudelma_core::scale::Scale;
use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PitchJoin, PitchLine,
    PitchLineDraw, PitchLineInput, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget,
    data_index, input_index, output_index, param_index,
};
use kudelma_rt::Smoothed;
use kudelma_theory::snap::CENTS_PER_PITCH;

/// A pitch port of Pitch Math: `Downmix` for an input, so a bundle copies
/// the module per voice, and `PerChannel` for an output.
const fn pitch_port(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    channels: Channels,
) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal: SignalType::Pitch,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels,
    }
}

/// A whole-number move of Pitch Math, from `min` to `max`, default `default`.
const fn whole(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    (min, max, default): (f32, f32, f32),
    unit: &'static str,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min,
        max,
        default,
        unit,
        options: ParamOptions::DEFAULT,
    }
    .integer()
}

/// Its face: the pitch that arrives, and where it is moved to.
static LINE: kudelma_core::FaceSpec = crate::math::line_face(
    &[],
    kudelma_core::LineForm::Pitch(PitchLineDraw {
        input: "pitch",
        output: "pitch",
        own_scale: Some("scale"),
        line: pitch_math_line,
    }),
);

/// What the face draws and says (module-faces.md, The pitch line).
pub fn pitch_math_line(input: &PitchLineInput<'_>) -> PitchLine {
    let half = f64::from(input.params[PitchMath::SPREAD].max(0.0)) / 2.0;
    let spread = half > 0.0;
    PitchLine {
        notes: super::picture::notes(input, input.scale(input.params[PitchMath::SCALE] >= 0.5)),
        threshold: None,
        join: PitchJoin::Walk,
        pair: input
            .both()
            .filter(|_| spread)
            .map(|(_, out)| [-half, half].map(|cents| (f64::from(out) + cents / CENTS_PER_PITCH) as f32)),
        words: input
            .both()
            .map(|(from, to)| {
                let (said, size) = (super::picture::said_note, super::picture::said_size);
                let cents = half.round() as i64;
                let pair = if spread {
                    format!(" Low minus {}, high plus {}.", size(cents), size(cents))
                } else {
                    String::new()
                };
                format!("{} to {}.{pair}", said(from), said(to))
            })
            .into_iter()
            .collect(),
    }
}

/// `core.pitch.math` (MT-PITCH-01): moves a pitch by scale steps, octaves,
/// semitones, and a ratio, adds a second pitch, and gives a pair spread
/// around it.
pub static MATH: ModuleDescriptor = ModuleDescriptor {
    id: "core.pitch.math",
    version: 1,
    name: "Pitch Math",
    category: "Pitch",
    family: kudelma_core::Family::NotesAndPitch,
    description: "Moves a pitch by scale steps, octaves, semitones, or a ratio, adds a second pitch, and gives a pair spread around it.",
    inputs: &[
        pitch_port("pitch", "Pitch", "The pitch to move. 0 is middle C.", Channels::Downmix),
        pitch_port(
            "add",
            "Add",
            "A second pitch added to the result, at 0.1 per octave.",
            Channels::Downmix,
        ),
    ],
    outputs: &[
        pitch_port("pitch", "Pitch", "The moved pitch.", Channels::PerChannel),
        pitch_port("low", "Low", "The pitch less half the spread.", Channels::PerChannel),
        pitch_port("high", "High", "The pitch plus half the spread.", Channels::PerChannel),
    ],
    params: &[
        whole(
            "scale_steps",
            "Scale steps",
            "Moves the pitch along the scale by this many notes.",
            (-24.0, 24.0, 0.0),
            "",
        )
        .signed(),
        whole(
            "octave",
            "Octave",
            "Moves the pitch by whole octaves.",
            (-4.0, 4.0, 0.0),
            "oct",
        )
        .signed(),
        whole(
            "semitones",
            "Semitones",
            "Moves the pitch by semitones.",
            (-12.0, 12.0, 0.0),
            "st",
        )
        .signed(),
        whole(
            "ratio_top",
            "Ratio top",
            "The top of a frequency ratio: 3 over 2 is a fifth.",
            (1.0, 16.0, 1.0),
            "",
        ),
        whole(
            "ratio_bottom",
            "Ratio bottom",
            "The bottom of a frequency ratio: 3 over 2 is a fifth.",
            (1.0, 16.0, 1.0),
            "",
        ),
        ParamSpec {
            name: "spread",
            label: "Spread",
            description: "How far apart the Low and High outputs are, centred on the pitch.",
            min: 0.0,
            max: 1_200.0,
            default: 0.0,
            unit: "cents",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.005),
        scale_param(
            "Patch: scale steps follow the patch's scale. Own: this module's own scale, over the patch tuning.",
        ),
    ],
    role: ModuleRole::Dsp(|config| Box::new(PitchMath::new(config.sample_rate))),
    panel: Panel::new(
        15,
        LINE_ROWS + 6,
        &[
            Widget::face(0, 0, 15, LINE_ROWS, &LINE),
            Widget::number(0, LINE_ROWS, "scale_steps"),
            Widget::number(5, LINE_ROWS, "octave"),
            Widget::number(10, LINE_ROWS, "semitones"),
            Widget::number(0, LINE_ROWS + 3, "ratio_top"),
            Widget::number(5, LINE_ROWS + 3, "ratio_bottom"),
            Widget::knob(11, LINE_ROWS + 3, "spread"),
        ],
    ),
    displays: &[],
    data: &[own_scale_slot(
        "The module's own scale, used when Scale is Own, with one cell per step of the tuning and every note on to start.",
    )],
    roles: &[],
};

/// One voice of Pitch Math.
#[derive(Clone)]
struct PitchMath {
    /// The stored whole-number moves: scale steps, octave, semitones, ratio
    /// top, and ratio bottom, in the order of `WHOLE`.
    whole: [f32; 5],
    /// The spread in cents, gliding over 5 ms.
    spread: Smoothed,
    /// The module's own scale, rather than the patch's.
    own: bool,
}

impl PitchMath {
    const PITCH_IN: usize = input_index!(MATH, "pitch");
    const ADD_IN: usize = input_index!(MATH, "add");
    const PITCH_OUT: usize = output_index!(MATH, "pitch");
    const LOW_OUT: usize = output_index!(MATH, "low");
    const HIGH_OUT: usize = output_index!(MATH, "high");
    const SCALE_STEPS: usize = param_index!(MATH, "scale_steps");
    const OCTAVE: usize = param_index!(MATH, "octave");
    const SEMITONES: usize = param_index!(MATH, "semitones");
    const RATIO_TOP: usize = param_index!(MATH, "ratio_top");
    const RATIO_BOTTOM: usize = param_index!(MATH, "ratio_bottom");
    const SPREAD: usize = param_index!(MATH, "spread");
    const SCALE: usize = param_index!(MATH, "scale");
    const SCALE_DATA: usize = data_index!(MATH, "scale");
    /// The whole-number moves, in the order of `whole`.
    const WHOLE: [usize; 5] = [
        Self::SCALE_STEPS,
        Self::OCTAVE,
        Self::SEMITONES,
        Self::RATIO_TOP,
        Self::RATIO_BOTTOM,
    ];

    /// A voice with every parameter at its default.
    fn new(sample_rate: f32) -> Self {
        let spread = &MATH.params[Self::SPREAD];
        Self {
            whole: Self::WHOLE.map(|index| MATH.params[index].default),
            spread: Smoothed::new(spread.default, sample_rate, spread.options.smooth_seconds),
            own: false,
        }
    }

    /// A whole-number move read on a frame: rounded and kept in its range,
    /// so a modulation lands on whole values.
    fn whole_at(index: usize, value: f32) -> i32 {
        let spec = &MATH.params[index];
        // A NaN from a modulation reads as the default.
        let value = if value.is_finite() { value } else { spec.default };
        value.round().clamp(spec.min, spec.max) as i32
    }

    /// Moves `pitch` by every move but `add`, in the spec's order: scale
    /// steps first, on the input's own note, then octave, semitones, and
    /// ratio. 0 everywhere returns `pitch` unchanged.
    fn moved(tuning: &kudelma_core::scale::Tuning, scale: Scale, pitch: f64, moves: [i32; 5]) -> f64 {
        let [steps, octave, semitones, top, bottom] = moves;
        let stepped = step_pitch(tuning, scale, pitch, steps);
        let ratio = if top == bottom {
            0.0
        } else {
            kudelma_dsp::exact::log2(f64::from(top) / f64::from(bottom)) / 10.0
        };
        let offset = f64::from(octave) * 0.1 + f64::from(semitones) * 0.1 / 12.0 + ratio;
        // Added only when it moves the pitch, so −0.0 stays −0.0.
        if offset == 0.0 { stepped } else { stepped + offset }
    }
}

impl Module for PitchMath {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let tuning = *ctx.tuning();
        let count = tuning.count();
        let own = self.own.then(|| own_scale(io, Self::SCALE_DATA, count));
        let params = Self::WHOLE.map(|index| io.param(index));
        let spread_param = io.param(Self::SPREAD);
        for frame in 0..io.frames() {
            let moves = std::array::from_fn(|i| Self::whole_at(Self::WHOLE[i], params[i].at_or(frame, self.whole[i])));
            let scale = own.unwrap_or_else(|| ctx.scale_at(frame).scale.fit(count));
            let input = io.input(Self::PITCH_IN)[frame];
            let add = io.input(Self::ADD_IN)[frame];
            // A non-finite input reads as 0 for the frame (rule 6).
            let input = if input.is_finite() { f64::from(input) } else { 0.0 };
            let add = if add.is_finite() { f64::from(add) } else { 0.0 };
            let moved = Self::moved(&tuning, scale, input, moves);
            let pitch = if add == 0.0 { moved } else { moved + add };
            let spread = spread_param.at_or(frame, self.spread.tick());
            let half = f64::from(spread.max(0.0)) / 2.0 / CENTS_PER_PITCH;
            // A sum past the largest f32 is held there (`hold_finite`).
            io.output(Self::PITCH_OUT)[frame] = hold_finite(pitch as f32);
            io.output(Self::LOW_OUT)[frame] = hold_finite((pitch - half) as f32);
            io.output(Self::HIGH_OUT)[frame] = hold_finite((pitch + half) as f32);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if let Some(slot) = Self::WHOLE.iter().position(|&whole| whole == index) {
            self.whole[slot] = value;
        } else if index == Self::SPREAD {
            self.spread.set_target(value);
        } else if index == Self::SCALE {
            self.own = value >= 0.5;
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::SPREAD {
            self.spread.gliding()
        } else {
            None
        }
    }

    fn reset(&mut self) {
        let target = self.spread.target();
        self.spread.reset(target);
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }
}
