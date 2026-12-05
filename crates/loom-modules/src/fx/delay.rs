//! Delay (MT-DELAY-04): echoes in time with the music or in seconds, in three
//! characters, that bounce between the sides.
//!
//! Spec: `docs/design/delay-effect.md`. Explainer:
//! `docs/learn/echoes-and-reverberation.md`. The loop's parts are plain
//! algorithms in [`loom_dsp::echo`] and [`loom_dsp::delay`].
//!
//! Each side's loop reads its buffer before it writes. What it reads is the
//! wet signal and, crossed by Spread, the repeat that feeds back. The write is
//! the loop's input plus the feedback, through the mode's colour stage, then
//! Tone, then the soft limit, so every buffer sample is at most 1 in size.

use crate::clock::{RATE_NAMES, rate_index, rate_seconds};
use crate::mix::stereo_port;
use loom_core::safety::DC_CUTOFF_HZ;
use loom_core::{
    Centred, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, PanelRead, ParamOptions, ParamSpec, PortIo, ProcessContext, Widget,
};
use loom_core::{FillsRole, roles};
use loom_dsp::delay::{Allpass, DelayLine};
use loom_dsp::echo::{self, Heads, Move, Wobble};
use loom_dsp::filter::dc_blocker::DcBlocker;
use loom_dsp::filter::{one_pole, svf};
use loom_dsp::shaper;
use loom_rt::Smoothed;

/// The note lengths, from "1 bar" down: the Clock's list from its seventh
/// name (delay-effect.md, rule 5).
const NOTES_FROM: usize = 6;
/// The note lengths a time in Notes can take.
const NOTE_NAMES: &[&str] = RATE_NAMES.split_at(NOTES_FROM).1;
/// "1/8 dotted", the default note.
const DOTTED_EIGHTH: f32 = 10.0;

/// The modes, in the order they are built, so a later mode never moves an
/// earlier one (delay-effect.md, Modes).
const MODES: &[&str] = &["Clean", "Tape", "Diffuse"];
/// The mode numbers.
const CLEAN: u32 = 0;
/// Tape.
const TAPE: u32 = 1;
/// Diffuse.
const DIFFUSE: u32 = 2;
/// The modes that show Wobble.
const WOBBLES: &[u32] = &[TAPE];
/// The modes that show Diffusion.
const DIFFUSES: &[u32] = &[DIFFUSE];
/// The modes that offer a choice of how a new time is reached.
const CHANGES: &[u32] = &[CLEAN, DIFFUSE];
/// Time mode Seconds.
const SECONDS: &[u32] = &[0];
/// Time mode Notes.
const NOTES: &[u32] = &[1];

/// The longest time, in seconds (delay-effect.md, rule 6).
const MOST_SECONDS: f64 = 8.0;
/// Room past the longest time for Tape's wobble, in seconds (rule 7).
const HEADROOM_SECONDS: f64 = 0.004;
/// The glide's time constant in Clean and Diffuse, in seconds (rule 11).
const GLIDE_SECONDS: f64 = 0.1;
/// Tape's glide: its inertia (rule 10).
const TAPE_GLIDE_SECONDS: f64 = 0.25;
/// Wobble's depth reaches full at this time, so it never reaches the floor
/// at short times (rule 20).
const WOBBLE_FULL_SECONDS: f64 = 0.030;

/// Diffuse's all-pass lengths on the left, in seconds, before rounding to
/// primes (rule 19).
const DIFFUSER_SECONDS: [f64; 4] = [0.0019, 0.0029, 0.0043, 0.0061];
/// The right side's lengths are this much longer, so the sides decorrelate.
const RIGHT_LONGER: f64 = 1.07;
/// The all-pass gain at 100% diffusion.
const MOST_DIFFUSION: f32 = 0.7;

/// Tape's loss low-pass, Hz.
const TAPE_LOSS_HZ: f32 = 6_000.0;
/// The loss's damping with nothing else in the loop: Q 0.5, so 6 dB down
/// at its cutoff.
const TAPE_LOSS_DAMPING: f32 = 2.0;

/// The loss low-pass's damping at `sample_rate`, for a cutoff of `hz`.
/// The saturation's two-sample average is part of the loss: at low levels
/// it passes `cos(π f / f_s)` at f (Parker et al. 2016, section 4), so the
/// filter's Q is raised by its inverse, and the two together are 6 dB down
/// at the cutoff, as a Q of 0.5 alone is (delay-effect.md, rule 20). The
/// low-pass of a Svf passes `1 / damping` at its cutoff.
///
/// The damping is never below `sqrt(2)`, Q 0.707, the most a 12 dB/octave
/// low-pass takes with no peak. Below 24 kHz the full make-up would need
/// more, and at 8 and 11.025 kHz, where the cutoff is held at 0.45 f_s, it
/// would raise the Q to 3.2 and lift the saturation's harmonics near the
/// cutoff by about 7 dB.
fn tape_loss_damping(hz: f32, sample_rate: f32) -> f32 {
    (TAPE_LOSS_DAMPING * (core::f32::consts::PI * hz / sample_rate).cos()).max(core::f32::consts::SQRT_2)
}
/// Tape's high-pass, Hz.
const TAPE_RUMBLE_HZ: f32 = 40.0;

