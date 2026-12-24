//! What every struck and plucked solid shares: modes that ring, and a mallet
//! that touches them for a moment.
//!
//! **Modes.** A solid rings as a sum of decaying sines (modal synthesis: J. M.
//! Adrien, "The missing link: modal synthesis", in *Representations of Musical
//! Signals*, 1991; N. H. Fletcher and T. D. Rossing, *The Physics of Musical
//! Instruments*, 2nd ed., 1998). Each mode here is a point that turns round a
//! circle and shrinks: a complex one-pole filter.
//!
//! **Why it stands next to [`modal::Bank`](crate::modal::Bank).** The bank uses
//! the two-pole form, which is cheaper for each mode, with ratios and decays
//! worked out from a few settings. This one keeps its level when the pitch
//! moves while it rings, which a drum needs, stays in tune in 32 bits at low
//! notes and high sample rates, and takes each mode's pitch, decay, and level
//! from a table.
//!
//! **Mallet.** A mallet pushes for a short time, shorter when it is hard and
//! when it is fast. A long push wakes only the low modes.
//!
//! ```
//! use kudelma_dsp::ring::{Mallet, Ring};
//!
//! let mut ring: Ring<2> = Ring::new(48_000.0);
//! ring.set(0, 220.0, 1.0, 0.5);
//! ring.set(1, 880.0, 0.3, 0.2);
//! let mut mallet = Mallet::new();
//! mallet.strike(0.001, 1.0, 48_000.0);
//! let (push, keep) = mallet.tick();
//! let sample = ring.tick(push, keep);
//! assert!(sample.is_finite());
//! ```

use core::f32::consts::{PI, TAU};

/// `ln(1000)`: a mode that falls 60 dB in `T` seconds has the rate `LN_1000 / T`.
pub const LN_1000: f32 = 6.907_755_3;

/// A mode at or above this share of the sample rate is silent.
const HIGHEST_SHARE: f32 = 0.45;

/// The turn of one sample of a mode at `hz` that falls by 60 dB in `decay`
/// seconds, shrunk by that decay: its cosine and its sine. `None` for a mode
/// too high for `rate` to carry.
#[inline]
#[must_use]
pub fn turn(hz: f32, decay: f32, rate: f32) -> Option<(f32, f32)> {
    if hz >= HIGHEST_SHARE * rate {
        return None;
    }
    let shrink = (-LN_1000 / (decay.max(0.001) * rate)).exp();
    let (sin, cos) = (TAU * hz / rate).sin_cos();
    Some((shrink * cos, shrink * sin))
}

/// `N` decaying sines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring<const N: usize> {
    re: [f32; N],
    im: [f32; N],
    /// The turn of one sample, shrunk by the mode's decay.
    cos: [f32; N],
    sin: [f32; N],
    /// How much of a push each mode takes: where the solid is struck decides.
    takes: [f32; N],
    /// How loud each mode is heard.
    gain: [f32; N],
    rate: f32,
    /// One bit for each block of [`LANES`] modes of the wide ring, set when
    /// every mode in it stands at exactly 0, so [`tick_wide`](Self::tick_wide)
    /// can skip it until the next push. Only [`rest_wide`](Self::rest_wide)
    /// sets a bit, and the first 64 blocks have one.
    asleep: u64,
}

/// How many modes the wide ring adds side by side.
const LANES: usize = 16;

impl<const N: usize> Ring<N> {
    /// Silent modes.
    #[inline]
    #[must_use]
    pub fn new(rate: f32) -> Self {
        let zero = [0.0; N];
        Self {
            re: zero,
            im: zero,
            cos: zero,
            sin: zero,
            takes: [1.0; N],
            gain: zero,
            rate,
            asleep: 0,
        }
    }

    /// Tunes mode `k` to `hz`, falling by 60 dB in `decay` seconds, at `gain`:
    /// the height it rings at after a push that adds up to 1.
    #[inline]
    pub fn set(&mut self, k: usize, hz: f32, decay: f32, gain: f32) {
        let Some((cos, sin)) = turn(hz, decay, self.rate) else {
            self.silence(k);
            return;
        };
        self.cos[k] = cos;
        self.sin[k] = sin;
        self.gain[k] = gain;
    }

    /// Turns mode `k` off.
    #[inline]
    pub fn silence(&mut self, k: usize) {
        self.cos[k] = 0.0;
        self.sin[k] = 0.0;
        self.gain[k] = 0.0;
        self.re[k] = 0.0;
        self.im[k] = 0.0;
    }

    /// Lets mode `k` take `share` of every push from now on. What rings already
    /// goes on.
    #[inline]
    pub fn take(&mut self, k: usize, share: f32) {
        self.takes[k] = share;
    }

    /// The gain of mode `k`.
    #[inline]
    #[must_use]
    pub fn gain(&self, k: usize) -> f32 {
        self.gain[k]
    }

    /// How high mode `k` rings now.
    #[inline]
    #[must_use]
    pub fn height(&self, k: usize) -> f32 {
        self.re[k].hypot(self.im[k]) * self.gain[k].abs()
    }

