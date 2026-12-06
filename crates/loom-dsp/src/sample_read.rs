//! Reading a recording by a phase: the loop, its seam, and the fades.
//!
//! [`SampleRead`] plays one channel of a recording from `start` to `end`,
//! again and again. Its read place is `p = s + φ·L`, in samples, where `s` is
//! the lower marker's place, `L = max(e - s, 1)` the loop's length, and `φ`
//! a phase from 0 to 1: its own, moving `speed` samples of the recording each
//! sample, or a phase cable's. It reads between samples with the Catmull-Rom
//! cubic ([`crate::interpolate::catmull_rom`]).
//!
//! - **The seam.** Over the last or the first `crossfade` of the loop, it
//!   plays two places at once and crossfades them with equal power, using the
//!   audio before `start` or after `end`, so the jump back to `start`
//!   continues the same sound. With no room, the loop wraps hard.
//! - **Fades.** A trigger, a marker jump, a marker move that leaves the read
//!   outside the loop, and new audio fade the old read out over 5 ms, with at
//!   most two old reads fading at once.
//! - **The clock.** A jump and a marker-move wrap start a fade only once 5 ms
//!   have passed since the last one ([`SampleRead::fade_ready`]). A wrap that
//!   must wait plays on in the loop it was in, and moves into the new loop
//!   with one fade at the next allowed sample.
//!
//! The rules are in `docs/design/buffer-reader.md` (rules 3 to 13), and the
//! background in `docs/learn/playing-recorded-audio.md`. Sources: E. Catmull
//! and R. Rom, "A Class of Local Interpolating Splines", 1974 (the cubic);
//! M. Fink, M. Holters, and U. Zölzer, "Signal-Matched Power-Complementary
//! Cross-Fading and Dry-Wet Mixing", DAFx-16, 2016 (equal-power fades for
//! uncorrelated audio, equal gain for alike audio); C. Roads, *The Computer
//! Music Tutorial*, 1996 (sampling and looping).
//!
//! ```
//! use loom_dsp::sample_read::{Events, Markers, SampleRead, Source};
//!
//! // A ramp: sample k is k.
//! let audio: Vec<f32> = (0..8).map(|k| k as f32).collect();
//! let markers = Markers { start: 2.0, end: 6.0, crossfade: 0.0 };
//! let mut read = SampleRead::new(48_000.0);
//! let own = Source::Own { speed: 1.0 };
//! let mut out = Vec::new();
//! for _ in 0..5 {
//!     out.push(read.tick(&audio, own, Events::default(), &markers));
//! }
//! // From `start`, one sample a sample, and round to `start` again.
//! assert_eq!(out, [2.0, 3.0, 4.0, 5.0, 2.0]);
//! ```

use core::f64::consts::PI;

use crate::interpolate::catmull_rom;
use crate::phase::{MAX_STEP, Phasor};

/// Where the read's phase comes from this sample.
#[derive(Debug, Clone, Copy)]
pub enum Source {
    /// The own phase, moving `speed` samples of the recording per sample
    /// (`2^{10v}` for a pitch `v`), at most `MAX_STEP` of the loop. +∞ runs
    /// at the largest step. NaN stops the read, as a guard: a caller that
    /// follows oscillator rule 5 maps a NaN pitch to the largest step before
    /// it calls, as the Buffer Reader module does.
    Own {
        /// Samples of the recording per sample of output.
        speed: f64,
    },
    /// A phase cable's value. It is wrapped into 0 to 1; a value that is not
    /// finite reads 0, as `Phasor::set` does.
    Cable(f64),
}