/// Tone's low-pass at -1 and 0, and its high-pass at 0 and 1, in Hz (rule 18).
const TONE_TOP_HZ: f32 = 20_000.0;
/// Tone's high-pass at 0.
const TONE_BOTTOM_HZ: f32 = 20.0;
/// Tone's filter blends in fully from this size.
const TONE_BLEND: f32 = 0.05;
/// Q 0.707.
const TONE_DAMPING: f32 = core::f32::consts::SQRT_2;

/// The seeds of the two sides' wobbles; the right's differs from the left's
/// (rule 29).
const SEEDS: [u32; 2] = [0x0DE1_A7ED, 0x0DE1_A7EE];
/// The right side's sines start a quarter period later.
const STARTS: [f64; 2] = [0.0, 0.25];

/// Words for Tone: "Dark 40%", "Flat", "Thin 40%".
const TONE_WORDS: Centred = Centred {
    below: "Dark",
    centre: "Flat",
    above: "Thin",
};

/// A percent parameter from 0 to 100, smoothed over `smooth` seconds.
const fn percent(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    default: f32,
    smooth: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: 100.0,
        default,
        unit: "%",
        options: ParamOptions::DEFAULT,
    }
    .smooth(smooth)
}

/// A choice parameter with these names, from 0.
const fn choice(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    names: &'static [&'static str],
    default: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: (names.len() - 1) as f32,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(names)
}

/// `loom.fx.delay`: the finished delay.
pub static DELAY: ModuleDescriptor = ModuleDescriptor {
    id: "loom.fx.delay",
    version: 1,
    name: "Delay",
    category: "Effects",
    family: loom_core::Family::FiltersAndEffects,
    description: "Echoes a sound in time with the music or in seconds, clean, like a tape, or smeared into a wash, and bounces the repeats between the sides.",
    inputs: &[stereo_port("in", "In", "The sound to echo.", Channels::Stereo)],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The sound and its echoes, mixed.",
        Channels::Stereo,
    )],
    params: &[
        choice("mode", "Mode", "What each repeat does to the sound.", MODES, 0.0),
        choice(
            "time_mode",
            "Time mode",
            "Whether the time is set in seconds or as a note at the tempo.",
            &["Seconds", "Notes"],
            0.0,
        ),
        ParamSpec {
            name: "time",
            label: "Time",
            description: "How long until the first echo.",
            min: 0.001,
            max: 8.0,
            default: 0.375,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("time_mode", SECONDS),
        choice(
            "time_note",
            "Note",
            "How long until the first echo, as a note at the tempo.",
            NOTE_NAMES,
            DOTTED_EIGHTH,
        )
        .shown_when("time_mode", NOTES),
        percent(
            "feedback",
            "Feedback",
            "How much of each repeat comes back as the next.",
            40.0,
            0.005,
        ),
        ParamSpec {
            name: "tone",
            label: "Tone",
            description: "Darkens the repeats below the middle and thins them above it, more on each pass.",
            min: -1.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .centred(&TONE_WORDS)
        .smooth(0.01),
        percent(
            "wobble",
            "Wobble",
            "How much the tape's speed drifts, bending the repeats' pitch.",
            30.0,
            0.01,
        )
        .shown_when("mode", WOBBLES),
        percent(
            "diffusion",
            "Diffusion",
            "How much each pass smears the repeats.",
            60.0,
            0.01,
        )
        .shown_when("mode", DIFFUSES),
        choice(
            "change",
            "Change",
            "How the echoes move to a new time: a crossfade, or a glide that bends the pitch.",
            &["Fade", "Glide"],
            0.0,
        )
        .shown_when("mode", CHANGES),
        percent(
            "spread",
            "Spread",
            "0% keeps each side alone; 100% bounces the repeats from side to side.",
            0.0,
            0.01,
        ),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0 is the sound alone, and 1 is the echoes alone, at equal power.",
            min: 0.0,
            max: 1.0,
            default: 0.3,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.01),
        ParamSpec {
            name: "output",
            label: "Output",
            description: "The level after the mix.",
            min: -24.0,
            max: 24.0,
            default: 0.0,
            unit: "dB",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.01),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Delay::new(config))),
    panel: Panel::new(
        24,
        14,
        &[
            Widget::shape(0, 0, 12, "out", "Repeats", repeats_preview).decoration(),
            Widget::readout_text(12, 0, 12, "time_now", readout_text),
            Widget::select(0, 6, "mode"),
            Widget::select(6, 6, "time_mode"),
            Widget::select(12, 6, "time_note"),
            Widget::select(18, 6, "change"),
            Widget::knob(1, 8, "time"),
            Widget::knob(6, 8, "feedback"),
            Widget::knob(11, 8, "tone"),
            Widget::knob(16, 8, "wobble"),
            Widget::knob(21, 8, "diffusion"),
            Widget::knob(6, 11, "spread"),
            Widget::knob(11, 11, "mix"),
            Widget::knob(16, 11, "output"),
        ],
    )
    .spoken(spoken_line),
    displays: &[
        DisplaySpec {
            name: "time_now",
            label: "Echo time",
            description: "The time the echoes are moving to now, after notes, the tempo, and the limits.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                format: loom_core::DisplayFormat::Number { decimals: 3 },
                min: 0.0,
                max: 8.0,
                unit: "s",
            },
        },
        DisplaySpec {
            name: "held",
            label: "Held",
            description: "1 while the time is held at its longest or shortest.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
        },
    ],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// A time as the readout and the spoken line say it: whole milliseconds
