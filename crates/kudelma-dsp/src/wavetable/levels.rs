//! The levels of a frame: copies with fewer harmonics, each with its top
//! harmonic and its length (`docs/design/wavetables.md`, rules 4 to 8).
//!
//! The levels of one frame lie one after another in one slice, level 0 first.
//! A frame of [`FRAME`] samples is its own level 0, so its slice holds levels 1
//! to 18 only, and the reader takes level 0 from the stored frame. Any other
//! frame is resized, and its slice holds levels 0 to 18.
//!
//! Resizing keeps harmonics 0 to 1,023 of the frame. When its length is even,
//! its Nyquist bin is left out first, as J. O. Smith's definition of zero
//! padding requires (*Mathematics of the Discrete Fourier Transform*, 2nd ed.,
//! 2007, "Zero Padding" and "Periodic Interpolation (Spectral Zero Padding)").
//! Each level keeps every harmonic up to its top whole, and nothing above it,
//! the mean included.
//!
//! ```
//! use kudelma_dsp::wavetable::levels::{self, LevelBuilder};
//!
//! let frame: Vec<f32> = (0..600).map(|n| if n < 300 { 1.0 } else { -1.0 }).collect();
//! let mut builder = LevelBuilder::new(600);
//! let mut out = vec![0.0; builder.samples()];
//! builder.build(&frame, &mut out);
//! // The top level is a sine: one harmonic, no mean.
//! let top = &out[levels::offset(18, true)..];
//! assert_eq!(top.len(), 128);
//! assert!(top.iter().sum::<f32>().abs() < 1e-4);
//! ```

use crate::fft::{Complex, Dft, Fft};

/// The length of level 0, and of a frame that needs no resizing.
pub const FRAME: usize = 2_048;
/// The highest harmonic any level keeps: the last below level 0's Nyquist bin.
pub const HIGHEST: usize = FRAME / 2 - 1;

/// One level of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    /// The highest harmonic it keeps. Level 0's top, 1,024, is its Nyquist
    /// bin. The builders leave that bin empty in every level they make, so a
    /// level they make keeps up to [`HIGHEST`]. A stored frame of 2,048, which
    /// is its own level 0, can hold it.
    pub top: usize,
    /// Its samples: 16 for each cycle of its top harmonic, as a power of two
    /// from 128 to 4,096, and at most 2,048 for a top above 256.
    pub length: usize,
}

/// The levels, from the most harmonics to a sine. The tops are half an octave
/// apart, rounded down, as far as 8.
pub const LEVELS: [Level; 19] = [
    level(1_024, 2_048),
    level(724, 2_048),
    level(512, 2_048),
    level(362, 2_048),
    level(256, 4_096),
    level(181, 4_096),
    level(128, 2_048),
    level(90, 2_048),
    level(64, 1_024),
    level(45, 1_024),
    level(32, 512),
    level(22, 512),
    level(16, 256),
    level(11, 256),
    level(8, 128),
    level(5, 128),
    level(4, 128),
    level(2, 128),
    level(1, 128),
];

/// A level with its top harmonic and its length.
const fn level(top: usize, length: usize) -> Level {
    Level { top, length }
}

/// The samples of levels 0 to 18 of one frame: 12.06 frames of 2,048.
pub const ALL_SAMPLES: usize = total(0);
/// The samples of levels 1 to 18 of one frame: 11.06 frames of 2,048.
pub const UPPER_SAMPLES: usize = total(1);

const _: () = assert!(ALL_SAMPLES == 24_704 && UPPER_SAMPLES == 22_656);

/// The samples of the levels from `first` up.
const fn total(first: usize) -> usize {
    let mut sum = 0;
    let mut level = first;
    while level < LEVELS.len() {
        sum += LEVELS[level].length;
        level += 1;
    }
    sum
}

/// Where `level` starts in the slice of one frame. `with_level_0` says whether
/// the slice holds level 0: for a frame of any length but [`FRAME`].
#[inline]
#[must_use]
pub const fn offset(level: usize, with_level_0: bool) -> usize {
    let first = if with_level_0 { 0 } else { 1 };
    let mut sum = 0;
    let mut below = first;
    while below < level {
        sum += LEVELS[below].length;
        below += 1;
    }
    sum
}

/// The samples of one frame's levels, for a frame of `frame_length` samples.
#[inline]
#[must_use]
pub const fn frame_samples(frame_length: usize) -> usize {
    if frame_length == FRAME {
        UPPER_SAMPLES
    } else {
        ALL_SAMPLES
    }
}

/// The highest harmonic a frame of `frame_length` samples holds and keeps: below
/// its own Nyquist bin, and at most [`HIGHEST`].
#[inline]
#[must_use]
pub const fn kept_harmonics(frame_length: usize) -> usize {
    let below_nyquist = frame_length.saturating_sub(1) / 2;
    if below_nyquist < HIGHEST {
        below_nyquist
    } else {
        HIGHEST
    }
}

/// How a frame's harmonics are found.
#[derive(Debug, Clone)]
enum Analysis {
    /// An FFT, for a length that is a power of two.
    Fast(Fft),
    /// The first bins directly, for any other length.
    Direct(Dft),
}

/// The shortest level, whose FFT or sine table is the first in a builder's list.
pub(super) const SHORTEST: usize = shortest();
/// The level lengths, from [`SHORTEST`] up by powers of two to 4,096: one FFT
/// or sine table each.
pub(super) const LENGTHS: usize = (longest() / SHORTEST).trailing_zeros() as usize + 1;