/// What happened this sample. More than one can be set. At most one fade
/// starts, by the precedence `new_audio`, `trigger`, `jump`, a falling
/// cable's first wrap, then a wrap from a marker move. With a
/// [`Source::Cable`], `trigger` is dropped before the precedence runs. A jump
/// and a marker-move wrap wait for [`SampleRead::fade_ready`]; new audio, a
/// trigger, and a falling cable's first wrap never wait.
#[derive(Debug, Clone, Copy, Default)]
pub struct Events {
    /// New audio in the slot: the fading reads are dropped, and the read fades
    /// in from silence, or starts at full level from 0 when `trigger` is also
    /// set.
    pub new_audio: bool,
    /// A trigger, with the own phase only: the read starts again from 0 at
    /// full level, and the old read fades out.
    pub trigger: bool,
    /// A marker jump: the new read fades in as the old fades out. `tick` acts
    /// on it as sent; a caller sends it only when [`SampleRead::fade_ready`]
    /// is true. On the first sample after `new` or `reset`, nothing has
    /// sounded, so it is a plain move with no fade.
    pub jump: bool,
}

/// The markers this sample, in samples of the recording.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Markers {
    /// `s`, the lower of the two markers' places.
    pub start: f64,
    /// `e`, `end`'s place. The loop's top is `s + max(e - s, 1)`.
    pub end: f64,
    /// The crossfade's length `C`.
    pub crossfade: f64,
}

impl Markers {
    /// The markers with every value finite, not negative, and at most 1e15.
    #[inline]
    fn clean(self) -> Self {
        debug_assert!(
            self.start.is_finite() && self.end.is_finite() && self.crossfade.is_finite(),
            "markers {self:?}"
        );
        debug_assert!(
            self.start >= 0.0 && self.end >= 0.0 && self.crossfade >= 0.0,
            "markers {self:?}"
        );
        // Far past any recording, and small enough that a read's index plus
        // its neighbours never overflows an `i64`.
        const MOST: f64 = 1e15;
        let clean = |x: f64| if x.is_finite() { x.clamp(0.0, MOST) } else { 0.0 };
        Self {
            start: clean(self.start),
            end: clean(self.end),
            crossfade: clean(self.crossfade),
        }
    }

    /// `L`, the loop's length: at least one sample, so crossed or meeting
    /// markers play the one sample at `s`.
    #[inline]
    fn length(&self) -> f64 {
        (self.end - self.start).max(1.0)
    }

    /// The fade before `start` and the one after `end`, for `frames` frames.
    #[inline]
    fn fades(&self, frames: f64) -> (f64, f64) {
        let length = self.length();
        let top = self.start + length;
        let before = self.crossfade.min(length / 2.0).min(self.start);
        let after = self.crossfade.min(length / 2.0).min((frames - top).max(0.0));
        (before, after)
    }
}

/// Which side of the loop the seam takes its audio from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// The audio before `start`: the fade is at the loop's end.
    Before,
    /// The audio after `end`: the fade is at the loop's start.
    After,
}

/// One read: the live read, a held read, or a fading read. A push copies it
/// whole, so a fading read plays on at its own place, on its own markers.
#[derive(Debug, Clone, Copy)]
struct Read {
    /// `φ`: the place as a share of the loop. Only a read with `wraps` false
    /// leaves 0 to 1.
    phase: f64,
    /// Whether the read has wrapped since it started.
    wrapped: bool,
    /// The side of the seam.
    side: Side,
    /// The markers it reads with.
    markers: Markers,
    /// `F`, the fade of its side, in samples.
    fade: f64,
    /// Its step in `φ` per sample, kept when it is pushed.
    step: f64,
    /// False only for the old read of a falling first wrap: it plays on past
    /// `start` on the real audio and never wraps.
    wraps: bool,
}

impl Read {
    /// A read at phase 0 that has not wrapped.
    const START: Self = Self {
        phase: 0.0,
        wrapped: false,
        side: Side::Before,
        markers: Markers {
            start: 0.0,
            end: 0.0,
            crossfade: 0.0,
        },
        fade: 0.0,
        step: 0.0,
        wraps: true,
    };

    /// The place `p` in samples.
    #[inline]
    fn place(&self) -> f64 {
        self.markers.start + self.phase * self.markers.length()
    }

