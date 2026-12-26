//! Stutter (MT-FX-04): while its `repeat` gate is high it loops the
//! slice that began when the gate rose, forwards or backwards, and while
//! its `stop` gate is high the sound slows to a halt, as a tape or a
//! turntable losing power. Spec: `docs/design/buffer-repeat.md`.
//!
//! Two stages, a side each. The repeat stage records the slice into a
//! private buffer and loops it with a 2 ms splice at each seam. The stop
//! stage writes the repeat stage's output into a delay line and reads it
//! ever later as the speed falls. Every buffer is allocated in `new`, never
//! in `process`, and every rule counts frames.

use crate::clock::NOTE_LENGTHS;
use crate::mix::stereo_port;
use kudelma_core::signal::GateReader;
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, FillsRole, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Tempo,
    Widget, input_index, output_index, param_index, roles,
};
use kudelma_dsp::delay::DelayLine;
use kudelma_rt::Smoothed;

use super::{OUTPUT_TOP, output_level};
use caught::Caught;
use face::{STUTTER_FACE, asked_seconds};

/// What the face shows of the sound.
mod caught;
/// Its face.
mod face;

/// Time mode Seconds.
const SECONDS: &[u32] = &[0];
/// Time mode Notes.
const NOTES: &[u32] = &[1];
/// "1/16", the default note.
const SIXTEENTH: f32 = 18.0;
/// The longest slice, in seconds (rule 1).
const LONGEST: f32 = 4.0;
/// The splice at each seam and at the gate's fall, in seconds (rule 4).
const SPLICE_SECONDS: f32 = 0.002;
/// The fade back to the sound after a stop, in seconds (rule 5).
const RETURN_SECONDS: f32 = 0.005;
/// The longest stop, in seconds (rule 5).
const LONGEST_STOP: f32 = 4.0;
/// The share of the speed over which a stop fades to silence (rule 5).
const HALT_SHARE: f32 = 0.05;
/// How long the continuous knobs glide, in seconds.
const GLIDE_SECONDS: f32 = 0.01;

