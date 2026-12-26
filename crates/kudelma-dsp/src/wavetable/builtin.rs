//! The built-in tables, made from their harmonic sums
//! (`docs/design/wavetables.md`, rules 17 to 21).
//!
//! Each level of a frame is its sum of sines cut at the level's top, worked out
//! in `f64` and then rounded to `f32`. The sines come from one table of the
//! level's length, read at `h·n mod length`, so no transform rounds them. Each
//! frame's harmonics stop at 1,023, so nothing is at level 0's Nyquist bin.
//!
//! - Every frame rises through its middle at phase 0.
//! - Level 0's samples peak at 1. One factor scales all the levels of a frame.
//! - The Pulse width frames have no mean: their sums have no harmonic 0.
//!
//! The sums are the Fourier series of each shape, from first principles.
//!
//! ```
//! use kudelma_dsp::wavetable::builtin::{Builtin, BuiltinBuilder};
//! use kudelma_dsp::wavetable::levels::ALL_SAMPLES;
//!
//! let mut builder = BuiltinBuilder::new();
//! let mut out = vec![0.0; ALL_SAMPLES];
//! builder.build(Builtin::Basic, 0, &mut out);
//! // Frame 0 of Basic is a sine: a quarter of the way through, it is at its peak.
//! assert!((out[512] - 1.0).abs() < 1e-6);
//! ```

use super::levels::{ALL_SAMPLES, FRAME, HIGHEST, LENGTHS, LEVELS, SHORTEST};
use std::f64::consts::{PI, TAU};

/// A built-in table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Builtin {
    /// A sine, a triangle, a ramp, and a square.
    Basic,
    /// A sine that gains one harmonic per frame, up to a ramp of 64 harmonics.
    Harmonics,
    /// A square that narrows to a pulse that is high for 1/32 of the cycle.
    PulseWidth,
}

impl Builtin {
    /// Every built-in table, in the order of the Table list.
    pub const ALL: [Self; 3] = [Self::Basic, Self::Harmonics, Self::PulseWidth];

    /// How many frames the table has.
    #[inline]
    #[must_use]
    pub const fn frames(self) -> usize {
        match self {
            Self::Basic => 4,
            Self::Harmonics | Self::PulseWidth => 64,
        }
    }

    /// The table's ID, as a patch writes it. IDs never change once released.
    #[inline]
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Harmonics => "harmonics",
            Self::PulseWidth => "pulse_width",
        }
    }

    /// The table's name, as the Table list shows it.
    #[inline]
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Harmonics => "Harmonics",
            Self::PulseWidth => "Pulse width",
        }
    }

    /// The table with this ID, if there is one.
    #[inline]
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|table| table.id() == id)
    }
}

/// The width of frame `j` of Pulse width: from 1/2 at frame 0 to 1/32 at frame
/// 63, in equal steps.
#[inline]
#[must_use]
pub fn pulse_width(j: usize) -> f64 {
    0.5 - j as f64 * (0.5 - 1.0 / 32.0) / 63.0
}

/// The sine and cosine weight of harmonic `h` in frame `j` of `table`, before
/// the frame is scaled. Frames past the table's last are silent.
#[must_use]
fn weights(table: Builtin, j: usize, h: usize) -> (f64, f64) {
    let hf = h as f64;
    let odd = h % 2 == 1;
    // (-1)^(h+1): 1 for an odd harmonic, -1 for an even one.
    let alternate = if odd { 1.0 } else { -1.0 };
    match (table, j) {
        (Builtin::Basic, 0) => (if h == 1 { 1.0 } else { 0.0 }, 0.0),
        (Builtin::Basic, 1) if odd => {
            // (-1)^((h-1)/2): 1 for h = 1, 5, 9, and -1 for h = 3, 7, 11.
            let sign = if h % 4 == 1 { 1.0 } else { -1.0 };
            (8.0 / (PI * PI) * sign / (hf * hf), 0.0)
        }
        (Builtin::Basic, 2) => (2.0 / PI * alternate / hf, 0.0),
        (Builtin::Basic, 3) if odd => (4.0 / PI / hf, 0.0),
        (Builtin::Harmonics, _) if j < 64 && h <= j + 1 => (alternate / hf, 0.0),
        (Builtin::PulseWidth, _) if j < 64 => {
            let angle = TAU * hf * pulse_width(j);
            (2.0 * (1.0 - angle.cos()) / (PI * hf), 2.0 * angle.sin() / (PI * hf))
        }
        _ => (0.0, 0.0),
    }
}

