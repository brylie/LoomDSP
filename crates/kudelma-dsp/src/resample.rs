//! Changing the sample rate of audio that is already in memory, such as a
//! loaded file.
//!
//! The audio is read as a continuous signal through a low-pass filter: a sinc
//! under a Kaiser window, held in one table and interpolated between entries.
//! Any two rates work, because the filter can be read at any point. When the
//! rate goes down, the filter is stretched, so it also takes out what the new
//! rate cannot hold.
//!
//! The result has no delay: frame 0 of the output is frame 0 of the input. The
//! pass band reaches 90% of the lower rate's Nyquist frequency, and everything
//! past that Nyquist frequency is 100 dB down.
//!
//! Background: J. O. Smith and P. Gossett, "A Flexible Sampling-Rate Conversion
//! Method", ICASSP 1984 (one interpolated table, stretched for a lower rate).
//! The window and its parameter: J. F. Kaiser, "Nonrecursive Digital Filter
//! Design Using the I0-sinh Window Function", ISCAS 1974. See
//! `docs/learn/audio-in-patches.md`.
//!
//! ```
//! use kudelma_dsp::resample::Resampler;
//!
//! let resampler = Resampler::new(48_000.0, 44_100.0);
//! let input = vec![0.5; 480];
//! let mut output = vec![0.0; resampler.output_frames(input.len())];
//! resampler.process(&input, 0, &mut output);
//! assert_eq!(output.len(), 441);
//! assert!((output[220] - 0.5).abs() < 1e-4);
//! ```

/// Zero crossings of the sinc on each side.
///
/// Kaiser's formula for the length is `(A - 7.95) / (2.285 * width)` steps, for
/// [`ATTENUATION`] `A` and a transition band of `width` radians per sample.
/// Here that is `92.05 / (2.285 * 0.1 * π)`, or 128.2, so 64.1 on each side.
const CROSSINGS: usize = 64;
/// Table entries from one zero crossing to the next. Straight lines between
/// them are off by at most 116 dB below full scale.
///
/// A straight line between points `h` apart is off by at most `h² / 8` times
/// the largest second derivative. For the sinc alone that derivative is
/// `0.95 * (0.95 * π)² / 3`, so with `h = 1 / 512` the error is 1.3e-6, or
/// -117.4 dB. The bound above leaves room for the window.
const PER_CROSSING: usize = 512;
/// The middle of the transition band, as a share of the lower rate's Nyquist
/// frequency. The band is 10% wide, so it ends at Nyquist.
const CUTOFF: f64 = 0.95;
/// Stop band attenuation in decibels, which sets the window: Kaiser's formula
/// for its parameter beta above 50 dB is `0.1102 * (A - 8.7)`, here 10.06.
const ATTENUATION: f64 = 100.0;

/// Converts audio from one sample rate to another. It holds no signal, so one
/// resampler can convert any number of channels. Memory is allocated in
/// [`Resampler::new`] only.
#[derive(Debug, Clone)]
pub struct Resampler {
    /// Input frames per output frame.
    step: f64,
    /// How far the filter is stretched: 1, or the rate ratio when it is lower.
    scale: f64,
    /// One side of the filter, each entry with the step to the next.
    table: Box<[(f32, f32)]>,
}

impl Resampler {
    /// A resampler from `from_hz` to `to_hz`. Both must be finite and above 0.
    #[inline]
    pub fn new(from_hz: f64, to_hz: f64) -> Self {
        debug_assert!(from_hz.is_finite() && from_hz > 0.0);
        debug_assert!(to_hz.is_finite() && to_hz > 0.0);
        let entries = CROSSINGS * PER_CROSSING;
        let beta = 0.1102 * (ATTENUATION - 8.7);
        let at = |index: usize| {
            let x = index as f64 / PER_CROSSING as f64;
            let edge = index as f64 / entries as f64;
            let window = bessel_i0(beta * (1.0 - edge * edge).max(0.0).sqrt()) / bessel_i0(beta);
            CUTOFF * sinc(CUTOFF * x) * window
        };
        // Past the last entry the filter is zero, which it nearly is there.
        let value = |index: usize| if index < entries { at(index) } else { 0.0 };
        Self {
            step: from_hz / to_hz,
            scale: (to_hz / from_hz).min(1.0),
            table: (0..=entries)
                .map(|index| (value(index) as f32, (value(index + 1) - value(index)) as f32))
                .collect(),
        }
    }

    /// How many frames `input_frames` become: the same length in seconds, to
    /// the nearest frame.
    #[inline]
    pub fn output_frames(&self, input_frames: usize) -> usize {
        Self::output_frames_at(self.step, 1.0, input_frames)
    }

    /// What [`Resampler::output_frames`] gives from `from_hz` to `to_hz`, without
    /// the work to make a resampler.
    #[inline]
    pub fn output_frames_at(from_hz: f64, to_hz: f64, input_frames: usize) -> usize {
        (input_frames as f64 / (from_hz / to_hz)).round() as usize
    }

    /// Writes the output frames from `first` on into `output`. The whole of one
    /// channel is in `input`, and it is silent before and after. Any split of
    /// the output into calls gives the same samples, so a caller can stop part
    /// way through a long file.
    ///
    /// `input` must be finite. Equal rates copy it exactly.
    #[inline]
    pub fn process(&self, input: &[f32], first: usize, output: &mut [f32]) {
        if self.step == 1.0 {
            for (k, out) in output.iter_mut().enumerate() {
                *out = input.get(first + k).copied().unwrap_or(0.0);
            }
            return;
        }
        for (k, out) in output.iter_mut().enumerate() {
            // From the frame number, not by adding up, so it cannot drift.
            *out = self.read(input, (first + k) as f64 * self.step);
        }
    }

    /// The filtered signal at `time`, in input frames.
    fn read(&self, input: &[f32], time: f64) -> f32 {
        let reach = CROSSINGS as f64 / self.scale;
        let last = input.len() as f64 - 1.0;
        let first = (time - reach).ceil().max(0.0);
        let end = (time + reach).floor().min(last);
        if end < first {
            return 0.0;
        }
        let to_table = self.scale * PER_CROSSING as f64;
        let mut sum = 0.0_f64;
        for (n, &x) in input[first as usize..=end as usize].iter().enumerate() {
            let at = (time - (first + n as f64)).abs() * to_table;
            let index = at as usize;
            if let Some(&(value, slope)) = self.table.get(index) {
                let weight = f64::from(value) + f64::from(slope) * (at - index as f64);
                sum += f64::from(x) * weight;
            }
        }
        (sum * self.scale) as f32
    }
}

/// `sin(πx) / πx`.
fn sinc(x: f64) -> f64 {
    let x = x * std::f64::consts::PI;
    if x == 0.0 { 1.0 } else { x.sin() / x }
}

/// The modified Bessel function of the first kind, order 0, by its power
/// series. It converges fast at the sizes a window needs.
fn bessel_i0(x: f64) -> f64 {
    let quarter = x * x / 4.0;
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-17 {
        term *= quarter / (k * k);
        sum += term;
        k += 1.0;
    }
    sum
}

#[cfg(test)]
mod tests;