/// from 10 ms, one decimal below, and seconds with up to two decimals from
/// 1 s: "375 ms", "1.4 ms", "1.5 s", "8 s" (delay-effect.md, Panel).
fn time_text(seconds: f32) -> String {
    if !seconds.is_finite() {
        return "--".to_string();
    }
    let ms = seconds * 1000.0;
    if ms.round() >= 1000.0 {
        let text = format!("{seconds:.2}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        format!("{text} s")
    } else if ms >= 9.95 {
        format!("{ms:.0} ms")
    } else {
        format!("{ms:.1} ms")
    }
}

/// The note a time-note value names.
fn note_name(value: f32) -> &'static str {
    NOTE_NAMES[(value.round().max(0.0) as usize).min(NOTE_NAMES.len() - 1)]
}

/// A note's name in spoken words: "1/8 dotted" is "a dotted eighth".
fn note_words(name: &str) -> String {
    let (length, kind) = match name.split_once(' ') {
        Some((length, rest)) if length.contains('/') => (length, rest),
        _ => (name, ""),
    };
    let length = match (length, name) {
        ("1/2", _) => "half",
        ("1/4", _) => "quarter",
        ("1/8", _) => "eighth",
        ("1/16", _) => "sixteenth",
        ("1/32", _) => "thirty-second",
        (_, bar) => {
            return match bar.strip_prefix("1 bar").map(str::trim) {
                Some("dotted") => "a dotted bar".to_string(),
                Some("triplet") => "a bar triplet".to_string(),
                _ => "1 bar".to_string(),
            };
        }
    };
    match kind {
        "dotted" => format!("a dotted {length}"),
        "triplet" => format!("{} {length} triplet", article(length)),
        _ => format!("{} {length}", article(length)),
    }
}

/// "an" before a vowel sound, else "a".
fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}

/// The readout: the time, with the note in Notes and "held at" when held
/// (delay-effect.md, Panel).
fn readout_text(read: &PanelRead<'_>) -> String {
    let (time, held) = (read.displays[0], read.displays[1] >= 0.5);
    let time = time_text(time);
    let time = if held { format!("held at {time}") } else { time };
    if read.params[Delay::TIME_MODE] >= 0.5 {
        format!("{}, {time}", note_name(read.params[Delay::TIME_NOTE]))
    } else {
        time
    }
}

/// The note a time in seconds is within 1% of at the tempo, if any.
fn matching_note(seconds: f64, tempo: f64, beats_per_bar: f64) -> Option<&'static str> {
    (0..NOTE_NAMES.len())
        .map(|i| (i, rate_seconds(NOTES_FROM + i, tempo, beats_per_bar)))
        .find_map(|(i, note)| ((seconds - note).abs() <= 0.01 * note).then_some(NOTE_NAMES[i]))
}