    /// Plays mode `k` at `gain` from now on.
    #[inline]
    pub fn louder(&mut self, k: usize, gain: f32) {
        self.gain[k] = gain;
    }

    /// Stops every mode.
    #[inline]
    pub fn stop(&mut self) {
        self.re = [0.0; N];
        self.im = [0.0; N];
    }

    /// Adds `push` to mode `k` alone, at once.
    #[inline]
    pub fn hit(&mut self, k: usize, push: f32) {
        self.re[k] += push;
        if k / LANES < 64 {
            self.asleep &= !(1 << (k / LANES));
        }
    }

    /// Length of the smallest prefix containing every moving mode.
    /// With no further push, the rest stay exactly at zero.
    #[inline]
    #[must_use]
    pub(crate) fn active_len(&self) -> usize {
        (0..N)
            .rfind(|&k| self.re[k] != 0.0 || self.im[k] != 0.0)
            .map_or(0, |k| k + 1)
    }

    /// Whether no mode rings at all.
    #[inline]
    #[must_use]
    pub fn is_still(&self) -> bool {
        self.re.iter().chain(&self.im).all(|&part| part == 0.0)
    }

    /// Ends modes too weak to hear, so none runs on numbers too small for the
    /// processor to handle quickly.
    #[inline]
    pub fn rest(&mut self) {
        for k in 0..N {
            if self.re[k].abs() + self.im[k].abs() < 1e-9 {
                self.re[k] = 0.0;
                self.im[k] = 0.0;
            }
        }
    }

    /// [`rest`](Self::rest), for a ring played with
    /// [`tick_wide`](Self::tick_wide): it also marks each block of modes that
    /// all stand at exactly 0, which stays 0 until a push, so the wide ring
    /// skips it. Skipping adds no sound that turning would have added, so it
    /// changes no bit. A ring rested this way is played with `tick_wide`
    /// alone.
    #[inline]
    pub fn rest_wide(&mut self) {
        self.rest();
        let (re, _) = self.re.as_chunks::<LANES>();
        let (im, _) = self.im.as_chunks::<LANES>();
        for (c, (re, im)) in re.iter().zip(im).enumerate().take(64) {
            if re.iter().chain(im).all(|&part| part == 0.0) {
                self.asleep |= 1 << c;
            }
        }
    }

    /// The next sample. `push` drives every mode, and every mode keeps `keep`
    /// of its height: 1, or less while something touches the solid.
    #[inline]
    pub fn tick(&mut self, push: f32, keep: f32) -> f32 {
        self.tick_first::<N>(push, keep)
    }

    /// The next sample of the first `M` modes alone, so a ring with room for
    /// many costs no more than the modes it uses. The others stand still.
    #[inline]
    pub fn tick_first<const M: usize>(&mut self, push: f32, keep: f32) -> f32 {
        debug_assert_eq!(self.asleep, 0, "a ring rested for the wide ring is played wide");
        let mut out = [0.0; M];
        for k in 0..M.min(N) {
            let re = self.cos[k] * self.re[k] - self.sin[k] * self.im[k] + self.takes[k] * push;
            let im = self.sin[k] * self.re[k] + self.cos[k] * self.im[k];
            self.re[k] = re * keep;
            self.im[k] = im * keep;
            out[k] = im * self.gain[k];
        }
        out.iter().sum()
    }
}

impl<const N: usize> Ring<N> {
    /// The next sample, as [`tick`](Self::tick), for a ring of many modes. It
    /// adds the modes in sixteen running sums, so the processor can add them side
    /// by side. A single sum must wait for each add before the next, and with
    /// hundreds of modes that wait is most of the cost. The order of the adds
    /// differs from [`tick`](Self::tick), so the last bits of the sound can too.
    #[inline]
    pub fn tick_wide(&mut self, push: f32, keep: f32) -> f32 {
        // Nothing touches the solid most of the time, and a mode that keeps
        // all of its height needs no multiply for it. Times 1 changes no bit,
        // so both ways give the same sound. With no push, the push's term is
        // left out too: adding a push of 0 changes no bit either.
        // A ring with no block asleep, or one being pushed, which wakes them
        // all, needs no test for sleep in each block.
        match (keep == 1.0, push == 0.0, self.asleep != 0) {
            (true, true, true) => self.wide::<false, false, true>(push, keep),
            (true, true, false) => self.wide::<false, false, false>(push, keep),
            (true, false, _) => self.wide::<false, true, false>(push, keep),
            (false, true, true) => self.wide::<true, false, true>(push, keep),
            (false, true, false) => self.wide::<true, false, false>(push, keep),
            (false, false, _) => self.wide::<true, true, false>(push, keep),
        }
    }

