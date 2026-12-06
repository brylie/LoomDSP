//! The Delay's time: the one function `process` takes its time from on
//! every frame, and the taps face draws from (module-faces.md, The taps
//! face; delay-effect.md, rules 5 to 9 and 26).

use super::{
    DIFFUSE, DIFFUSER_SECONDS, Delay, MOST_SECONDS, NOTE_NAMES, NOTES_FROM, REVERSE, REVERSE_LEAST_SECONDS,
    REVERSE_MOST_SECONDS, RIGHT_LONGER, SHIMMER, TAPPED, shimmer,
};
use crate::clock::{rate_index, rate_seconds};
use loom_core::Tempo;
use loom_dsp::echo;
use loom_dsp::pitch_shift::PitchShifter;

/// The settings the time reads, at one frame: each as the parameter or the
/// cable into it gives it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Settings {
    /// The mode.
    pub(super) mode: u32,
    /// True in Notes, false in Seconds.
    pub(super) in_notes: bool,
    /// Time, in seconds.
    pub(super) time: f32,
    /// Note, as its parameter value.
    pub(super) note: f32,
    /// Taps, as its parameter value.
    pub(super) taps: f32,
}

impl Settings {
    /// The settings in a set of the Delay's parameters.
    pub(super) fn of(params: &[f32]) -> Self {
        Self {
            mode: Delay::mode_of(params[Delay::MODE]),
            in_notes: params[Delay::TIME_MODE] >= 0.5,
            time: params[Delay::TIME],
            note: params[Delay::TIME_NOTE],
            taps: params[Delay::TAPS],
        }
    }

    /// The time asked for, in seconds, before any limit: Time in Seconds,
    /// or the note's length at the tempo in Notes (rule 5).
    pub(super) fn seconds(&self, tempo: Tempo) -> f64 {
        if self.in_notes {
            let note = rate_index(self.note).min(NOTE_NAMES.len() - 1);
            rate_seconds(NOTES_FROM + note, tempo.bpm, tempo.quarters_per_bar)
        } else {
            f64::from(self.time)
        }
    }

    /// The taps the mode plays: the setting in the modes that tap, 1 in the
    /// others (rule 26).
    pub(super) fn taps(&self) -> usize {
        if TAPPED.contains(&self.mode) {
            (self.taps.round().clamp(1.0, echo::MOST_TAPS as f32)) as usize
        } else {
            1
        }
    }
}

/// The floors of the time that follow from the sample rate, in samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Floors {
    /// The sample rate.
    pub(super) rate: f64,
    /// Diffuse's chain on the longer side: the sum of its all-pass lengths
    /// (rule 19).
    pub(super) chain: f64,
    /// Shimmer's shift: how much sooner its main head reads (rule 23).
    pub(super) shimmer: f64,
}

impl Floors {
    /// The floors at this sample rate, worked out as the module's own new
    /// state is.
    pub(super) fn at(rate: f64) -> Self {
        Self {
            rate,
            chain: diffuser_lengths(1, rate).iter().sum::<usize>() as f64,
            shimmer: shimmer_shift(rate),
        }
    }
}

/// A side's all-pass lengths, in samples: primes near [`DIFFUSER_SECONDS`],
/// and [`RIGHT_LONGER`] longer on the right side, side 1 (rule 19).
pub(super) fn diffuser_lengths(side: usize, rate: f64) -> [usize; 4] {
    let scale = if side == 0 { 1.0 } else { RIGHT_LONGER };
    DIFFUSER_SECONDS.map(|seconds| echo::nearest_prime((seconds * scale * rate).round() as usize))
}

/// Shimmer's shift at this rate: the shifters' mean delay, rounded to a
/// whole sample. The same window serves every ratio, so one mean serves
/// them all. Where the window is odd, as at 22.05 kHz, the mean falls
/// halfway between samples, and rounding puts the echo half a sample early.
pub(super) fn shimmer_shift(rate: f64) -> f64 {
    PitchShifter::mean_for(shimmer::WINDOW_SECONDS, rate as f32).round()
}

/// The time the echoes move to, in whole samples, and whether a limit holds
/// it (rules 5 to 9). The shortest time is the mode's floor times the taps,
/// so the first tap still reads at the floor (rule 26).
pub(super) fn limit(seconds: f64, mode: u32, taps: usize, floors: &Floors) -> (f64, bool) {
    let requested = (seconds * floors.rate).round();
    let floor = match mode {
        DIFFUSE => floors.chain + 2.0,
        REVERSE => (REVERSE_LEAST_SECONDS * floors.rate).round(),
        SHIMMER => floors.shimmer + 2.0,
        _ => 2.0,
    } * taps as f64;
    let most = if mode == REVERSE {
        REVERSE_MOST_SECONDS
    } else {
        MOST_SECONDS
    };
    let most = (most * floors.rate).round();
    let total = if requested.is_nan() {
        floor
    } else {
        requested.clamp(floor, most)
    };
    (total, total != requested)
}

/// The Delay's time, its `TapsTime`: from its parameters, the tempo, and
/// the sample rate, the time T in seconds the echoes move to, and whether
/// it is held. It is `process`'s own code, so T is `time_now`. It
/// allocates nothing; it works out the floors on each call, which
/// `process` keeps instead, since they change only with the rate.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the taps face names it in `FaceDraw::Taps`, in its own commit of #951"
    )
)]
pub(crate) fn taps_time(params: &[f32], tempo: Tempo, rate: f64) -> (f64, bool) {
    let settings = Settings::of(params);
    let (total, held) = limit(
        settings.seconds(tempo),
        settings.mode,
        settings.taps(),
        &Floors::at(rate),
    );
    (total / rate, held)
}

#[cfg(test)]
mod tests;