const _: () = assert!(SHORTEST == 128 && LENGTHS == 6);

/// The length of the shortest level.
const fn shortest() -> usize {
    let mut least = usize::MAX;
    let mut level = 0;
    while level < LEVELS.len() {
        if LEVELS[level].length < least {
            least = LEVELS[level].length;
        }
        level += 1;
    }
    least
}

/// The length of the longest level.
const fn longest() -> usize {
    let mut most = 0;
    let mut level = 0;
    while level < LEVELS.len() {
        if LEVELS[level].length > most {
            most = LEVELS[level].length;
        }
        level += 1;
    }
    most
}

/// Builds the levels of frames of one length. Memory is allocated in
/// [`LevelBuilder::new`] only. Each frame is built on its own, so a caller can
/// stop between two frames.
#[derive(Debug, Clone)]
pub struct LevelBuilder {
    /// The frame length.
    frame_length: usize,
    /// Finds the frame's harmonics.
    analysis: Analysis,
    /// One FFT for each level length, from 128 up.
    synthesis: Box<[Fft]>,
    /// Room for the frame's points, or a level's.
    points: Box<[Complex]>,
    /// The frame's harmonics 0 to 1,023, each divided by the frame length.
    harmonics: Box<[Complex]>,
}

impl LevelBuilder {
    /// A builder for frames of `frame_length` samples, from 2 to 65,536.
    #[inline]
    #[must_use]
    pub fn new(frame_length: usize) -> Self {
        debug_assert!((2..=65_536).contains(&frame_length), "a frame has 2 to 65,536 samples");
        let is_fast = frame_length.is_power_of_two();
        let analysis = if is_fast {
            Analysis::Fast(Fft::new(frame_length))
        } else {
            Analysis::Direct(Dft::new(frame_length))
        };
        let longest = SHORTEST << (LENGTHS - 1);
        let room = if is_fast { frame_length.max(longest) } else { longest };
        Self {
            frame_length,
            analysis,
            synthesis: (0..LENGTHS).map(|i| Fft::new(SHORTEST << i)).collect(),
            points: vec![Complex::default(); room].into_boxed_slice(),
            harmonics: vec![Complex::default(); HIGHEST + 1].into_boxed_slice(),
        }
    }

    /// The length of the frames it builds.
    #[inline]
    #[must_use]
    pub fn frame_length(&self) -> usize {
        self.frame_length
    }

    /// The samples of one frame's levels: [`frame_samples`] of its length.
    #[inline]
    #[must_use]
    pub fn samples(&self) -> usize {
        frame_samples(self.frame_length)
    }

    /// Writes the levels of `frame`, which holds [`LevelBuilder::frame_length`]
    /// samples, into `out`, which holds [`LevelBuilder::samples`]. For a frame
    /// of [`FRAME`] samples, `out` gets levels 1 to 18 and the frame is level
    /// 0. For any other length, it gets levels 0 to 18.
    #[inline]
    pub fn build(&mut self, frame: &[f32], out: &mut [f32]) {
        debug_assert_eq!(frame.len(), self.frame_length, "one frame");
        debug_assert_eq!(out.len(), self.samples(), "room for one frame's levels");
        self.analyse(frame);
        let first = usize::from(self.frame_length == FRAME);
        let mut start = 0;
        for level in &LEVELS[first..] {
            let end = (start + level.length).min(out.len());
            self.synthesise(level, &mut out[start.min(end)..end]);
            start = end;
        }
    }

    /// Fills `harmonics` with the frame's harmonics 0 to 1,023, each divided by
    /// the frame length, and with 0 past what the frame holds.
    fn analyse(&mut self, frame: &[f32]) {
        let n = self.frame_length;
        let kept = kept_harmonics(n);
        let scale = 1.0 / n as f64;
        match &self.analysis {
            Analysis::Fast(fft) => {
                let points = &mut self.points[..n];
                for (point, &sample) in points.iter_mut().zip(frame) {
                    *point = Complex::new(f64::from(sample), 0.0);
                }
                fft.forward(points);
                for (harmonic, point) in self.harmonics.iter_mut().zip(points.iter()).take(kept + 1) {
                    *harmonic = *point;
                }
            }
            Analysis::Direct(dft) => dft.kept_bins(frame, &mut self.harmonics[..=kept]),
        }
        for (h, harmonic) in self.harmonics.iter_mut().enumerate() {
            *harmonic = if h <= kept {
                Complex::new(harmonic.re * scale, harmonic.im * scale)
            } else {
                Complex::default()
            };
        }
    }

    /// Writes one level into `out`: the harmonics up to its top, and their
    /// mirror images, through the inverse FFT of its length.
    fn synthesise(&mut self, level: &Level, out: &mut [f32]) {
        let length = level.length;
        let index = (length / SHORTEST).trailing_zeros() as usize;
        let Some(fft) = self.synthesis.get(index) else {
            return;
        };
        let points = &mut self.points[..length];
        points.fill(Complex::default());
        points[0] = self.harmonics[0];
        let top = level.top.min(HIGHEST);
        for (h, &harmonic) in self.harmonics.iter().enumerate().take(top + 1).skip(1) {
            points[h] = harmonic;
            points[length - h] = harmonic.conjugate();
        }
        fft.inverse(points);
        for (sample, point) in out.iter_mut().zip(points.iter()) {
            *sample = point.re as f32;
        }
    }
}

#[cfg(test)]
mod tests;