    /// [`tick_wide`](Self::tick_wide), with the multiply by `keep` left out
    /// when `KEPT` is false, the push's term when `PUSHED` is false, and the
    /// blocks asleep skipped when `SLEEPY` is true.
    #[inline]
    fn wide<const KEPT: bool, const PUSHED: bool, const SLEEPY: bool>(&mut self, push: f32, keep: f32) -> f32 {
        let mut sums = [0.0; LANES];
        // A push wakes every block; with none, a sleeping block stays at 0.
        if PUSHED {
            self.asleep = 0;
        }
        let asleep = self.asleep;
        let whole = N / LANES * LANES;
        let (re, _) = self.re.as_chunks_mut::<LANES>();
        let (im, _) = self.im.as_chunks_mut::<LANES>();
        let (cos, _) = self.cos.as_chunks::<LANES>();
        let (sin, _) = self.sin.as_chunks::<LANES>();
        let (takes, _) = self.takes.as_chunks::<LANES>();
        let (gain, _) = self.gain.as_chunks::<LANES>();
        for c in 0..whole / LANES {
            if SLEEPY && c < 64 && asleep & (1 << c) != 0 {
                continue;
            }
            let (re, im) = (&mut re[c], &mut im[c]);
            let (cos, sin, takes, gain) = (&cos[c], &sin[c], &takes[c], &gain[c]);
            for j in 0..LANES {
                let (r, i) = (re[j], im[j]);
                let next = sin[j] * r + cos[j] * i;
                let turned = if PUSHED {
                    cos[j] * r - sin[j] * i + takes[j] * push
                } else {
                    cos[j] * r - sin[j] * i
                };
                (re[j], im[j]) = if KEPT {
                    (turned * keep, next * keep)
                } else {
                    (turned, next)
                };
                sums[j] += next * gain[j];
            }
        }
        for k in whole..N {
            let turned = self.cos[k] * self.re[k] - self.sin[k] * self.im[k];
            let re = if PUSHED { turned + self.takes[k] * push } else { turned };
            let im = self.sin[k] * self.re[k] + self.cos[k] * self.im[k];
            (self.re[k], self.im[k]) = if KEPT { (re * keep, im * keep) } else { (re, im) };
            sums[0] += im * self.gain[k];
        }
        sums.iter().sum()
    }

    /// Sets mode `k`'s turn in each sample, as [`turn`] gives it, and leaves
    /// its pitch's gain and its motion as they are. A caller that changes only
    /// how fast a mode dies can work the turn out more cheaply than
    /// [`set`](Self::set) does.
    #[inline]
    pub fn set_turn(&mut self, k: usize, (cos, sin): (f32, f32)) {
        self.cos[k] = cos;
        self.sin[k] = sin;
    }
}

/// How much of a mode at `hz` a push of `seconds` wakes, from 0 to 1: the
/// spectrum of the push of [`Mallet`].
#[inline]
#[must_use]
pub fn wakes(hz: f32, seconds: f32) -> f32 {
    let turns = hz * seconds;
    if turns < 1e-3 {
        return 1.0;
    }
    if (turns - 1.0).abs() < 1e-3 {
        return 0.5;
    }
    let x = PI * turns;
    (x.sin() / x / (1.0 - turns * turns)).abs()
}

/// One touch of a mallet, a finger, or a stick: a push that rises and falls as
/// a raised cosine and adds up to the strength of the blow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mallet {
    /// Samples since it touched.
    age: f32,
    /// Samples it touches for.
    touch: f32,
    strength: f32,
    /// What the modes keep in each sample of the touch.
    keep: f32,
}

/// The shortest touch, in seconds: 4.4 samples at 44.1 kHz, as fewer could not
/// hold the shape. It is about what a steel ball on steel gives.
const SHORTEST: f32 = 0.0001;

/// What a mode keeps of its height after a mallet has touched it: the mallet
/// rests on the moving bar and takes some of its sound, so fast strokes do not
/// add up without end. Chosen so that a roll is no more than twice as loud as
/// one stroke.
const LEFT: f32 = 0.5;

impl Default for Mallet {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Mallet {
    /// A mallet in the air.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self {
            age: 1.0,
            touch: 0.0,
            strength: 0.0,
            keep: 1.0,
        }
    }

    /// Strikes for `seconds` with `strength`.
    #[inline]
    pub fn strike(&mut self, seconds: f32, strength: f32, rate: f32) {
        self.touch = seconds.max(SHORTEST) * rate;
        // Half a sample in, so the shape is the same at any rate.
        self.age = 0.5;
        self.strength = strength;
        self.keep = LEFT.powf(1.0 / self.touch);
    }

    /// The push and what the modes keep, in the next sample.
    #[inline]
    pub fn tick(&mut self) -> (f32, f32) {
        if self.age >= self.touch {
            return (0.0, 1.0);
        }
        let push = (1.0 - (TAU * self.age / self.touch).cos()) / self.touch;
        self.age += 1.0;
        (push * self.strength, self.keep)
    }
}

/// How much louder the ear hears a tone at `hz` than one at 500 Hz: the shape
/// of the K-weighting of ITU-R BS.1770 as two first-order curves, within 1 dB.
#[inline]
#[must_use]
pub fn heard(hz: f32) -> f32 {
    let low = hz / (hz * hz + 60.0 * 60.0).sqrt();
    let high = ((1.0 + (hz / 1050.0).powi(2)) / (1.0 + (hz / 1660.0).powi(2))).sqrt();
    low * high
}

#[cfg(test)]
mod tests;