/// The tile's spoken line, until its face is built (delay-effect.md, The
/// Taps face): "Delay, Tape. 375 ms, a dotted eighth. Feedback 50%, 10
/// echoes above minus 60 dB."
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let mode = (params[Delay::MODE].round().max(0.0) as usize).min(MODES.len() - 1);
    let (seconds, held) = (read.displays[0], read.displays[1] >= 0.5);
    let note = if params[Delay::TIME_MODE] >= 0.5 {
        Some(note_name(params[Delay::TIME_NOTE]))
    } else {
        matching_note(f64::from(seconds), read.tempo, read.beats_per_bar)
    };
    let time = time_text(seconds);
    let time = match (held, note) {
        (true, Some(note)) => format!("Held at {time}, {}", note_words(note)),
        (true, None) => format!("Held at {time}"),
        (false, Some(note)) => format!("{time}, {}", note_words(note)),
        (false, None) => time,
    };
    let feedback = params[Delay::FEEDBACK].clamp(0.0, 100.0);
    let shown = feedback.round();
    let share = f64::from(feedback) / 100.0;
    // The ends follow the percent said, so the words and the figure agree.
    let echoes = if shown <= 0.0 {
        "1 echo".to_string()
    } else if shown >= 100.0 {
        // They hold only at exactly 100%, as Tone is "Flat" only at exactly
        // 0: at 99.6% the figure says 100, but the repeats still fade.
        let holds = feedback == 100.0 && mode as u32 != TAPE && params[Delay::TONE] == 0.0;
        if holds { "repeats hold" } else { "repeats fade slowly" }.to_string()
    } else {
        // Counting the first echo as k = 0, echo k is at share^k, above -60 dB
        // while k < ln(0.001) / ln(share). One exactly at -60 dB is not above it.
        let count = ((0.001_f64.ln() / share.ln() - 1e-9).ceil() as u32).max(1);
        let noun = if count == 1 { "echo" } else { "echoes" };
        format!("{count} {noun} above minus 60 dB")
    };
    format!("Delay, {}. {time}. Feedback {shown}%, {echoes}.", MODES[mode])
}

/// The shape preview: a row of peaks, each the last times the feedback, so
/// the repeats fade as they do. It is decoration: the controls and the
/// spoken line say the same in words.
fn repeats_preview(params: &[f32], x: f32, _sample_rate: f32) -> f32 {
    const PEAKS: usize = 7;
    const HALF_WIDTH: f32 = 0.03;
    let feedback = (params[Delay::FEEDBACK] / 100.0).clamp(0.0, 1.0);
    let mut level = 0.9;
    let mut y: f32 = 0.0;
    for k in 1..=PEAKS {
        let place = k as f32 / (PEAKS + 1) as f32;
        let near = 1.0 - (x - place).abs() / HALF_WIDTH;
        if near > 0.0 {
            y = y.max(level * near);
        }
        level *= feedback;
    }
    y
}

/// The parts of one side that hold memory: its buffer and Diffuse's
/// all-passes. Copied with `copy_from`, which never allocates.
struct Memory {
    line: DelayLine,
    diffusers: [Allpass; 4],
}

/// The small running state of one side's loop.
#[derive(Clone, Copy)]
struct Side {
    heads: Heads,
    wobble: Wobble,
    tone: svf::Svf,
    loss: svf::Svf,
    rumble: one_pole::OnePole,
    /// Tape's saturation, with less aliasing.
    shaper: shaper::Tanh,
    /// Takes the offset out of the loop's input (rule 14).
    dc: DcBlocker,
    /// Diffuse's all-pass lengths, prime numbers of samples.
    lengths: [usize; 4],
    /// Their sum: how much sooner Diffuse reads.
    chain: f64,
}

/// A frame's settings that both sides share.
#[derive(Clone, Copy)]
struct Frame {
    tone: f32,
    tone_coefficients: svf::Coefficients,
    diffusion_gain: f32,
}

/// The colour stages: what each mode does on the write.
#[derive(Clone, Copy)]
struct Colour {
    loss: svf::Coefficients,
    rumble: one_pole::Coefficients,
}

/// State for `loom.fx.delay`.
struct Delay {
    rate: f64,
    sample_rate: f32,
    memory: [Memory; 2],
    sides: [Side; 2],
    colour: Colour,
    /// The mode playing now, and the one it fades from while a mode change
    /// runs, with the frames into that fade.
    mode: u32,
    leaving: Option<(u32, u32)>,
    /// True after a change of where the head reads (Diffuse in or out), until
    /// the heads have started to fade there.
    refade: bool,
    /// True after a reset: the heads go straight to the first time.
    settle: bool,
    mode_value: f32,
    time_mode: f32,
    time: f32,
    time_note: f32,
    change: f32,
    feedback: Smoothed,
    tone: Smoothed,
    wobble: Smoothed,
    diffusion: Smoothed,
    spread: Smoothed,
    mix: Smoothed,
    output: Smoothed,
    /// How much wobble reaches the read, gliding as the tape does.
    wobble_amount: Smoothed,
    last_tone: f32,
    tone_coefficients: svf::Coefficients,
    /// The time the echoes are moving to, in seconds, and whether it is held.
    shown_time: f32,
    held: bool,
}

