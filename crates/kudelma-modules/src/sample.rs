//! `core.sample.reader`, the Buffer Reader: plays a recording from its own
//! `audio` slot, looped by a phase (`docs/design/buffer-reader.md`).
//!
//! The read, the loop seam, and the fades are `SampleRead` in `kudelma-dsp`.
//! This module adds the ports, the knobs, the markers' smoothing and jumps
//! (`MarkerHold`), new audio, and the trigger. Until each audio file can
//! state its rights (A4b), the reader is registered with the test modules
//! (rule 18). Explainer: [Playing recorded audio](../../../docs/learn/playing-recorded-audio.md).

use kudelma_core::signal::EdgeDetector;
use kudelma_core::{
    BufferSpec, Channels, DataDefault, DataKind, DataSlotSpec, DisplayKind, DisplayRange, DisplaySpec, FillsRole,
    Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec,
    ProcessContext, SignalType, Widget, data_index, input_index, param_index, roles,
};
use kudelma_dsp::sample_read::{Events, Markers, SampleRead, Source};
use kudelma_rt::{Smoothed, Smoothed64};

use crate::own_phase::{OWN_OCTAVE, OWN_TUNE, PHASE_PORT, PITCH_PORT};

mod slices;
pub use slices::SLICES;

/// The markers and `crossfade` glide over 10 ms in the module (rules 4 and
/// 11). Their descriptors set no `smooth`: the engine would glide an assigned
/// base, the hold would then see steps too small to jump, and under a phase
/// cable the read would sweep (modulation.md, rule 7).
const MARKER_SECONDS: f64 = 0.010;

/// `level` glides over 10 ms (rule 14).
const LEVEL_SECONDS: f32 = 0.010;

/// The largest `level`, +6 dB, as a gain.
const LEVEL_MAX: f32 = 1.995_262_3;