    /// Works out `F` for its side again, and chooses the side again if `φ` is
    /// in neither side's window, or at once when `now` is set (rule 9).
    #[inline]
    fn follow(&mut self, frames: f64, now: bool) {
        let (before, after) = self.markers.fades(frames);
        let length = self.markers.length();
        let outside = self.phase >= after / length && self.phase < 1.0 - before / length;
        if now || outside {
            self.side = if after > before { Side::After } else { Side::Before };
        }
        self.fade = match self.side {
            Side::Before => before,
            Side::After => after,
        };
    }

    /// The read's output: rule 9's seam, with rule 8's neighbours.
    #[inline]
    fn output(&self, audio: &[f32]) -> f32 {
        let place = self.place();
        if !self.wraps {
            return real(audio, place);
        }
        let fade = self.fade;
        if fade < 1.0 {
            return looped(audio, place, &self.markers);
        }
        let length = self.markers.length();
        let top = self.markers.start + length;
        match self.side {
            Side::Before => {
                let u = top - place;
                if u < fade {
                    let (out, into) = weights(1.0 - u / fade);
                    out * real(audio, place) + into * real(audio, place - length)
                } else {
                    real(audio, place)
                }
            }
            Side::After => {
                let u = place - self.markers.start;
                if u < fade && self.wrapped {
                    let (out, into) = weights(u / fade);
                    out * real(audio, place + length) + into * real(audio, place)
                } else {
                    real(audio, place)
                }
            }
        }
    }

    /// Moves the read on by its step, wrapping at the loop's ends if it
    /// wraps.
    #[inline]
    fn advance(&mut self) {
        self.phase += self.step;
        if self.wraps && !(0.0..1.0).contains(&self.phase) {
            self.phase = wrap_phase(self.phase).0;
            self.wrapped = true;
        }
    }
}

/// The equal-power weights `cos(πt/2)` and `sin(πt/2)` (rule 10).
#[inline]
fn weights(t: f64) -> (f32, f32) {
    let angle = 0.5 * PI * t;
    (angle.cos() as f32, angle.sin() as f32)
}

/// Sample `index` of `audio`, and 0 past either end.
#[inline]
fn at(audio: &[f32], index: i64) -> f32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| audio.get(i))
        .copied()
        .unwrap_or(0.0)
}

/// The cubic at `place` on the real neighbours, 0 past either end.
#[inline]
fn real(audio: &[f32], place: f64) -> f32 {
    let floor = place.floor();
    let t = (place - floor) as f32;
    let k = floor as i64;
    catmull_rom(at(audio, k - 1), at(audio, k), at(audio, k + 1), at(audio, k + 2), t)
}

/// The cubic at `place` with the neighbours wrapped within the loop by its
/// rounded length, so a hard wrap reads one cycle (rule 8).
#[inline]
fn looped(audio: &[f32], place: f64, markers: &Markers) -> f32 {
    let start = markers.start;
    let length = markers.length();
    let top = start + length;
    let whole = (length.round() as i64).max(1);
    let wrap = |mut i: i64| {
        // At most two passes: the neighbours lie within two samples.
        for _ in 0..3 {
            if (i as f64) >= top {
                i -= whole;
            } else {
                break;
            }
        }
        for _ in 0..3 {
            if (i as f64) < start {
                i += whole;
            } else {
                break;
            }
        }
        i
    };
    let floor = place.floor();
    let t = (place - floor) as f32;
    let k = floor as i64;
    catmull_rom(
        at(audio, wrap(k - 1)),
        at(audio, wrap(k)),
        at(audio, wrap(k + 1)),
        at(audio, wrap(k + 2)),
        t,
    )
}

/// `φ` wrapped into 0 to 1, and whether it had to wrap.
#[inline]
fn wrap_phase(phase: f64) -> (f64, bool) {
    if (0.0..1.0).contains(&phase) {
        return (phase, false);
    }
    let mut phasor = Phasor::new();
    phasor.set(phase);
    (phasor.phase(), true)
}