impl Delay {
    const IN: usize = DELAY.input_index("in").unwrap();
    const OUT: usize = DELAY.output_index("out").unwrap();
    const MODE: usize = DELAY.param_index("mode").unwrap();
    const TIME_MODE: usize = DELAY.param_index("time_mode").unwrap();
    const TIME: usize = DELAY.param_index("time").unwrap();
    const TIME_NOTE: usize = DELAY.param_index("time_note").unwrap();
    const FEEDBACK: usize = DELAY.param_index("feedback").unwrap();
    const TONE: usize = DELAY.param_index("tone").unwrap();
    const WOBBLE: usize = DELAY.param_index("wobble").unwrap();
    const DIFFUSION: usize = DELAY.param_index("diffusion").unwrap();
    const CHANGE: usize = DELAY.param_index("change").unwrap();
    const SPREAD: usize = DELAY.param_index("spread").unwrap();
    const MIX: usize = DELAY.param_index("mix").unwrap();
    const OUTPUT: usize = DELAY.param_index("output").unwrap();

    /// Allocates both sides' buffers and every mode's state, so nothing is
    /// allocated later (rule 7).
    fn new(config: &ModuleConfig) -> Self {
        let sample_rate = config.sample_rate;
        let rate = f64::from(sample_rate);
        let params = DELAY.params;
        let smoothed =
            |index: usize| Smoothed::new(params[index].default, sample_rate, params[index].options.smooth_seconds);
        let default_delay = (f64::from(params[Self::TIME].default) * rate).round();
        let side = |index: usize| {
            let scale = if index == 0 { 1.0 } else { RIGHT_LONGER };
            let lengths =
                DIFFUSER_SECONDS.map(|seconds| echo::nearest_prime((seconds * scale * rate).round() as usize));
            Side {
                heads: Heads::new(default_delay, sample_rate),
                wobble: Wobble::new(SEEDS[index], STARTS[index], sample_rate),
                tone: svf::Svf::new(),
                loss: svf::Svf::new(),
                rumble: one_pole::OnePole::new(),
                shaper: shaper::Tanh::new(),
                dc: DcBlocker::new(DC_CUTOFF_HZ, sample_rate),
                lengths,
                chain: lengths.iter().sum::<usize>() as f64,
            }
        };
        let memory = || Memory {
            line: DelayLine::new((MOST_SECONDS + HEADROOM_SECONDS) as f32, sample_rate),
            diffusers: core::array::from_fn(|_| Allpass::new(0.01, sample_rate)),
        };
        let nyquist_safe = |hz: f32| hz.min(0.45 * sample_rate);
        Self {
            rate,
            sample_rate,
            memory: [memory(), memory()],
            sides: [side(0), side(1)],
            colour: Colour {
                loss: svf::Coefficients::new(
                    nyquist_safe(TAPE_LOSS_HZ),
                    tape_loss_damping(nyquist_safe(TAPE_LOSS_HZ), sample_rate),
                    sample_rate,
                ),
                rumble: one_pole::Coefficients::new(TAPE_RUMBLE_HZ, sample_rate),
            },
            mode: CLEAN,
            leaving: None,
            refade: false,
            settle: true,
            mode_value: params[Self::MODE].default,
            time_mode: params[Self::TIME_MODE].default,
            time: params[Self::TIME].default,
            time_note: params[Self::TIME_NOTE].default,
            change: params[Self::CHANGE].default,
            feedback: smoothed(Self::FEEDBACK),
            tone: smoothed(Self::TONE),
            wobble: smoothed(Self::WOBBLE),
            diffusion: smoothed(Self::DIFFUSION),
            spread: smoothed(Self::SPREAD),
            mix: smoothed(Self::MIX),
            output: smoothed(Self::OUTPUT),
            wobble_amount: Smoothed::new(0.0, sample_rate, TAPE_GLIDE_SECONDS as f32),
            last_tone: f32::NAN,
            tone_coefficients: svf::Coefficients::new(1_000.0, TONE_DAMPING, sample_rate),
            shown_time: params[Self::TIME].default,
            held: false,
        }
    }

    /// The mode for a parameter value.
    fn mode_of(value: f32) -> u32 {
        (value.round().max(0.0) as u32).min(MODES.len() as u32 - 1)
    }

    /// Tone's filter settings for a tone value (rule 18): a low-pass from
    /// 20 kHz to 1 kHz below 0, a high-pass from 20 Hz to 1 kHz above it.
    fn tone_coefficients(&self, tone: f32) -> svf::Coefficients {
        let hz = if tone < 0.0 {
            TONE_TOP_HZ * 0.05_f32.powf(-tone)
        } else {
            TONE_BOTTOM_HZ * 50.0_f32.powf(tone)
        };
        svf::Coefficients::new(hz.min(0.45 * self.sample_rate), TONE_DAMPING, self.sample_rate)
    }