/// `core.sample.reader` (MT-SAMPLE-01), in Loop.
pub static READER: ModuleDescriptor = ModuleDescriptor {
    id: "core.sample.reader",
    version: 1,
    name: "Buffer Reader",
    category: "Sample",
    family: kudelma_core::Family::Sources,
    description: "A simple sampler: plays a recording loaded from a file, looped by a phase or once from a trigger.",
    inputs: &[
        PortSpec {
            description: "Sets the speed and pitch of the own phase, at 0.1 per octave. 0 plays the recording at its own speed.",
            ..PITCH_PORT
        },
        PortSpec {
            description: "Where to read, from 0 at start to 1 at end. With no cable, the reader runs its own phase at its own speed, looped. A cable replaces the own phase.",
            ..PHASE_PORT
        },
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "Restarts the own phase from Start on a rising edge. Ignored while Phase has a cable.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The recording, at the set level.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "start",
            label: "Start",
            description: "Where the read starts, as a percent of the recording length. At or past End, the loop is the one sample at the lower of the two.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "end",
            label: "End",
            description: "Where the read ends, as a percent of the recording length.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "crossfade",
            label: "Crossfade",
            description: "Fades the join where the loop ends and starts again. In One shot, it fades out before the end.",
            min: 0.0,
            max: 100.0,
            default: 10.0,
            unit: "ms",
            options: ParamOptions::DEFAULT,
        },
        OWN_TUNE,
        OWN_OCTAVE,
        ParamSpec {
            name: "level",
            label: "Level",
            description: "The output level. At the lowest setting it is Off: silence.",
            min: 0.0,
            max: LEVEL_MAX,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .decibels()
        .smooth(LEVEL_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Reader::new(config.sample_rate))),
    panel: Panel::new(
        9,
        6,
        &[
            Widget::knob(0, 0, "start"),
            Widget::knob(3, 0, "end"),
            Widget::knob(6, 0, "crossfade"),
            Widget::knob(0, 3, "tune"),
            Widget::knob(3, 3, "octave"),
            Widget::knob(6, 3, "level"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "playhead",
        label: "Playhead",
        description: "Where the read is now, as a share of the recording, or -1 while nothing plays.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            format: kudelma_core::DisplayFormat::Number { decimals: 2 },
            min: -1.0,
            max: 1.0,
            unit: "",
        },
        text: None,
    }],
    data: &[DataSlotSpec {
        name: "audio",
        label: "Audio",
        description: "The recording. Empty by default, and then the reader is silent.",
        kind: DataKind::Buffer(BufferSpec {
            channels: 2,
            max_seconds: 60.0,
            frame_length: None,
            wavetable: false,
            files: true,
        }),
        saved: true,
        default: DataDefault::Empty,
        shown_when: None,
    }],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// The two markers' smoothing and jumps (rule 4), apart from the module so
/// it can be tested on its own.
///
/// Each marker has a [`Smoothed64`] in samples of the recording. A target
/// more than 10 ms of the recording from last sample's target is a jump: the
/// marker moves at once, and the reader fades from the old read to the new.
/// At most one such fade starts in each 5 ms, timed by
/// [`SampleRead::fade_ready`], so a jump that must wait is pending: the
/// markers keep gliding to their old targets, and every new target waits.
#[derive(Debug, Clone, Copy)]
struct MarkerHold {
    /// `start` and `end`, in samples.
    markers: [Smoothed64; 2],
    /// Last sample's targets, for the jump test.
    previous: [f64; 2],
    /// A jump is waiting for the fade clock.
    pending: bool,
    /// The jump threshold: 10 ms of the recording, in samples.
    limit: f64,
}

impl MarkerHold {
    /// Both markers at 0, with nothing pending.
    fn new(sample_rate: f32) -> Self {
        let marker = Smoothed64::new(0.0, sample_rate, MARKER_SECONDS);
        Self {
            markers: [marker; 2],
            previous: [0.0; 2],
            pending: false,
            limit: f64::from(sample_rate) / 100.0,
        }
    }

    /// Both markers on `targets` at once, with nothing pending: for the
    /// first audio, new audio, and `reset`.
    fn snap(&mut self, targets: [f64; 2]) {
        for (marker, target) in self.markers.iter_mut().zip(targets) {
            marker.reset(target);
        }
        self.previous = targets;
        self.pending = false;
    }

    /// Takes this sample's targets. `trigger` is a trigger on this sample,
    /// with the own phase, and `ready` is [`SampleRead::fade_ready`]. True
    /// when the reader must fade for a jump.
    fn update(&mut self, targets: [f64; 2], trigger: bool, ready: bool) -> bool {
        let mut jump = false;
        if self.pending {
            if trigger {
                // The trigger's own fade covers the move.
                self.snap(targets);
                return false;
            }
            if ready {
                // The marker's place now decides whether a glide from here
                // would pass 10 ms.
                self.pending = false;
                for (marker, target) in self.markers.iter_mut().zip(targets) {
                    if (target - marker.current()).abs() > self.limit {
                        marker.reset(target);
                        jump = true;
                    } else {
                        marker.set_target(target);
                    }
                }
            }
        } else {
            let jumps = targets
                .iter()
                .zip(self.previous)
                .any(|(&target, previous)| (target - previous).abs() > self.limit);
            if jumps && !ready && !trigger {
                self.pending = true;
            } else {
                for ((marker, target), previous) in self.markers.iter_mut().zip(targets).zip(self.previous) {
                    if (target - previous).abs() > self.limit {
                        marker.reset(target);
                        jump = true;
                    } else {
                        marker.set_target(target);
                    }
                }
            }
        }
        self.previous = targets;
        // A trigger's own fade covers a move on the same sample, and `jump`
        // is sent only when the fade clock is ready.
        jump && !trigger
    }

    /// One sample on: `start`'s and `end`'s places.
    fn tick(&mut self) -> [f64; 2] {
        [self.markers[0].tick(), self.markers[1].tick()]
    }
}

/// The state of `core.sample.reader`. It holds no heap memory, so a clone is
/// its whole state.
#[derive(Clone)]
struct Reader {
    /// The read, the seam, and the fades.
    read: SampleRead,
    /// The markers.
    hold: MarkerHold,
    /// `crossfade`, in samples of the recording, never jumped (rule 11).
    crossfade: Smoothed64,
    /// `level`, a gain.
    level: Smoothed,
    /// Rising edges on `trigger`, followed every sample.
    edge: EdgeDetector,
    /// The audio last seen, as its identity and frames, or `None` after
    /// `new` and `reset`.
    seen: Option<(u64, usize)>,
    /// `start` and `end` as set, shares of the recording.
    shares: [f32; 2],
    /// `crossfade` as set, in ms.
    crossfade_ms: f32,
    /// `tune` in semitones, and `octave`, a whole number.
    tune: f32,
    octave: f32,
    /// The engine's rate.
    sample_rate: f32,
    /// The playhead after the last call.
    playhead: f32,
}

impl Reader {
    const PHASE_IN: usize = input_index!(READER, "phase");
    const START: usize = param_index!(READER, "start");
    const END: usize = param_index!(READER, "end");
    const CROSSFADE: usize = param_index!(READER, "crossfade");
    const TUNE: usize = param_index!(READER, "tune");
    const OCTAVE: usize = param_index!(READER, "octave");
    const LEVEL: usize = param_index!(READER, "level");
    const AUDIO: usize = data_index!(READER, "audio");

    /// A reader at its defaults, with no audio seen.
    fn new(sample_rate: f32) -> Self {
        let crossfade_ms = READER.params[Self::CROSSFADE].default;
        Self {
            read: SampleRead::new(sample_rate),
            hold: MarkerHold::new(sample_rate),
            crossfade: Smoothed64::new(
                Self::fade_samples(crossfade_ms, sample_rate),
                sample_rate,
                MARKER_SECONDS,
            ),
            level: Smoothed::new(READER.params[Self::LEVEL].default, sample_rate, LEVEL_SECONDS),
            edge: EdgeDetector::default(),
            seen: None,
            shares: [READER.params[Self::START].default, READER.params[Self::END].default],
            crossfade_ms,
            tune: 0.0,
            octave: 0.0,
            sample_rate,
            playhead: -1.0,
        }
    }

    /// `crossfade` in samples of the recording at the engine's rate.
    fn fade_samples(ms: f32, sample_rate: f32) -> f64 {
        f64::from(ms.max(0.0)) * 0.001 * f64::from(sample_rate)
    }

    /// The markers' targets: whole samples of a recording of `frames`
    /// (rule 4). A share that is not a number counts as its parameter's
    /// default, so it never reaches the smoothers, where it would stay.
    fn targets(shares: [f32; 2], frames: usize) -> [f64; 2] {
        let defaults = [READER.params[Self::START].default, READER.params[Self::END].default];
        let mut targets = [0.0; 2];
        for ((target, share), default) in targets.iter_mut().zip(shares).zip(defaults) {
            let share = if share.is_nan() { default } else { share.clamp(0.0, 1.0) };
            *target = (f64::from(share) * frames as f64).round();
        }
        targets
    }

    /// The own phase's speed in samples of the recording per sample:
    /// `2^(10v)`. A pitch that is not a number runs at the largest step
    /// (rule 3, oscillators.md rule 5).
    fn speed(pitch: f32, tune: f32, octave: f32) -> f64 {
        let v = f64::from(pitch) + f64::from(tune) / 120.0 + f64::from(octave.round()) / 10.0;
        if v.is_nan() { f64::INFINITY } else { (10.0 * v).exp2() }
    }
}

impl Module for Reader {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let buffer = io.buffer(Self::AUDIO);
        let identity = buffer.map_or((0, 0), |buffer| (buffer.audio_id(), buffer.frames()));
        let audio: &[f32] = buffer.map_or(&[], |buffer| buffer.channel(ctx.channel()));
        let frames = audio.len();
        let own = io.uses_default(Self::PHASE_IN);
        let (start, end, crossfade, tune, octave, level) = (
            io.param(Self::START),
            io.param(Self::END),
            io.param(Self::CROSSFADE),
            io.param(Self::TUNE),
            io.param(Self::OCTAVE),
            io.param(Self::LEVEL),
        );
        // New audio snaps the markers to the first sample's targets, which
        // an assignment may have moved from the knobs.
        let first = if io.frames() > 0 {
            [start.at_or(0, self.shares[0]), end.at_or(0, self.shares[1])]
        } else {
            self.shares
        };
        let mut new_audio = false;
        match self.seen {
            // The first audio is adopted with no fade.
            None => self.hold.snap(Self::targets(first, frames)),
            // Each load has its own `audio_id`, so any other audio is new.
            Some(seen) if seen != identity => {
                new_audio = true;
                self.hold.snap(Self::targets(first, frames));
            }
            Some(_) => {}
        }
        self.seen = Some(identity);
        // By position: `pitch`, `phase`, `trigger`, and `out`.
        let ([pitch, phase, trigger], [out]) = io.split::<3, 1>();
        for i in 0..out.len() {
            // Followed every sample, so pulling a phase cable while the gate
            // is high does not fire.
            let rising = self.edge.rising(trigger[i]);
            let trigger = rising && own;
            let shares = [start.at_or(i, self.shares[0]), end.at_or(i, self.shares[1])];
            let jump = self
                .hold
                .update(Self::targets(shares, frames), trigger, self.read.fade_ready());
            let [s, e] = self.hold.tick();
            self.crossfade.set_target(Self::fade_samples(
                crossfade.at_or(i, self.crossfade_ms),
                self.sample_rate,
            ));
            let markers = Markers {
                start: s.min(e),
                end: e,
                crossfade: self.crossfade.tick(),
            };
            let source = if own {
                Source::Own {
                    speed: Self::speed(pitch[i], tune.at_or(i, self.tune), octave.at_or(i, self.octave)),
                }
            } else {
                Source::Cable(f64::from(phase[i]))
            };
            let events = Events {
                new_audio: new_audio && i == 0,
                trigger,
                jump,
            };
            let gain = level.at_or(i, self.level.tick());
            out[i] = self.read.tick(audio, source, events, &markers) * gain;
        }
        self.playhead = self.read.playhead(frames);
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::START => self.shares[0] = value,
            Self::END => self.shares[1] = value,
            Self::CROSSFADE => self.crossfade_ms = value,
            Self::TUNE => self.tune = value,
            Self::OCTAVE => self.octave = value.round(),
            Self::LEVEL => self.level.set_target(value),
            _ => {}
        }
    }

    /// `level`'s glide, a gain. The markers and `crossfade` have no
    /// `smooth`, so the engine never starts a glide from theirs.
    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::LEVEL => self.level.gliding(),
            _ => None,
        }
    }

    fn reset(&mut self) {
        let frames = self.seen.map_or(0, |(_, frames)| frames);
        self.hold.snap(Self::targets(self.shares, frames));
        self.crossfade
            .reset(Self::fade_samples(self.crossfade_ms, self.sample_rate));
        let level = self.level.target();
        self.level.reset(level);
        self.edge.reset();
        self.seen = None;
        self.read.reset();
        self.playhead = -1.0;
    }

    fn displays(&self, values: &mut [f32]) {
        if let Some(playhead) = values.first_mut() {
            *playhead = self.playhead;
        }
    }
}

#[cfg(test)]
mod tests;
