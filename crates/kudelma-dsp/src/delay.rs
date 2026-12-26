//! A delay line with a fractional read, and a Schroeder all-pass built on
//! it. The read is the 4-point Catmull-Rom cubic, or another
//! [`Interpolation`] through the `_with` calls.
//!
//! Background: E. Catmull and R. Rom, "A Class of Local Interpolating Splines",
//! in *Computer Aided Geometric Design*, 1974, pages 317 to 326.
//! M. R. Schroeder and B. F. Logan, "'Colorless' Artificial Reverberation", IRE
//! Transactions on Audio AU-9(6), 1961, pages 209 to 214.
//!
//! ```
//! use kudelma_dsp::delay::DelayLine;
//!
//! let mut line = DelayLine::new(0.01, 48_000.0);
//! line.tick(1.0, 2.0);
//! line.tick(0.0, 2.0);
//! // The first sample comes back two samples later.
//! assert_eq!(line.tick(0.0, 2.0), 1.0);
//! ```

/// How a delay reads between samples, the cheaper first. See
/// [`crate::interpolate`] for each reader and its theory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Interpolation {
    /// The 4-point Catmull-Rom cubic: what [`DelayLine::tick`],
    /// [`DelayLine::read`], and [`Allpass::tick`] use.
    #[default]
    CatmullRom,
    /// The 6-point, 5th-order Lagrange polynomial. It needs two samples
    /// newer than the read position, so below [`LAGRANGE6_LOWEST`] samples
    /// it reads Catmull-Rom, and over the next sample it blends from one to
    /// the other, so a sweep crosses smoothly.
    Lagrange6,
}

/// The shortest delay, in samples, that [`Interpolation::Lagrange6`] reads
/// with the Lagrange polynomial: the all-pass's, which reads before it
/// writes. The delay line uses the same, though it could read one sample
/// shorter, so the two lines read alike at every delay (delay.md, rule 9).
pub const LAGRANGE6_LOWEST: f64 = 3.0;

/// A circular buffer. Memory is allocated only in [`DelayLine::new`]. To take
/// another line's state on the audio thread, use [`DelayLine::copy_from`]:
/// `clone` and `clone_from` allocate.
///
/// It keeps count of the samples written since it was made or reset, and a
/// read of an older one gives 0. So [`DelayLine::reset`] takes the same short
/// time at every length, and is safe on the audio thread, where clearing a
/// long buffer would take longer than a block.
#[derive(Debug, Clone)]
pub struct DelayLine {
    samples: Box<[f32]>,
    write: usize,
    /// The samples written since the last reset, at most the buffer's
    /// length. What the slots older than these hold is never read.
    written: usize,
    max_samples: usize,
}

/// Two lines are equal when they read the same: what a slot not written
/// since the reset still holds does not count.
impl PartialEq for DelayLine {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.max_samples == other.max_samples
            && self.samples.len() == other.samples.len()
            && self.write == other.write
            && self.written == other.written
            && (1..=self.written).all(|age| self.at(age) == other.at(age))
    }
}

/// `length` zeros, each written here. An allocation of zeros alone may leave
/// its memory to be mapped at the first write, which would be on the audio
/// thread.
fn zeros(length: usize) -> Box<[f32]> {
    let mut samples = vec![0.0; length].into_boxed_slice();
    core::hint::black_box(&mut samples).fill(0.0);
    samples
}

impl DelayLine {
    /// Allocates a zeroed buffer for `max_seconds` at `sample_rate`, plus four
    /// guard samples for the 4-point cubic stencil.
    #[inline]
    pub fn new(max_seconds: f32, sample_rate: f32) -> Self {
        let max_samples = Self::samples_for(max_seconds, sample_rate);
        // Four extra frames so `k + 2` at `k == max_samples` stays in bounds
        // without overlapping the current write slot.
        Self {
            samples: zeros(max_samples + 4),
            write: 0,
            written: 0,
            max_samples,
        }
    }