    /// The time the echoes move to, in whole samples, the shortest time the
    /// mode allows, and whether a limit holds it (rules 5 to 9).
    fn target(&self, seconds: f64, mode: u32) -> (f64, bool) {
        let requested = (seconds * self.rate).round();
        let floor = if mode == DIFFUSE {
            self.sides[1].chain + 2.0
        } else {
            2.0
        };
        let most = (MOST_SECONDS * self.rate).round();
        let total = if requested.is_nan() {
            floor
        } else {
            requested.clamp(floor, most)
        };
        (total, total != requested)
    }

    /// One side's colour stage for `mode` (rules 19 and 20).
    fn colour(colour: Colour, side: &mut Side, memory: &mut Memory, mode: u32, x: f32, frame: &Frame) -> f32 {
        match mode {
            TAPE => {
                let lost = side.loss.tick(side.shaper.tick(x), colour.loss).low;
                side.rumble.tick(lost, colour.rumble).high
            }
            DIFFUSE => {
                let mut y = x;
                for (diffuser, &length) in memory.diffusers.iter_mut().zip(&side.lengths) {
                    y = diffuser.tick(y, length as f64, frame.diffusion_gain);
                }
                y
            }
            _ => x,
        }
    }

    /// Clears one mode's colour stage on both sides, before it comes in.
    fn clear_colour(&mut self, mode: u32) {
        for (side, memory) in self.sides.iter_mut().zip(&mut self.memory) {
            match mode {
                TAPE => {
                    side.shaper.reset();
                    side.loss.reset();
                    side.rumble.reset();
                }
                DIFFUSE => memory.diffusers.iter_mut().for_each(Allpass::reset),
                _ => {}
            }
        }
    }

    /// Moves to a new mode: the incoming colour stage is cleared and fades in
    /// over 30 ms (rule 28). A change during a blend goes on from the blend's
    /// level, so it does not step. Leaving Tape keeps the head where its wobble put
    /// it, so the read does not jump.
    fn change_mode(&mut self, to: u32, wobble_offset: [f64; 2]) {
        let from = self.mode;
        let length = self.sides[0].heads.fade_length();
        self.leaving = match self.leaving {
            // Back to the mode that was fading out: the blend turns round from
            // where it is, and that stage keeps its state, so nothing steps.
            Some((before, n)) if before == to => Some((from, length.saturating_sub(n))),
            // A third mode while a blend runs: the stage with the larger share
            // now goes out, and the blend goes on from that share.
            Some((before, n)) if 2 * n < length => {
                self.clear_colour(to);
                Some((before, n))
            }
            Some((_, n)) => {
                self.clear_colour(to);
                Some((from, length.saturating_sub(n)))
            }
            None => {
                self.clear_colour(to);
                Some((from, 0))
            }
        };
        if from == TAPE {
            for (side, offset) in self.sides.iter_mut().zip(wobble_offset) {
                side.heads.settle(side.heads.delay() + offset);
            }
            self.wobble_amount.reset(0.0);
        }
        if from == DIFFUSE || to == DIFFUSE {
            self.refade = true;
        }
        self.mode = to;
    }
}

/// A feedback product below this is 0, so a fading tail never ends in
/// denormals (rule 16).
const FLUSH: f32 = 1e-20;