/// `core.fx.stutter`.
pub static BUFFER_REPEAT: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.stutter",
    version: 1,
    name: "Stutter",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "A buffer repeat: it loops a slice of the sound while its Repeat gate is high, forwards or backwards, and slows the sound to a halt while its Stop gate is high.",
    inputs: &[
        stereo_port("in", "In", "The sound to repeat.", Channels::Stereo),
        PortSpec {
            name: "repeat",
            label: "Repeat",
            signal: SignalType::Gate,
            description: "Going high starts a slice at that moment; while high, the slice repeats; going low returns to the sound.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "stop",
            label: "Stop",
            signal: SignalType::Gate,
            description: "Going high slows the sound to a halt over Stop time; going low brings the sound back.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The sound, repeated or slowed, mixed with the dry sound.",
        Channels::Stereo,
    )],
    params: &[
        ParamSpec {
            name: "time_mode",
            label: "Time mode",
            description: "Whether the slice's length is set in seconds or as a note at the tempo.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Seconds", "Notes"]),
        ParamSpec {
            name: "length",
            label: "Length",
            description: "How long the slice is.",
            min: 0.01,
            max: 2.0,
            default: 0.125,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("time_mode", SECONDS),
        ParamSpec {
            name: "note",
            label: "Note length",
            description: "How long the slice is, as a note at the tempo. A slice longer than 4 s is cut to 4 s.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: SIXTEENTH,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("time_mode", NOTES),
        ParamSpec {
            name: "reverse",
            label: "Reverse",
            description: "Plays each repeat after the first from its end to its start.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        ParamSpec {
            name: "stop_time",
            label: "Stop time",
            description: "How long the sound takes to slow to a halt.",
            min: 0.05,
            max: LONGEST_STOP,
            default: 1.0,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "How much of the repeated or slowed sound: at 100% it replaces the dry sound.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
        output_level("The level of the mixed sound.", OUTPUT_TOP, GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(BufferRepeat::new(config))),
    panel: Panel::new(
        17,
        11,
        &[
            Widget::face(0, 0, 17, 5, &STUTTER_FACE),
            // The button says its whole word: a cut word reads as a fault.
            Widget::two_way(0, 5, "time_mode").wide(6),
            Widget::select(6, 5, "note").wide(7),
            Widget::toggle(13, 5, "reverse").lettered("Reverse").wide(4).high(3),
            Widget::knob(1, 8, "length"),
            Widget::knob(5, 8, "stop_time"),
            Widget::knob(9, 8, "mix"),
            Widget::knob(13, 8, "output"),
        ],
    ),
    // The face asks for frames only while this is 1, so a silent Stutter
    // costs no redraw.
    displays: &[DisplaySpec {
        name: face::MOVING,
        label: "Picture moves",
        description: "1 while sound or a caught slice moves in the picture, else 0.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// `sin²` of a quarter turn times `t`, 0 to 1: the splice's rising gain.
/// The falling gain is `1 - rise(t)`, so the two add to 1.
#[inline]
fn rise(t: f32) -> f32 {
    let s = (core::f32::consts::FRAC_PI_2 * t.clamp(0.0, 1.0)).sin();
    s * s
}

/// Where the repeat stage is (rules 2 to 4).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Repeat {
    /// The sound passes.
    Idle,
    /// The gate rose `frame` frames ago: the output is the sound, which is
    /// being recorded as the slice.
    First { frame: usize },
    /// Looping: `frame` frames into pass `pass` (0 is the first loop after
    /// the live pass). `backward` is this pass's direction and `was_backward`
    /// the last pass's, both fixed when the pass starts, so turning Reverse
    /// mid-pass waits for the next seam (rule 3). `fading`, when set, counts
    /// the frames since the gate fell, during the splice back to the sound.
    Looping {
        frame: usize,
        pass: u32,
        backward: bool,
        was_backward: bool,
        fading: Option<usize>,
    },
}

/// State for `core.fx.stutter`: both sides at once.
#[derive(Clone)]
struct BufferRepeat {
    sample_rate: f32,
    /// The splice, in frames.
    splice: usize,
    /// Each side's slice, with `splice` frames before it and after it:
    /// index `splice + i` holds frame `i` of the slice.
    slices: [Vec<f32>; 2],
    /// Each side's last `splice` frames of sound, oldest first, a ring at
    /// `pre_at`, so a slice can start with what came just before it.
    pre: [Vec<f32>; 2],
    pre_at: usize,
    repeat: Repeat,
    /// How many frames of the slice were recorded, fixed when the gate rose.
    recorded: usize,
    /// The loop's length in frames: the recorded length, or less if Length
    /// was shortened since, read at each loop start (rule 2).
    length_frames: usize,
    /// The repeat stage's output, written each frame; the stop stage reads
    /// it ever later.
    tape: [DelayLine; 2],
    /// The stop stage's speed, 1 to 0, and how far behind the write it
    /// reads, in frames.
    speed: f32,
    behind: f64,
    /// Frames since the stop gate fell, during the fade back.
    returning: Option<usize>,
    repeat_gate: GateReader,
    stop_gate: GateReader,
    /// What the face shows. It never reaches the sound.
    caught: Caught,
    time_mode: f32,
    length: f32,
    note: f32,
    reverse: f32,
    stop_time: f32,
    mix: Smoothed,
    output: Smoothed,
}

impl BufferRepeat {
    const IN: usize = input_index!(BUFFER_REPEAT, "in");
    const REPEAT_IN: usize = input_index!(BUFFER_REPEAT, "repeat");
    const STOP_IN: usize = input_index!(BUFFER_REPEAT, "stop");
    const OUT: usize = output_index!(BUFFER_REPEAT, "out");
    const TIME_MODE: usize = param_index!(BUFFER_REPEAT, "time_mode");
    const LENGTH: usize = param_index!(BUFFER_REPEAT, "length");
    const NOTE: usize = param_index!(BUFFER_REPEAT, "note");
    const REVERSE: usize = param_index!(BUFFER_REPEAT, "reverse");
    const STOP_TIME: usize = param_index!(BUFFER_REPEAT, "stop_time");
    const MIX: usize = param_index!(BUFFER_REPEAT, "mix");
    const OUTPUT: usize = param_index!(BUFFER_REPEAT, "output");

    /// A module at rest. The slices, the rings, and the tape are allocated
    /// here, never in `process` (rule 1).
    fn new(config: &ModuleConfig) -> Self {
        let params = BUFFER_REPEAT.params;
        let rate = config.sample_rate;
        let splice = ((SPLICE_SECONDS * rate).round() as usize).max(1);
        let slice = (LONGEST * rate).round() as usize + 2 * splice;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, GLIDE_SECONDS);
        // The deepest a stop reads: half the longest stop, as the speed
        // falls evenly to 0, with room for the 4-point read.
        let tape_seconds = 0.5 * LONGEST_STOP + 0.01;
        Self {
            sample_rate: rate,
            splice,
            slices: [vec![0.0; slice], vec![0.0; slice]],
            pre: [vec![0.0; splice], vec![0.0; splice]],
            pre_at: 0,
            repeat: Repeat::Idle,
            recorded: 1,
            length_frames: 1,
            tape: [DelayLine::new(tape_seconds, rate), DelayLine::new(tape_seconds, rate)],
            speed: 1.0,
            behind: 0.0,
            returning: None,
            repeat_gate: GateReader::new(),
            stop_gate: GateReader::new(),
            caught: Caught::new(rate),
            time_mode: params[Self::TIME_MODE].default,
            length: params[Self::LENGTH].default,
            note: params[Self::NOTE].default,
            reverse: params[Self::REVERSE].default,
            stop_time: params[Self::STOP_TIME].default,
            mix: smoothed(Self::MIX),
            output: smoothed(Self::OUTPUT),
        }
    }

    /// The slice's length in frames for these settings, two splices to 4 s
    /// (rule 1). Two splices is the shortest slice whose seams do not
    /// overlap.
    fn slice_frames(&self, seconds: f32) -> usize {
        let seconds = if seconds.is_finite() { seconds } else { 0.125 };
        ((seconds.clamp(0.0, LONGEST) * self.sample_rate).round() as usize).max(2 * self.splice)
    }

    /// Side `side`'s slice at frame `i` of the slice, which may run from
    /// `-splice` to `length + splice`.
    #[inline]
    fn at(&self, side: usize, i: isize) -> f32 {
        let index = self.splice as isize + i;
        self.slices[side][index.clamp(0, self.slices[side].len() as isize - 1) as usize]
    }

    /// The loop's output on `side`, `frame` frames into pass `pass`
    /// (rules 2 to 4). Each pass begins with a splice: the new pass rises
    /// as the end of the last one, carried on past its seam, falls.
    #[inline]
    fn looped(&self, side: usize, frame: usize, backward: bool, was_backward: bool) -> f32 {
        let length = self.length_frames as isize;
        let k = frame as isize;
        let head = if backward {
            self.at(side, length - 1 - k)
        } else {
            self.at(side, k)
        };
        if frame >= self.splice {
            return head;
        }
        // The last pass carried on: forwards past the loop's end, or, after
        // a backward pass, backwards past its start. The live pass before
        // the first loop ran forwards.
        let tail = if was_backward {
            self.at(side, -1 - k)
        } else {
            self.at(side, length + k)
        };
        let gain = rise(frame as f32 / self.splice as f32);
        gain * head + (1.0 - gain) * tail
    }

    /// One frame of the stop stage's read. The read falls behind as the speed
    /// falls. Less than a frame behind, it blends the sound now with the frame
    /// before, so the stop starts with no step. Over the last 5% of the speed
    /// the level fades with it, so the halt is silent with no step.
    #[inline]
    fn slowed(&mut self, repeated: [f32; 2]) -> [f32; 2] {
        let fade = (self.speed / HALT_SHARE).min(1.0);
        let mut stopped = [0.0; 2];
        for side in 0..2 {
            let read = self.tape[side].tick(repeated[side], self.behind.max(1.0));
            let slowed = if self.behind < 1.0 {
                let t = self.behind as f32;
                (1.0 - t) * repeated[side] + t * read
            } else {
                read
            };
            stopped[side] = fade * slowed;
        }
        stopped
    }
}

impl Module for BufferRepeat {
    /// Takes the running state of another instance (ADR-0022): the slices,
    /// the rings, and the tape are copied in place, so nothing is
    /// allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.sample_rate != other.sample_rate {
            return false;
        }
        for side in 0..2 {
            if !self.tape[side].copy_from(&other.tape[side]) {
                return false;
            }
            self.slices[side].copy_from_slice(&other.slices[side]);
            self.pre[side].copy_from_slice(&other.pre[side]);
        }
        self.pre_at = other.pre_at;
        self.repeat = other.repeat;
        self.recorded = other.recorded;
        self.length_frames = other.length_frames;
        self.speed = other.speed;
        self.behind = other.behind;
        self.returning = other.returning;
        self.repeat_gate = other.repeat_gate;
        self.stop_gate = other.stop_gate;
        self.caught.copy_from(&other.caught);
        self.mix = other.mix;
        self.output = other.output;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (time_mode_p, length_p, note_p, reverse_p) = (
            io.param(Self::TIME_MODE),
            io.param(Self::LENGTH),
            io.param(Self::NOTE),
            io.param(Self::REVERSE),
        );
        let (stop_time_p, mix_p, output_p) = (io.param(Self::STOP_TIME), io.param(Self::MIX), io.param(Self::OUTPUT));
        let transport = ctx.transport();
        let tempo = Tempo {
            bpm: transport.tempo(),
            quarters_per_bar: transport.quarters_per_bar(),
        };
        let [repeat_in, _] = io.stereo_input(Self::REPEAT_IN);
        let [stop_in, _] = io.stereo_input(Self::STOP_IN);
        let [left_in, right_in] = io.stereo_input(Self::IN);
        let [left_out, right_out] = io.stereo_output(Self::OUT);
        let splice = self.splice;
        let return_frames = ((RETURN_SECONDS * self.sample_rate).round() as usize).max(1);
        for i in 0..left_out.len() {
            let x = [kudelma_dsp::guard(left_in[i]), kudelma_dsp::guard(right_in[i])];
            let reverse = reverse_p.at_or(i, self.reverse) >= 0.5;

            // The slice's length now, as Length or the note at the tempo.
            let notes = time_mode_p.at_or(i, self.time_mode) >= 0.5;
            let seconds = asked_seconds(notes, length_p.at_or(i, self.length), note_p.at_or(i, self.note), tempo);

            // The repeat gate (rule 2).
            let was_repeat = self.repeat_gate.is_high();
            let repeat = self.repeat_gate.read(repeat_in[i]);
            if repeat && !was_repeat {
                self.recorded = self.slice_frames(seconds);
                self.length_frames = self.recorded;
                self.caught.begin(self.recorded);
                // What came just before the slice, for a backward seam.
                for side in 0..2 {
                    for j in 0..splice {
                        self.slices[side][j] = self.pre[side][(self.pre_at + j) % splice];
                    }
                }
                self.repeat = Repeat::First { frame: 0 };
            } else if !repeat && was_repeat {
                self.repeat = match self.repeat {
                    Repeat::Looping {
                        frame,
                        pass,
                        backward,
                        was_backward,
                        fading: None,
                    } => Repeat::Looping {
                        frame,
                        pass,
                        backward,
                        was_backward,
                        fading: Some(0),
                    },
                    Repeat::Looping { .. } => self.repeat,
                    _ => Repeat::Idle,
                };
            }

            // The repeat stage: record, loop, or pass (rules 2 to 4).
            let mut repeated = x;
            match self.repeat {
                Repeat::Idle => self.caught.listen(self.slice_frames(seconds) as f32 / self.sample_rate),
                Repeat::First { frame } => {
                    self.caught.catch(frame, x);
                    for side in 0..2 {
                        self.slices[side][splice + frame] = x[side];
                    }
                    let next = frame + 1;
                    self.repeat = if next >= self.length_frames {
                        Repeat::Looping {
                            frame: 0,
                            pass: 0,
                            backward: reverse,
                            was_backward: false,
                            fading: None,
                        }
                    } else {
                        Repeat::First { frame: next }
                    };
                }
                Repeat::Looping {
                    frame,
                    pass,
                    backward,
                    was_backward,
                    fading,
                } => {
                    self.caught.repeat(frame, self.length_frames, backward);
                    // The first loop's opening splice reads the sound just
                    // after the slice, recorded as it plays.
                    if pass == 0 && frame < splice {
                        for side in 0..2 {
                            self.slices[side][splice + self.recorded + frame] = x[side];
                        }
                    }
                    for side in 0..2 {
                        let looped = self.looped(side, frame, backward, was_backward);
                        repeated[side] = match fading {
                            Some(j) => {
                                let gain = rise(j as f32 / splice as f32);
                                gain * x[side] + (1.0 - gain) * looped
                            }
                            None => looped,
                        };
                    }
                    // At each loop start the direction and the length are
                    // read again; the loop can shorten, never pass what was
                    // recorded (rules 2 and 3).
                    let next = frame + 1;
                    let (frame, pass, backward, was_backward) = if next >= self.length_frames {
                        self.length_frames = self.slice_frames(seconds).min(self.recorded);
                        (0, pass.saturating_add(1), reverse, backward)
                    } else {
                        (next, pass, backward, was_backward)
                    };
                    let fading = match fading {
                        Some(j) if j + 1 >= splice => None,
                        Some(j) => Some(Some(j + 1)),
                        None => Some(None),
                    };
                    self.repeat = match fading {
                        None => Repeat::Idle,
                        Some(fading) => Repeat::Looping {
                            frame,
                            pass,
                            backward,
                            was_backward,
                            fading,
                        },
                    };
                }
            }
            for side in 0..2 {
                self.pre[side][self.pre_at] = x[side];
            }
            self.pre_at = (self.pre_at + 1) % splice;

            // The stop stage (rule 5).
            let was_stop = self.stop_gate.is_high();
            let stop = self.stop_gate.read(stop_in[i]);
            if stop && !was_stop {
                self.returning = None;
            } else if !stop && was_stop {
                self.returning = Some(0);
            }
            if stop {
                let seconds = stop_time_p.at_or(i, self.stop_time);
                let seconds = if seconds.is_finite() {
                    seconds.clamp(0.05, LONGEST_STOP)
                } else {
                    1.0
                };
                self.speed = (self.speed - 1.0 / (seconds * self.sample_rate)).max(0.0);
                self.behind += f64::from(1.0 - self.speed);
            }
            let mut stopped = self.slowed(repeated);
            if let Some(j) = self.returning {
                let gain = rise(j as f32 / return_frames as f32);
                for side in 0..2 {
                    stopped[side] = gain * repeated[side] + (1.0 - gain) * stopped[side];
                }
                if j + 1 >= return_frames {
                    self.returning = None;
                    self.speed = 1.0;
                    self.behind = 0.0;
                } else {
                    self.returning = Some(j + 1);
                }
            }

            self.caught.hear(stopped, self.speed);

            let mix = held(mix_p.at_or(i, self.mix.tick()), 1.0, 0.0, 1.0);
            let output = held(output_p.at_or(i, self.output.tick()), 0.0, 0.0, OUTPUT_TOP);
            left_out[i] = output * ((1.0 - mix) * x[0] + mix * stopped[0]);
            right_out[i] = output * ((1.0 - mix) * x[1] + mix * stopped[1]);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::TIME_MODE => self.time_mode = value,
            Self::LENGTH => self.length = value,
            Self::NOTE => self.note = value,
            Self::REVERSE => self.reverse = value,
            Self::STOP_TIME => self.stop_time = value,
            Self::MIX => self.mix.set_target(value),
            Self::OUTPUT => self.output.set_target(value),
            _ => {}
        }
    }

    fn displays(&self, values: &mut [f32]) {
        if let Some(moving) = values.first_mut() {
            *moving = f32::from(u8::from(self.caught.moving()));
        }
    }

    /// Changes 60 times a second while the picture moves.
    fn readout_version(&self) -> u32 {
        self.caught.version()
    }

    /// The recent sound, the slice, and where it is read (module-faces.md,
    /// The slice form).
    fn readout(&self, words: &mut [u32]) {
        self.caught.state().write(words);
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::MIX => self.mix.gliding(),
            Self::OUTPUT => self.output.gliding(),
            _ => None,
        }
    }

    /// Clears the slices, the rings, and the tape, ends any repeat or stop,
    /// and snaps the knobs to their targets.
    fn reset(&mut self) {
        for side in 0..2 {
            self.slices[side].fill(0.0);
            self.pre[side].fill(0.0);
            self.tape[side].reset();
        }
        self.pre_at = 0;
        self.repeat = Repeat::Idle;
        self.recorded = 1;
        self.length_frames = 1;
        self.speed = 1.0;
        self.behind = 0.0;
        self.returning = None;
        self.repeat_gate.reset();
        self.stop_gate.reset();
        self.caught.clear();
        self.mix.reset(self.mix.target());
        self.output.reset(self.output.target());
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

#[cfg(test)]
mod tests;