/// A read fading out: its read, its own fade-in if it had one, and the start
/// of each fade since it was pushed.
#[derive(Debug, Clone, Copy)]
struct Fading {
    /// The read, on the markers it had when pushed.
    read: Read,
    /// When its own fade-in started, if it was still fading in.
    fade_in: Option<u64>,
    /// When it was pushed, and when the next fade started, if one has.
    outs: [Option<u64>; 2],
}

/// Which kind of source played last sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The own phase.
    Own,
    /// A phase cable.
    Cable,
}

/// Plays a recording by a phase, with the loop seam and the 5 ms fades of the
/// Buffer Reader (`docs/design/buffer-reader.md`). It holds no heap memory,
/// so a clone is its whole state.
#[derive(Debug, Clone)]
pub struct SampleRead {
    /// The live read.
    live: Read,
    /// When the live read's fade-in started, if it is fading in.
    fade_in: Option<u64>,
    /// Whether a wrap is held: the live read keeps its markers.
    held: bool,
    /// The own phase.
    own: Phasor,
    /// The source last sample, or `None` after `new` and `reset`.
    kind: Option<Kind>,
    /// The cable's phase last sample.
    last_cable: f64,
    /// Samples of output so far.
    now: u64,
    /// When the last fade started, or `None` if none has.
    last_fade: Option<u64>,
    /// `n₅`: 5 ms of output, in samples.
    fade_length: u64,
    /// The reads fading out.
    fading: [Option<Fading>; 2],
    /// The live read's place, as last output.
    place: f64,
    /// How many fades have started, for tests.
    #[cfg(test)]
    fade_starts: u64,
}

impl SampleRead {
    /// A reader at `sample_rate`, at phase 0, with no fade.
    #[inline]
    pub fn new(sample_rate: f32) -> Self {
        let fade_length = (0.005 * f64::from(sample_rate)).round().max(1.0) as u64;
        Self {
            live: Read::START,
            fade_in: None,
            held: false,
            own: Phasor::new(),
            kind: None,
            last_cable: 0.0,
            now: 0,
            last_fade: None,
            fade_length,
            fading: [None; 2],
            place: 0.0,
            #[cfg(test)]
            fade_starts: 0,
        }
    }

    /// Back to the state of [`SampleRead::new`].
    #[inline]
    pub fn reset(&mut self) {
        let fade_length = self.fade_length;
        *self = Self {
            fade_length,
            ..Self::new(1.0)
        };
    }

    /// Whether a jump or a marker-move wrap may start a fade now: 5 ms have
    /// passed since the last fade started. True after `new` and `reset`.
    #[inline]
    pub fn fade_ready(&self) -> bool {
        self.last_fade.is_none_or(|start| self.now - start >= self.fade_length)
    }

    /// The read place now, as a share of `frames`, or -1 while nothing plays.
    #[inline]
    pub fn playhead(&self, frames: usize) -> f32 {
        if frames == 0 {
            -1.0
        } else {
            (self.place / frames as f64) as f32
        }
    }

    /// How many reads are fading out now, 0 to 2.
    #[inline]
    pub fn fading_reads(&self) -> usize {
        self.fading.iter().flatten().count()
    }