impl Module for Delay {
    /// Takes over another Delay's buffers and every running state (rule 30).
    /// The buffers are copied into this one's, so nothing is allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.rate != other.rate {
            return false;
        }
        for (mine, theirs) in self.memory.iter_mut().zip(&other.memory) {
            if !mine.line.copy_from(&theirs.line) {
                return false;
            }
            for (a, b) in mine.diffusers.iter_mut().zip(&theirs.diffusers) {
                if !a.copy_from(b) {
                    return false;
                }
            }
        }
        self.sides = other.sides;
        self.mode = other.mode;
        self.leaving = other.leaving;
        self.refade = other.refade;
        self.settle = other.settle;
        self.feedback = other.feedback;
        self.tone = other.tone;
        self.wobble = other.wobble;
        self.diffusion = other.diffusion;
        self.spread = other.spread;
        self.mix = other.mix;
        self.output = other.output;
        self.wobble_amount = other.wobble_amount;
        self.shown_time = other.shown_time;
        self.held = other.held;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode_p, time_mode_p, time_p, note_p, change_p) = (
            io.param(Self::MODE),
            io.param(Self::TIME_MODE),
            io.param(Self::TIME),
            io.param(Self::TIME_NOTE),
            io.param(Self::CHANGE),
        );
        let (feedback_p, tone_p, wobble_p, diffusion_p) = (
            io.param(Self::FEEDBACK),
            io.param(Self::TONE),
            io.param(Self::WOBBLE),
            io.param(Self::DIFFUSION),
        );
        let (spread_p, mix_p, output_p) = (io.param(Self::SPREAD), io.param(Self::MIX), io.param(Self::OUTPUT));
        let transport = ctx.transport();
        let (tempo, beats_per_bar) = (transport.tempo(), transport.beats_per_bar());
        let [left_in, right_in] = io.stereo_input(Self::IN);
        let frames = left_in.len();
        let [left_out, right_out] = io.stereo_output(Self::OUT);
        let most_read = (MOST_SECONDS + HEADROOM_SECONDS) * self.rate;
        let colour = self.colour;
        for i in 0..frames {
            // Settings for this frame.
            let mode = Self::mode_of(mode_p.at_or(i, self.mode_value));
            let in_notes = time_mode_p.at_or(i, self.time_mode) >= 0.5;
            let seconds = if in_notes {
                let note = rate_index(note_p.at_or(i, self.time_note)).min(NOTE_NAMES.len() - 1);
                rate_seconds(NOTES_FROM + note, tempo, beats_per_bar)
            } else {
                f64::from(time_p.at_or(i, self.time))
            };
            let glide = change_p.at_or(i, self.change) >= 0.5;
            let feedback = (feedback_p.at_or(i, self.feedback.tick()) / 100.0).clamp(0.0, 1.0);
            let tone = tone_p.at_or(i, self.tone.tick()).clamp(-1.0, 1.0);
            let wobble = (wobble_p.at_or(i, self.wobble.tick()) / 100.0).clamp(0.0, 1.0);
            let diffusion = (diffusion_p.at_or(i, self.diffusion.tick()) / 100.0).clamp(0.0, 1.0);
            let spread = (spread_p.at_or(i, self.spread.tick()) / 100.0).clamp(0.0, 1.0);
            let mix = mix_p.at_or(i, self.mix.tick()).clamp(0.0, 1.0);
            let gain = loom_dsp::decibels::db_to_gain(output_p.at_or(i, self.output.tick()));

            // The time the heads move to.
            let (total, held) = self.target(seconds, mode);

            // Tape's wobble reaches full depth at 30 ms (rule 20). Its amount
            // glides over 250 ms but never passes the depth, and on the frame
            // the heads settle it starts at the depth for that time.
            let glided = if self.settle {
                total
            } else {
                self.sides[0].heads.delay()
            };
            let depth = ((glided / self.rate) / WOBBLE_FULL_SECONDS).min(1.0) as f32;
            let wanted = if mode == TAPE { wobble * depth } else { 0.0 };
            if self.settle {
                self.wobble_amount.reset(wanted);
            } else {
                self.wobble_amount.set_target(wanted);
            }
            // Each side's wobble moves on every frame, so it is the same at
            // any block size.
            let wobble_offsets = [self.sides[0].wobble.tick(), self.sides[1].wobble.tick()];
            let amount = f64::from(self.wobble_amount.tick().min(depth));
            let offsets = wobble_offsets.map(|offset| offset * amount * self.rate);

            if mode != self.mode {
                self.change_mode(mode, offsets);
            }
            if tone != self.last_tone {
                self.last_tone = tone;
                self.tone_coefficients = self.tone_coefficients(tone);
            }
            let frame = Frame {
                tone,
                tone_coefficients: self.tone_coefficients,
                diffusion_gain: MOST_DIFFUSION * diffusion,
            };

            // How the heads move to the time.
            self.shown_time = (total / self.rate) as f32;
            self.held = held;
            let how = if self.refade {
                Move::Fade
            } else if mode == TAPE {
                Move::Glide(TAPE_GLIDE_SECONDS)
            } else if glide {
                Move::Glide(GLIDE_SECONDS)
            } else {
                Move::Fade
            };

            // Read both sides before either writes.
            let mut wet = [0.0f32; 2];
            let mut started = true;
            for s in 0..2 {
                let side = &mut self.sides[s];
                let shift = if mode == DIFFUSE { side.chain } else { 0.0 };
                let target = total - shift;
                if self.settle {
                    side.heads.settle(target);
                }
                let now = side.heads.tick(target, how);
                started &= side.heads.is_fading() || side.heads.delay() == target;
                let line = &self.memory[s].line;
                let offset = if mode == TAPE { offsets[s] } else { 0.0 };
                let read = |delay: f64| line.read((delay + offset).clamp(2.0, most_read));
                wet[s] = if now.level == 0.0 {
                    read(now.old)
                } else {
                    let (old, new) = (read(now.old), read(now.new));
                    old + now.level * (new - old)
                };
            }
            self.settle = false;
            if self.refade && started {
                self.refade = false;
            }
            // The loop's input and the crossed repeats (rule 27).
            let x = [loom_dsp::guard(left_in[i]), loom_dsp::guard(right_in[i])];
            // The loop takes the input with its offset removed (rule 14).
            let ac = [self.sides[0].dc.tick(x[0]), self.sides[1].dc.tick(x[1])];
            let input = [
                (1.0 - spread) * ac[0] + spread * (ac[0] + ac[1]) * 0.5,
                (1.0 - spread) * ac[1],
            ];
            let crossed = [
                (1.0 - spread) * wet[0] + spread * wet[1],
                (1.0 - spread) * wet[1] + spread * wet[0],
            ];
            let fading = self.leaving.map(|(from, n)| {
                let length = self.sides[0].heads.fade_length();
                let level = (0.5 - 0.5 * (core::f64::consts::PI * f64::from(n) / f64::from(length)).cos()) as f32;
                (from, n, length, level)
            });
            for s in 0..2 {
                let mut back = feedback * crossed[s];
                if back.abs() < FLUSH {
                    back = 0.0;
                }
                let pre = input[s] + back;
                let (side, memory) = (&mut self.sides[s], &mut self.memory[s]);
                // During a blend each stage takes the square root of its share
                // on its input and again on its output (rule 28). A cleared
                // stage so starts from silence, never at full level; a stage
                // going out is silent on its last frame, ringing or not; and a
                // blend that turns or goes on has no step. A linear stage
                // passes its share in all, so Clean stays exact.
                let coloured = match fading {
                    Some((from, _, _, level)) => {
                        let (into, out_of) = (level.sqrt(), (1.0 - level).sqrt());
                        into * Self::colour(colour, side, memory, mode, into * pre, &frame)
                            + out_of * Self::colour(colour, side, memory, from, out_of * pre, &frame)
                    }
                    None => Self::colour(colour, side, memory, mode, pre, &frame),
                };
                // Tone: exactly the input at 0, blended in over the first 5%.
                let filtered = side.tone.tick(coloured, frame.tone_coefficients);
                let toned = if frame.tone < 0.0 { filtered.low } else { filtered.high };
                let blend = (frame.tone.abs() / TONE_BLEND).min(1.0);
                let toned = coloured + blend * (toned - coloured);
                let written = echo::soft_limit(toned);
                memory.line.write(if written.is_finite() { written } else { 0.0 });
            }
            self.leaving = match fading {
                Some((from, n, length, _)) if n < length => Some((from, n + 1)),
                _ => None,
            };

            // Equal power, exact at both ends (rule 2).
            let dry_gain = ((1.0 - mix) * core::f32::consts::FRAC_PI_2).sin();
            let wet_gain = (mix * core::f32::consts::FRAC_PI_2).sin();
            left_out[i] = gain * (dry_gain * x[0] + wet_gain * wet[0]);
            right_out[i] = gain * (dry_gain * x[1] + wet_gain * wet[1]);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.mode_value = value,
            Self::TIME_MODE => self.time_mode = value,
            Self::TIME => self.time = value,
            Self::TIME_NOTE => self.time_note = value,
            Self::CHANGE => self.change = value,
            Self::FEEDBACK => self.feedback.set_target(value),
            Self::TONE => self.tone.set_target(value),
            Self::WOBBLE => self.wobble.set_target(value),
            Self::DIFFUSION => self.diffusion.set_target(value),
            Self::SPREAD => self.spread.set_target(value),
            Self::MIX => self.mix.set_target(value),
            Self::OUTPUT => self.output.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::FEEDBACK => self.feedback.gliding(),
            Self::TONE => self.tone.gliding(),
            Self::WOBBLE => self.wobble.gliding(),
            Self::DIFFUSION => self.diffusion.gliding(),
            Self::SPREAD => self.spread.gliding(),
            Self::MIX => self.mix.gliding(),
            Self::OUTPUT => self.output.gliding(),
            _ => None,
        }
    }

    /// Clears the buffers, the filters, and the heads, and snaps every
    /// smoother (rule 30). The heads go to the first time on the next frame.
    fn reset(&mut self) {
        for memory in &mut self.memory {
            memory.line.reset();
            memory.diffusers.iter_mut().for_each(Allpass::reset);
        }
        for side in &mut self.sides {
            side.wobble.reset();
            side.tone.reset();
            side.loss.reset();
            side.rumble.reset();
            side.shaper.reset();
            side.dc.reset();
        }
        self.mode = Self::mode_of(self.mode_value);
        self.leaving = None;
        self.refade = false;
        self.settle = true;
        for smoothed in [
            &mut self.feedback,
            &mut self.tone,
            &mut self.wobble,
            &mut self.diffusion,
            &mut self.spread,
            &mut self.mix,
            &mut self.output,
        ] {
            smoothed.reset(smoothed.target());
        }
        // The first frame sets the wobble's amount for the time it settles on.
        self.wobble_amount.reset(0.0);
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.shown_time;
        values[1] = if self.held { 1.0 } else { 0.0 };
    }
}

#[cfg(test)]
mod tests;