/// The factor that brings the peak of `samples` to 1, or 1 for silence.
fn peak_scale(samples: &[f64]) -> f64 {
    let peak = samples.iter().fold(0.0f64, |peak, &v| peak.max(v.abs()));
    if peak > 0.0 { 1.0 / peak } else { 1.0 }
}

/// Builds the frames of the built-in tables, with their levels. Memory is
/// allocated in [`BuiltinBuilder::new`] only, and each frame is built on its
/// own, so a caller can stop between two frames.
#[derive(Debug, Clone)]
pub struct BuiltinBuilder {
    /// `sin(2πk/L)` for each level length `L`, from 128 up, each from its own angle.
    sines: Box<[Box<[f64]>]>,
    /// The harmonics of the frame being built that are not 0: each with its sine
    /// and cosine weights, in rising order.
    terms: Box<[(usize, f64, f64)]>,
    /// One level, before it is scaled.
    level: Box<[f64]>,
}

impl Default for BuiltinBuilder {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl BuiltinBuilder {
    /// A builder, with its sine tables.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        let longest = SHORTEST << (LENGTHS - 1);
        Self {
            sines: (0..LENGTHS)
                .map(|i| {
                    let length = SHORTEST << i;
                    (0..length).map(|k| (TAU * k as f64 / length as f64).sin()).collect()
                })
                .collect(),
            terms: vec![(0, 0.0, 0.0); HIGHEST].into_boxed_slice(),
            level: vec![0.0; longest].into_boxed_slice(),
        }
    }

    /// Writes frame `j` of `table`, levels 0 to 18, into `out`, which holds
    /// [`ALL_SAMPLES`]. `j` is below the table's frame count.
    #[inline]
    pub fn build(&mut self, table: Builtin, j: usize, out: &mut [f32]) {
        debug_assert!(j < table.frames(), "a frame of the table");
        debug_assert_eq!(out.len(), ALL_SAMPLES, "room for one frame's levels");
        let count = self.find_terms(table, j);
        // Level 0 first: its peak sets the scale of every level.
        let mut scale = 1.0;
        let mut start = 0;
        for (index, level) in LEVELS.iter().enumerate() {
            self.sum(level.length, level.top.min(HIGHEST), count);
            let samples = &self.level[..level.length];
            if index == 0 {
                scale = peak_scale(samples);
            }
            let end = (start + level.length).min(out.len());
            for (sample, &value) in out[start.min(end)..end].iter_mut().zip(samples) {
                *sample = (value * scale) as f32;
            }
            start = end;
        }
    }

    /// Writes frame `j` of `table` at level 0 only, its whole shape, into
    /// `out`, which holds [`FRAME`]: the same samples [`Self::build`] puts
    /// first, for a picture of the frame, which needs no other level.
    #[inline]
    pub fn build_shape(&mut self, table: Builtin, j: usize, out: &mut [f32]) {
        debug_assert!(j < table.frames(), "a frame of the table");
        debug_assert_eq!(out.len(), FRAME, "room for one frame");
        let count = self.find_terms(table, j);
        self.sum(FRAME, HIGHEST, count);
        let samples = &self.level[..FRAME];
        let scale = peak_scale(samples);
        for (sample, &value) in out.iter_mut().zip(samples) {
            *sample = (value * scale) as f32;
        }
    }

    /// Puts the harmonics of frame `j` of `table` that are not 0 in
    /// `terms`, and says how many there are.
    fn find_terms(&mut self, table: Builtin, j: usize) -> usize {
        let mut count = 0;
        for h in 1..=HIGHEST {
            let (sine, cosine) = weights(table, j, h);
            if sine != 0.0 || cosine != 0.0 {
                self.terms[count] = (h, sine, cosine);
                count += 1;
            }
        }
        count
    }

    /// Fills the first `length` values of `level` with the sum of the first
    /// `count` terms up to harmonic `top`.
    fn sum(&mut self, length: usize, top: usize, count: usize) {
        let index = (length / SHORTEST).trailing_zeros() as usize;
        let Some(sines) = self.sines.get(index) else {
            return;
        };
        let mask = length - 1;
        let quarter = length / 4;
        let terms = &self.terms[..count];
        for (n, value) in self.level[..length].iter_mut().enumerate() {
            let mut sum = 0.0;
            for &(h, sine, cosine) in terms.iter().take_while(|term| term.0 <= top) {
                let at = h * n;
                sum += sine * sines[at & mask] + cosine * sines[(at + quarter) & mask];
            }
            *value = sum;
        }
    }
}

#[cfg(test)]
mod tests;