    /// Allocates a zeroed buffer for delays up to `max_samples` (at least 2),
    /// plus the same four guard samples as [`DelayLine::new`]. For a caller
    /// that sizes a line in samples, such as a prime length.
    #[inline]
    pub fn with_samples(max_samples: usize) -> Self {
        let max_samples = max_samples.max(2);
        Self {
            samples: zeros(max_samples + 4),
            write: 0,
            written: 0,
            max_samples,
        }
    }

    /// Copies `other` into this buffer, with no allocation: only the samples
    /// written since its reset, so a copy of a line that has just started is
    /// short. False when the two have different lengths.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        let length = self.samples.len();
        if length != other.samples.len() {
            return false;
        }
        // The slots written last end at `write`, and may start before the
        // buffer's end and wrap.
        let recent = other.written.min(other.write);
        let start = other.write - recent;
        self.samples[start..other.write].copy_from_slice(&other.samples[start..other.write]);
        let wrapped = length - (other.written - recent);
        self.samples[wrapped..].copy_from_slice(&other.samples[wrapped..]);
        self.write = other.write;
        self.written = other.written;
        self.max_samples = other.max_samples;
        true
    }

    /// Forgets all buffered samples, so every read gives 0 until new ones
    /// are written, and resets the write index. It writes no sample, so it
    /// takes the same time at every length.
    #[inline]
    pub fn reset(&mut self) {
        self.write = 0;
        self.written = 0;
    }

    /// Clamps `raw_samples` to `[min_samples, max_samples]`, mapping `NaN` to
    /// `min_samples`. This guard stays here for any caller, because a delay
    /// out of range would read outside the buffer.
    #[inline]
    fn clamp_delay(&self, raw_samples: f64, min_samples: f64) -> f64 {
        Self::clamp_to(raw_samples, min_samples, self.max_samples)
    }

    /// Clamps `raw_samples` to `[min_samples, max_samples]`, mapping `NaN`
    /// to `min_samples`, with no buffer.
    #[inline]
    fn clamp_to(raw_samples: f64, min_samples: f64, max_samples: usize) -> f64 {
        if raw_samples.is_nan() {
            min_samples
        } else {
            raw_samples.clamp(min_samples, max_samples as f64)
        }
    }

    /// Sample `age` frames behind `self.write`. `age == 0` is the current
    /// write slot; `age == 1` is the sample written on the previous frame.
    /// A sample older than the last reset reads as 0.
    #[inline]
    fn at(&self, age: usize) -> f32 {
        if age > self.written { 0.0 } else { self.slot(age) }
    }

    /// What the slot `age` frames behind `self.write` holds. Only for an
    /// `age` of at most `self.written`: an older slot may hold sound from
    /// before the last reset.
    #[inline]
    fn slot(&self, age: usize) -> f32 {
        let index = if self.write >= age {
            self.write - age
        } else {
            self.samples.len() + self.write - age
        };
        self.samples[index]
    }

    /// The `N` samples at the ages `newest`, `newest + 1` and on. One test
    /// covers them all once the line has filled past them, which keeps the
    /// read of a filled line cheap.
    #[inline]
    fn stencil<const N: usize>(&self, newest: usize) -> [f32; N] {
        if newest + N - 1 <= self.written {
            core::array::from_fn(|i| self.slot(newest + i))
        } else {
            core::array::from_fn(|i| self.at(newest + i))
        }
    }

    /// 4-point Catmull-Rom (cubic Hermite) read at `delay_samples` behind
    /// `self.write`. Caller guarantees `1.0 <= delay_samples <= max_samples`.
    #[inline]
    fn read_catmull_rom(&self, delay_samples: f64) -> f32 {
        let k = delay_samples.floor() as usize;
        let t = (delay_samples - k as f64) as f32;
        let [a, b, c, d] = self.stencil(k - 1);
        crate::interpolate::catmull_rom(a, b, c, d, t)
    }

    /// Reads at `delay_samples` behind `self.write` with `how`. Caller
    /// guarantees `1.0 <= delay_samples <= max_samples`, and 2.0 for a read
    /// before this frame's write.
    #[inline]
    fn read_with_at(&self, delay_samples: f64, how: Interpolation) -> f32 {
        match how {
            Interpolation::CatmullRom => self.read_catmull_rom(delay_samples),
            Interpolation::Lagrange6 => {
                // The 6-point stencil reaches two samples newer than `k`.
                let lowest = LAGRANGE6_LOWEST;
                if delay_samples < lowest {
                    return self.read_catmull_rom(delay_samples);
                }
                let k = delay_samples.floor() as usize;
                let t = (delay_samples - k as f64) as f32;
                let y: [f32; 6] = self.stencil(k - 2);
                let lagrange = crate::interpolate::lagrange6(&y, t);
                // Over the one sample above the lowest delay, blend from the
                // cubic to the Lagrange read by the distance, so a sweep
                // across the lowest delay changes colour smoothly.
                let above = delay_samples - lowest;
                if above < 1.0 {
                    let mix = above as f32;
                    let cubic = self.read_catmull_rom(delay_samples);
                    cubic + mix * (lagrange - cubic)
                } else {
                    lagrange
                }
            }
        }
    }

    /// The read with `from` blended toward the read with `to` by `mix` (0
    /// is all `from`, 1 all `to`), with linear gains: the two reads are of
    /// the same samples, so they are correlated, and linear gains keep the
    /// level. With the same interpolation twice, or `mix` at an end, only
    /// one read runs.
    #[inline]
    fn read_between_at(&self, delay_samples: f64, from: Interpolation, to: Interpolation, mix: f32) -> f32 {
        if from == to || mix >= 1.0 {
            return self.read_with_at(delay_samples, to);
        }
        let old = self.read_with_at(delay_samples, from);
        if mix <= 0.0 {
            return old;
        }
        let new = self.read_with_at(delay_samples, to);
        old + mix * (new - old)
    }

    /// Steps the write index forward by one sample, wrapping at the end of the
    /// buffer.
    #[inline]
    fn advance(&mut self) {
        self.write += 1;
        if self.write == self.samples.len() {
            self.write = 0;
        }
        self.written = (self.written + 1).min(self.samples.len());
    }

    /// The longest delay a read can take, in samples.
    #[inline]
    pub fn max_samples(&self) -> usize {
        self.max_samples
    }

    /// The longest delay, in samples, that [`new`](Self::new) gives for
    /// `max_seconds` at `sample_rate`, worked out with no buffer: a caller
    /// that needs a line's size before it has one asks this.
    #[inline]
    pub fn samples_for(max_seconds: f32, sample_rate: f32) -> usize {
        (f64::from(max_seconds) * f64::from(sample_rate)).ceil().max(2.0) as usize
    }

    /// The sample written last, exactly. A test reads a line's peaks with it,
    /// with nothing added to the write.
    #[inline]
    pub fn newest(&self) -> f32 {
        self.at(1)
    }

    /// The bytes the buffer holds on the heap.
    #[inline]
    pub fn heap_bytes(&self) -> usize {
        core::mem::size_of_val(&*self.samples)
    }

    /// Reads `raw_samples` behind the next write, clamped to
    /// `[2.0, max_samples]`, with no write. For a loop that reads before it
    /// writes: the newest sample a 4-point read may use is then 1 sample old,
    /// so the shortest delay is 2 ([`Allpass`] uses the same floor). A whole
    /// number of samples reads that sample exactly.
    #[inline]
    pub fn read(&self, raw_samples: f64) -> f32 {
        self.read_catmull_rom(self.clamp_delay(raw_samples, 2.0))
    }

    /// As [`read`](Self::read), reading with `how`.
    #[inline]
    pub fn read_with(&self, raw_samples: f64, how: Interpolation) -> f32 {
        self.read_with_at(self.clamp_delay(raw_samples, 2.0), how)
    }

    /// Writes `input` as the newest sample and advances. `input` must be
    /// finite, or a bad sample comes out again one delay time later.
    #[inline]
    pub fn write(&mut self, input: f32) {
        debug_assert!(input.is_finite(), "input {input}");
        self.samples[self.write] = input;
        self.advance();
    }

    /// The delay [`tick`](Self::tick) reads at for `raw_samples`, in
    /// samples: clamped to `[1.0, max_samples]`, and 1 for NaN. A module
    /// that shows the time it plays asks this.
    #[inline]
    pub fn tick_samples(&self, raw_samples: f64) -> f64 {
        Self::tick_samples_for(raw_samples, self.max_samples)
    }

    /// The delay [`tick`](Self::tick) reads at for `raw_samples` on a line
    /// of `max_samples`, worked out with no buffer, so a module's face takes
    /// its time from the same code its `process` runs. `max_samples` is
    /// raised to 2, as [`with_samples`](Self::with_samples) raises it, since
    /// no line is shorter.
    #[inline]
    pub fn tick_samples_for(raw_samples: f64, max_samples: usize) -> f64 {
        Self::clamp_to(raw_samples, 1.0, max_samples.max(2))
    }

    /// One sample: writes `input` at age 0, reads at `raw_samples` clamped to
    /// `[1.0, max_samples]`, and advances. `input` must be finite, or a bad
    /// sample comes out again one delay time later.
    #[inline]
    pub fn tick(&mut self, input: f32, raw_samples: f64) -> f32 {
        self.tick_with(input, raw_samples, Interpolation::CatmullRom)
    }

    /// As [`tick`](Self::tick), with delays down to 0: `raw_samples` is
    /// clamped to `[0.0, max_samples]`, and 0 for NaN. Below 1 sample the
    /// 4-point read would need a sample newer than the one just written, so
    /// the read is the cubic through the four newest samples instead
    /// (Lagrange, at ages 0 to 3). A delay of 0 gives `input` itself. At 1
    /// sample both reads give the last sample exactly, so a delay that moves
    /// across it has no step (tape.md, rule 11).
    #[inline]
    pub fn tick_from_zero(&mut self, input: f32, raw_samples: f64) -> f32 {
        debug_assert!(input.is_finite(), "input {input}");
        let delay_samples = self.clamp_delay(raw_samples, 0.0);
        self.samples[self.write] = input;
        let out = if delay_samples < 1.0 {
            let t = delay_samples as f32;
            let (a, b, c) = (t - 1.0, t - 2.0, t - 3.0);
            let newer = a * b * c / -6.0 * input + t * b * c / 2.0 * self.at(1);
            newer - t * a * c / 2.0 * self.at(2) + t * a * b / 6.0 * self.at(3)
        } else {
            self.read_catmull_rom(delay_samples)
        };
        self.advance();
        out
    }

    /// As [`tick`](Self::tick), reading with `how`.
    #[inline]
    pub fn tick_with(&mut self, input: f32, raw_samples: f64, how: Interpolation) -> f32 {
        self.tick_between(input, raw_samples, how, how, 1.0)
    }

    /// As [`tick`](Self::tick), with the read of `from` blended toward the
    /// read of `to` by `mix`, 0 to 1: a crossfade from one interpolation to
    /// another, with linear gains, as the two reads are correlated.
    #[inline]
    pub fn tick_between(
        &mut self,
        input: f32,
        raw_samples: f64,
        from: Interpolation,
        to: Interpolation,
        mix: f32,
    ) -> f32 {
        debug_assert!(input.is_finite(), "input {input}");
        let delay_samples = self.tick_samples(raw_samples);
        self.samples[self.write] = input;
        let out = self.read_between_at(delay_samples, from, to, mix);
        self.advance();
        out
    }
}