    /// One output sample of `audio`, one channel of the recording.
    #[inline]
    pub fn tick(&mut self, audio: &[f32], source: Source, events: Events, markers: &Markers) -> f32 {
        let frames = audio.len() as f64;
        let markers = markers.clean();
        let (kind, cable) = match source {
            Source::Own { .. } => (Kind::Own, None),
            Source::Cable(phase) => (
                Kind::Cable,
                Some(wrap_phase(if phase.is_finite() { phase } else { 0.0 }).0),
            ),
        };
        // A wild pitch runs at the largest step (rule 3): +∞ reaches
        // `MAX_STEP`, and NaN stops the read.
        let speed = match source {
            Source::Own { speed } if !speed.is_nan() => speed.max(0.0),
            _ => 0.0,
        };
        let trigger = events.trigger && kind == Kind::Own;
        let fresh = self.kind != Some(kind);

        // The live read at this sample's phase, on last sample's markers, and
        // the read that would fade out if a fade started. On a change of
        // source, `old` is the fresh read, so with a trigger or a jump on the
        // same sample the read that sounded is not faded here: live-patching
        // rule 9 fades the cable change downstream.
        let mut old = self.live;
        if fresh {
            self.held = false;
            self.live.wrapped = false;
            self.live.markers = markers;
            self.live.phase = cable.unwrap_or(self.own.phase());
            self.live.step = 0.0;
            self.live.follow(frames, true);
            old = self.live;
        }
        let mut falling_first = false;
        if let Some(phase) = cable {
            if !fresh {
                let change = phase - self.last_cable;
                let step = (change - change.round()).clamp(-MAX_STEP, MAX_STEP);
                self.live.step = step;
                old.step = step;
                old.phase = phase;
                if change > 0.5 && self.live.side == Side::After && !self.live.wrapped {
                    // A falling read's first wrap, before it has wrapped up,
                    // is a jump (rule 9.5): the old read goes on below
                    // `start`, into the real audio there.
                    falling_first = true;
                    old.phase = phase - 1.0;
                    old.wraps = false;
                } else if change.abs() > 0.5 {
                    old.wrapped = true;
                }
                if change.abs() > 0.5 {
                    self.live.wrapped = true;
                }
                self.live.phase = phase;
            }
            self.last_cable = phase;
        } else {
            let step = (speed / self.live.markers.length()).min(MAX_STEP);
            self.live.step = step;
            old.step = step;
        }

        if events.new_audio {
            self.fading = [None; 2];
            self.held = false;
            self.live.markers = markers;
            if trigger {
                self.restart();
            } else {
                self.fade_in = Some(self.now);
            }
            // The read starts again from silence, or from 0 with a trigger,
            // so choosing its side now cannot step.
            self.live.follow(frames, true);
            self.started_fade();
        } else if trigger {
            self.push(old);
            self.held = false;
            self.live.markers = markers;
            self.restart();
            // The new read starts at phase 0 and has not wrapped, so it plays
            // `R(p)` in either window: choosing its side now cannot step.
            self.live.follow(frames, true);
            self.started_fade();
        } else if events.jump {
            self.fade_into(old, markers, cable, frames);
        } else if falling_first {
            self.push(old);
            self.live.markers = markers;
            self.fade_in = Some(self.now);
            self.started_fade();
        } else if kind == Kind::Cable {
            self.live.markers = markers;
        } else if self.held {
            if self.fade_ready() {
                self.fade_into(old, markers, None, frames);
            }
        } else if markers.start.to_bits() != self.live.markers.start.to_bits()
            || markers.end.to_bits() != self.live.markers.end.to_bits()
        {
            // Rule 5: the read stays where it is.
            let rebased = (self.live.place() - markers.start) / markers.length();
            if (0.0..1.0).contains(&rebased) {
                self.live.phase = rebased;
                self.live.markers = markers;
            } else if self.fade_ready() {
                self.fade_into(old, markers, None, frames);
            } else {
                self.held = true;
            }
        } else {
            self.live.markers = markers;
        }
        // Set only now, so `push` knows the first sample after `new`.
        self.kind = Some(kind);
        if kind == Kind::Own {
            self.live.step = (speed / self.live.markers.length()).min(MAX_STEP);
        }
        self.live.follow(frames, false);

        // The output: the live read, and each fading read, by its gain.
        let mut out = self.live.output(audio) * self.fade_in_gain(self.fade_in);
        for fading in self.fading.iter().flatten() {
            let gain = self.fade_in_gain(fading.fade_in) * self.fade_out_gain(&fading.outs);
            out += fading.read.output(audio) * gain;
        }
        self.place = self.live.place();

        // The step.
        if kind == Kind::Own {
            self.own.set(self.live.phase);
            let before = self.own.phase();
            self.own.advance(self.live.step);
            if self.own.phase() < before {
                self.live.wrapped = true;
            }
            self.live.phase = self.own.phase();
        }
        for fading in self.fading.iter_mut().flatten() {
            fading.read.advance();
        }
        self.now += 1;
        let (now, length) = (self.now, self.fade_length);
        for slot in &mut self.fading {
            if slot.is_some_and(|f| f.outs[0].is_some_and(|start| now - start >= length)) {
                *slot = None;
            }
        }
        if self.fade_in.is_some_and(|start| now - start >= length) {
            self.fade_in = None;
        }
        out
    }

