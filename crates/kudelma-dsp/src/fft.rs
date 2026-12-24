//! The discrete Fourier transform: a radix-2 FFT for lengths that are powers of
//! two, and a direct transform of the first bins of a frame of any length.
//!
//! Both work in `f64`, with a fixed order of operations and no dispatch on CPU
//! features. The sines come from [`crate::exact`], so the same input gives the
//! same bits on every machine. The wavetable levels are built with them
//! (`docs/design/wavetables.md`, rule 9).
//!
//! Sign and scale: the forward transform is `X[k] = Σ x[n] e^(-2πikn/N)`, and the
//! inverse is `x[n] = Σ X[k] e^(2πikn/N)`, with no `1/N`. A caller that wants
//! `x` back divides by `N`.
//!
//! Background: J. W. Cooley and J. W. Tukey, "An Algorithm for the Machine
//! Calculation of Complex Fourier Series", *Mathematics of Computation* 19(90),
//! 1965 (the radix-2 split). The direct transform is the DFT's definition. See
//! `docs/learn/reading-a-spectrum.md`.
//!
//! ```
//! use kudelma_dsp::fft::{Complex, Fft};
//!
//! let fft = Fft::new(8);
//! let mut data = [Complex::default(); 8];
//! data[1] = Complex::new(1.0, 0.0);
//! fft.forward(&mut data);
//! // An impulse at sample 1 has a magnitude of 1 at every bin.
//! assert!(data.iter().all(|bin| (bin.re.hypot(bin.im) - 1.0).abs() < 1e-12));
//! ```

use crate::exact;
use std::f64::consts::TAU;

/// A complex number in `f64`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Complex {
    /// The real part.
    pub re: f64,
    /// The imaginary part.
    pub im: f64,
}

impl Complex {
    /// The number `re + i·im`.
    #[inline]
    #[must_use]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    /// The product of `self` and `other`.
    #[inline]
    #[must_use]
    pub fn times(self, other: Self) -> Self {
        Self::new(
            self.re * other.re - self.im * other.im,
            self.re * other.im + self.im * other.re,
        )
    }

    /// The complex conjugate, `re - i·im`.
    #[inline]
    #[must_use]
    pub fn conjugate(self) -> Self {
        Self::new(self.re, -self.im)
    }
}

/// `e^(-2πik/n)` for `k` from 0 to `count - 1`, each from its own angle, so no
/// rounding builds up along the table.
fn twiddles(n: usize, count: usize) -> Box<[Complex]> {
    (0..count)
        .map(|k| {
            let (sin, cos) = exact::sin_cos(-TAU * k as f64 / n as f64);
            Complex::new(cos, sin)
        })
        .collect()
}

/// A radix-2 FFT of one length. Memory is allocated in [`Fft::new`] only, and
/// the transforms work in place.
#[derive(Debug, Clone)]
pub struct Fft {
    /// `e^(-2πik/N)` for `k` below `N / 2`.
    twiddles: Box<[Complex]>,
    /// The length, `N`.
    len: usize,
}

impl Fft {
    /// An FFT of `len` points. `len` must be a power of two.
    #[inline]
    #[must_use]
    pub fn new(len: usize) -> Self {
        debug_assert!(len.is_power_of_two(), "an FFT length is a power of two");
        Self {
            twiddles: twiddles(len, len / 2),
            len,
        }
    }

    /// The number of points.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the FFT has no points. Never true, as a power of two is at least 1.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Replaces `data` by its transform, `X[k] = Σ x[n] e^(-2πikn/N)`. `data`
    /// holds exactly [`Fft::len`] points.
    #[inline]
    pub fn forward(&self, data: &mut [Complex]) {
        self.transform(data, false);
    }

    /// Replaces `data` by its inverse transform, `x[n] = Σ X[k] e^(2πikn/N)`,
    /// with no `1/N`. `data` holds exactly [`Fft::len`] points.
    #[inline]
    pub fn inverse(&self, data: &mut [Complex]) {
        self.transform(data, true);
    }

    /// Decimation in time: the input in bit-reversed order, then butterflies of
    /// length 2, 4, and so on up to `N`, each loop in index order.
    fn transform(&self, data: &mut [Complex], inverse: bool) {
        debug_assert_eq!(data.len(), self.len, "the data holds one point for each of the FFT's");
        let n = data.len().min(self.len);
        let data = &mut data[..n];
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                data.swap(i, j);
            }
        }
        let mut half = 1;
        while half < n {
            let stride = n / (2 * half);
            for start in (0..n).step_by(2 * half) {
                for k in 0..half {
                    let twiddle = self.twiddles[k * stride];
                    let twiddle = if inverse { twiddle.conjugate() } else { twiddle };
                    let (a, b) = (start + k, start + k + half);
                    let odd = data[b].times(twiddle);
                    let even = data[a];
                    data[a] = Complex::new(even.re + odd.re, even.im + odd.im);
                    data[b] = Complex::new(even.re - odd.re, even.im - odd.im);
                }
            }
            half *= 2;
        }
    }
}

/// The first bins of the transform of a real frame of any length, computed
/// directly from the definition. Memory is allocated in [`Dft::new`] only.
///
/// It costs one multiply-add of a complex number per sample and bin: about
/// 1,024 × `N` for the 1,024 bins of a wavetable frame. Each twiddle is read at
/// the reduced index `k·n mod N` from one table, so a twiddle is as exact at
/// sample 65,535 as at sample 1.
#[derive(Debug, Clone)]
pub struct Dft {
    /// `e^(-2πik/N)` for `k` below `N`.
    twiddles: Box<[Complex]>,
}

impl Dft {
    /// A transform of frames of `len` samples. `len` must be at least 1.
    #[inline]
    #[must_use]
    pub fn new(len: usize) -> Self {
        debug_assert!(len > 0, "a frame has at least one sample");
        Self {
            twiddles: twiddles(len, len),
        }
    }

    /// The frame length, `N`.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.twiddles.len()
    }

    /// Whether the frame length is 0. Never true for a transform from [`Dft::new`].
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.twiddles.is_empty()
    }

    /// Writes bins 0 to `bins.len() - 1` of the transform of `frame`,
    /// `X[k] = Σ x[n] e^(-2πikn/N)`, summed in the order of `n`. `frame` holds
    /// exactly [`Dft::len`] samples.
    #[inline]
    pub fn kept_bins(&self, frame: &[f32], bins: &mut [Complex]) {
        let n = self.twiddles.len();
        debug_assert_eq!(frame.len(), n, "the frame holds one sample for each of the transform's");
        for (k, bin) in bins.iter_mut().enumerate() {
            let step = k % n.max(1);
            let mut index = 0;
            let mut sum = Complex::default();
            for &sample in frame.iter().take(n) {
                let twiddle = self.twiddles[index];
                let x = f64::from(sample);
                sum = Complex::new(sum.re + x * twiddle.re, sum.im + x * twiddle.im);
                index += step;
                if index >= n {
                    index -= n;
                }
            }
            *bin = sum;
        }
    }
}

#[cfg(test)]
mod tests;