/// A Schroeder all-pass: a flat magnitude response, with the phase changed. It
/// is its own type because it writes something else into its memory than a
/// delay does, the input plus the feedback. Mixing the two on one line would be
/// silently wrong.
///
/// As with [`DelayLine`], use [`Allpass::copy_from`] on the audio thread.
#[derive(Debug, Clone, PartialEq)]
pub struct Allpass {
    line: DelayLine,
}

impl Allpass {
    /// Allocates memory for `max_seconds` at `sample_rate`.
    #[inline]
    pub fn new(max_seconds: f32, sample_rate: f32) -> Self {
        Self {
            line: DelayLine::new(max_seconds, sample_rate),
        }
    }

    /// Allocates memory for delays up to `max_samples`, as
    /// [`DelayLine::with_samples`] does.
    #[inline]
    pub fn with_samples(max_samples: usize) -> Self {
        Self {
            line: DelayLine::with_samples(max_samples),
        }
    }

    /// Copies `other` into this one, with no allocation. False when the two
    /// have different lengths.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        self.line.copy_from(&other.line)
    }

    /// The longest delay the all-pass can take, in samples.
    #[inline]
    pub fn max_samples(&self) -> usize {
        self.line.max_samples()
    }

    /// The bytes the memory holds on the heap.
    #[inline]
    pub fn heap_bytes(&self) -> usize {
        self.line.heap_bytes()
    }

    /// Clears the memory.
    #[inline]
    pub fn reset(&mut self) {
        self.line.reset();
    }

    /// The delay [`tick`](Self::tick) reads at for `raw_samples`, in
    /// samples: clamped to `[2.0, max_samples]`, and 2 for NaN. A module
    /// that shows the time it plays asks this.
    #[inline]
    pub fn tick_samples(&self, raw_samples: f64) -> f64 {
        Self::tick_samples_for(raw_samples, self.line.max_samples)
    }

    /// The delay [`tick`](Self::tick) reads at for `raw_samples` on an
    /// all-pass of `max_samples`, worked out with no buffer, so a module's
    /// face takes its time from the same code its `process` runs.
    /// `max_samples` is raised to 2, as no line is shorter, so the bounds
    /// never cross.
    #[inline]
    pub fn tick_samples_for(raw_samples: f64, max_samples: usize) -> f64 {
        DelayLine::clamp_to(raw_samples, 2.0, max_samples.max(2))
    }

    /// One sample: reads at `raw_samples` clamped to `[2.0, max_samples]` (so
    /// `k - 1 >= 1` only reads past `w` values), flushes denormals on the
    /// feedback product, sanitizes non-finite state so a bad sample cannot
    /// circulate forever, writes `w`, and advances.
    ///
    /// The check on `w` is here because it sits inside the feedback path,
    /// where a caller cannot reach it.
    #[inline]
    pub fn tick(&mut self, input: f32, raw_samples: f64, gain: f32) -> f32 {
        self.tick_with(input, raw_samples, gain, Interpolation::CatmullRom)
    }

    /// As [`tick`](Self::tick), reading with `how`.
    #[inline]
    pub fn tick_with(&mut self, input: f32, raw_samples: f64, gain: f32, how: Interpolation) -> f32 {
        self.tick_between(input, raw_samples, gain, how, how, 1.0)
    }

    /// As [`tick`](Self::tick), with the delayed read of `from` blended
    /// toward the read of `to` by `mix`, 0 to 1, as
    /// [`DelayLine::tick_between`] does. The blended read feeds the loop,
    /// so the crossfade never makes the all-pass amplify.
    #[inline]
    pub fn tick_between(
        &mut self,
        input: f32,
        raw_samples: f64,
        gain: f32,
        from: Interpolation,
        to: Interpolation,
        mix: f32,
    ) -> f32 {
        let delay_samples = self.tick_samples(raw_samples);
        let line = &mut self.line;
        let delayed = line.read_between_at(delay_samples, from, to, mix);
        let mut feedback = gain * delayed;
        if feedback.abs() < 1e-20 {
            feedback = 0.0;
        }
        let mut w = input + feedback;
        if !w.is_finite() {
            w = 0.0;
        }
        let out = delayed - gain * w;
        line.samples[line.write] = w;
        line.advance();
        out
    }
}

#[cfg(test)]
mod tests;
