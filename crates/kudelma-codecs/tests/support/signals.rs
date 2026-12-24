//! Test signals that are the same on every system. They are made with plus,
//! minus, times, and division only, because a sine from the system's library can differ in its last
//! bit.

/// Numbers that look random, from a seed (Marsaglia's xorshift, 2003).
#[derive(Clone, Debug)]
pub struct Random(u64);

impl Random {
    /// Starts with any seed.
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    /// The next number.
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number from 0 to `end`, without `end`.
    pub fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }

    /// A whole number from `-half` to `half`.
    pub fn around(&mut self, half: i64) -> i64 {
        (self.next() % (2 * half as u64 + 1)) as i64 - half
    }
}

/// The largest sample with this many bits.
pub fn largest(bits: u8) -> i64 {
    (1 << (bits - 1)) - 1
}

/// Ten damped tones with a soft noise floor, 60 dB below full scale: about what
/// a recorded note does. `detune` moves the tones a little, for a second
/// channel.
pub fn note(frames: usize, bits: u8, seed: u64, detune: f64) -> Vec<i32> {
    let top = largest(bits) as f64;
    let mut random = Random::new(seed);
    // Each tone is a point that turns by a small angle. The turn is made from
    // its tangent, so its length stays 1 without a sine.
    let mut tones: Vec<[f64; 6]> = (1..=10)
        .map(|harmonic| {
            let half = 0.0144 * detune * f64::from(harmonic);
            let length = 1.0 + half * half;
            let turn = [(1.0 - half * half) / length, 2.0 * half / length];
            let decay = 1.0 - 0.000_02 * f64::from(harmonic);
            [1.0, 0.0, turn[0], turn[1], decay, 0.3 / f64::from(harmonic)]
        })
        .collect();
    (0..frames)
        .map(|_| {
            let mut sum = 0.0;
            for [x, y, c, s, decay, gain] in &mut tones {
                (*x, *y) = ((*x * *c - *y * *s) * *decay, (*x * *s + *y * *c) * *decay);
                sum += *y * *gain;
            }
            let floor = random.around(1 << 20) as f64 / (1 << 20) as f64 * 0.001;
            ((sum + floor) * top) as i32
        })
        .collect()
}

/// Noise at full scale. Nothing can make it smaller.
pub fn noise(frames: usize, bits: u8, seed: u64) -> Vec<i32> {
    let mut random = Random::new(seed);
    (0..frames).map(|_| random.around(largest(bits)) as i32).collect()
}

/// A square at full scale, from the lowest sample to the highest.
pub fn square(frames: usize, bits: u8, period: usize) -> Vec<i32> {
    let top = largest(bits) as i32;
    (0..frames)
        .map(|frame| if frame % period < period / 2 { top } else { -top - 1 })
        .collect()
}

/// A straight line through every sample.
pub fn ramp(frames: usize, step: i32) -> Vec<i32> {
    (0..frames as i32).map(|frame| frame * step).collect()
}