    /// Fades `old` out and the live read, moved onto `markers`, in: a jump,
    /// a marker-move wrap, or a held wrap's release. The new read chooses
    /// its side at once (rule 9.2); it enters at `1 - w(0) = 0`, so the
    /// choice cannot step. On the first sample after `new` or `reset`
    /// nothing sounded, so it is a plain move.
    #[inline]
    fn fade_into(&mut self, old: Read, markers: Markers, cable: Option<f64>, frames: f64) {
        let first = self.kind.is_none();
        self.push(old);
        self.held = false;
        self.move_into(markers, cable);
        self.live.follow(frames, true);
        if !first {
            self.fade_in = Some(self.now);
            self.started_fade();
        }
    }

    /// Starts the live read again from phase 0 at full level.
    #[inline]
    fn restart(&mut self) {
        self.own.reset();
        self.live.phase = 0.0;
        self.live.wrapped = false;
        self.fade_in = None;
    }

    /// Moves the live read onto `markers`: the own phase's place rebased and
    /// wrapped into the loop, or the cable's phase on them.
    #[inline]
    fn move_into(&mut self, markers: Markers, cable: Option<f64>) {
        let phase = match cable {
            Some(phase) => phase,
            None => {
                let (phase, wrapped) = wrap_phase((self.live.place() - markers.start) / markers.length());
                if wrapped {
                    self.live.wrapped = true;
                }
                phase
            }
        };
        self.live.phase = phase;
        self.live.markers = markers;
    }

    /// Pushes `read` as a fading read, with the live read's fade-in. Every
    /// older fading read fades by this fade too, and a third drops the
    /// oldest.
    #[inline]
    fn push(&mut self, read: Read) {
        // After `new` and `reset` nothing has played, so nothing fades out.
        if self.kind.is_none() {
            return;
        }
        let now = self.now;
        // A free slot, or the oldest read's when both are full.
        let slot = match self.fading {
            [Some(a), Some(b)] => usize::from(b.outs[0] < a.outs[0]),
            [None, _] => 0,
            [Some(_), None] => 1,
        };
        self.fading[slot] = None;
        for fading in self.fading.iter_mut().flatten() {
            fading.outs[1] = Some(now);
        }
        self.fading[slot] = Some(Fading {
            read,
            fade_in: self.fade_in,
            outs: [Some(now), None],
        });
    }

    /// Restarts the fade clock.
    #[inline]
    fn started_fade(&mut self) {
        self.last_fade = Some(self.now);
        #[cfg(test)]
        {
            self.fade_starts += 1;
        }
    }

    /// `w = ½(1 + cos πt)` for a fade that started at `start`.
    #[inline]
    fn fade_out(&self, start: u64) -> f32 {
        let t = (self.now - start) as f64 / self.fade_length as f64;
        if t >= 1.0 {
            0.0
        } else {
            (0.5 * (1.0 + (PI * t).cos())) as f32
        }
    }

    /// The gain of a fade-in that started at `start`: `1 - w`, or 1.
    #[inline]
    fn fade_in_gain(&self, start: Option<u64>) -> f32 {
        start.map_or(1.0, |start| 1.0 - self.fade_out(start))
    }

    /// The product of `w` for each fade since a read was pushed.
    #[inline]
    fn fade_out_gain(&self, outs: &[Option<u64>; 2]) -> f32 {
        outs.iter().flatten().map(|&start| self.fade_out(start)).product()
    }
}

#[cfg(test)]
mod tests;
