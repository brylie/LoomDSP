//! The many small resonances of a wooden body, which give each partial a level
//! of its own and move it as the pitch moves.
//!
//! Above a few hundred hertz a violin's body has too many resonances to count.
//! They lie close together and overlap, so the body's answer there is best
//! described by its statistics: how dense the resonances are, and how fast each
//! dies away (J. Woodhouse, "On the synthesis of guitar plucks", *Acta Acustica*
//! 90, 2004; L. Cremer, *Physik der Geige*, 1981). A tone filter with a few wide
//! peaks has none of this, and a partial that it colours stays where it is. A
//! real body has dozens of narrow resonances (M. V. Mathews and J. Kohut,
//! "Electronic simulation of violin resonances", *JASA* 53(6), 1973), and a
//! pitch that wanders moves each partial up and down their sides (C. E. Gough,
//! "Measurement, modelling and synthesis of violin vibrato sounds", *Acta
//! Acustica* 91, 2005).
//!
//! Here the sound after the body's tone filter goes through a small feedback
//! delay network: four short delays whose outputs are mixed by an orthogonal
//! matrix and fed back with a loss (J. Stautner and M. Puckette, *Computer Music
//! Journal* 6(1), 1982; J.-M. Jot and A. Chaigne, *AES Convention* 90, 1991). It
//! has as many resonances in each kilohertz as it has milliseconds of delay, 28
//! for the violin, and each dies in the time a body's resonance takes. A
//! low-pass filter in each loop makes the higher ones die sooner, as Jot and
//! Chaigne show. Nothing goes back to the string.
//!
//! How fast the resonances die is read from the bridge admittance of the three
//! violins of the CNSM violin dataset (H. Pauget Ballesteros and others, Zenodo,
//! 2026, CC BY 4.0). Their narrow resonances have a Q of about 20 near 1 kHz and
//! 30 near 3 kHz, so they die by 60 dB in about 55 and 20 ms. How much of the
//! sound goes through the network is fitted to the University of Iowa violin
//! takes, as `docs/design/bowed-string.md` tells.
//!
//! Below a few hundred hertz the sound passes as it is: there a body has a few
//! resonances that stand apart, and the tone filter gives them.

use crate::exact::exp2;
use crate::filter::flushed;
use crate::share::sin_cos;
use std::f32::consts::TAU;

/// How many delays the network has.
const LINES: usize = 4;

/// The delays of the violin, in seconds. Their sum, 28 ms, sets how dense the
/// resonances are. Our own numbers, chosen so that no two share a small factor.
const DELAYS: [f32; LINES] = [5.03e-3, 6.37e-3, 7.79e-3, 8.81e-3];

/// The most the delays are made longer for a larger body. A cello's body is 2.7
/// times a violin's and a double bass's 4.2 times, but its resonances are not so
/// many times denser, and longer delays take more memory. Our own number.
const LONGEST: f32 = 2.0;

/// How long each loop takes to die by 60 dB, in seconds, at two frequencies in
/// hertz, on the violin. The loops are mixed, and the network as a whole then
/// dies in 62 ms near 1 kHz and in 21 ms near 4 kHz, where the CNSM violins'
/// bridges take about 55 and 20 ms. The loop's filter cannot let the low ones
/// ring longer than a loop that keeps all, so a long loop keeps all at the
/// lowest and rings a little shorter than this near 1 kHz.
const DIES: [(f32, f32); 2] = [(1000.0, 0.055), (4000.0, 0.024)];

/// Below this frequency, in hertz on the violin, the body's few low resonances
/// stand apart, and the broad peaks of the tone filter already give them. So
/// the network hears only what lies above it.
const ABOVE: f32 = 400.0;

/// How much of the sound above [`ABOVE`] comes from the network at the whole
/// body, as a share of its power's root. At the usual body, 80%, it is 0.8.
/// Fitted to the five Iowa violin takes, with a hand that rocks by 12 cents:
/// over twelve notes from A4 to E6 the strong partials then move by 1.5 dB
/// (median), against 1.2 to 2.9 dB in the takes, and stand 3.0 dB from a smooth
/// line, against 2.8 to 4.4 dB. A share of 0.4 would match the bridge
/// admittance's own narrow peaks, which stand 2.4 to 3.0 dB from a smooth line,
/// but the sound that leaves a body is more uneven than its bridge (G.
/// Weinreich, "Directional tone color", *JASA* 101(4), 1997).
const MIX: f32 = 1.0;

/// The most of the sound above [`ABOVE`] that comes from the network, so that a
/// little always comes straight from the tone filter.
const MOST: f32 = 0.95;

/// The signs with which the sound goes into each delay, and comes out of it.
const INTO: [f32; LINES] = [1.0, -1.0, 1.0, 1.0];
const OUT_OF: [f32; LINES] = [1.0, 1.0, -1.0, 1.0];

/// What the matrix is multiplied with so that it loses nothing.
const SCALE: f32 = 0.5;

/// The sums and differences of a Hadamard matrix of four: two rounds of
/// butterflies.
#[inline]
fn hadamard([a, b, c, d]: [f32; LINES]) -> [f32; LINES] {
    let [a, b, c, d] = [a + b, a - b, c + d, c - d];
    [a + c, b + d, a - c, b - d]
}

/// How many samples of memory the network needs at `rate`.
pub(super) fn capacity(rate: f32) -> usize {
    DELAYS.iter().map(|delay| (delay * LONGEST * rate) as usize + 2).sum()
}

/// The network of one body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Grain {
    /// Where each delay starts and ends in the memory, and where it now reads
    /// and writes.
    start: [usize; LINES],
    end: [usize; LINES],
    at: [usize; LINES],
    /// What each loop keeps of what goes round, through its low-pass filter: how
    /// much of the new sample it takes, the pole, and what it holds.
    lose: [f32; LINES],
    pole: [f32; LINES],
    held: [f32; LINES],
    /// The high-pass filter in front: its pole, and the last sample in and out.
    high: f32,
    last_in: f32,
    last_out: f32,
    /// What makes the network's power as large as the sound's, above 1 kHz.
    level: f32,
    /// How much of it is heard at the whole body. Zero for a body without it.
    mix: f32,
}

impl Grain {
    /// The network of a body `size` times as large as a violin's, at `rate`,
    /// heard with `mix` of [`MIX`]. A larger body has longer delays and lower
    /// frequencies.
    pub(super) fn new(rate: f32, size: f32, mix: f32) -> Self {
        let longer = size.clamp(0.5, LONGEST);
        let mut start = [0; LINES];
        let mut end = [0; LINES];
        let mut lose = [0.0; LINES];
        let mut pole = [0.0; LINES];
        let mut kept = 0.0;
        let mut from = 0;
        for k in 0..LINES {
            start[k] = from;
            from += (DELAYS[k] * LONGEST * rate) as usize + 2;
            // Rounded to whole samples, the resonances move by a few cents from rate
            // to rate, which a table of loudness made a semitone wide does not see.
            let length = ((DELAYS[k] * longer * rate).round() as usize).max(1);
            end[k] = start[k] + length;
            let seconds = length as f32 / rate;
            let (k_keep, k_pole) = loss(seconds, rate, size);
            // The matrix's scale is taken in here too.
            lose[k] = k_keep * (1.0 - k_pole) * SCALE;
            pole[k] = k_pole;
            // What the loop keeps near 3 kHz, for the level.
            let gain = kept_at(k_keep, k_pole, 3000.0 / size, rate);
            kept += 1.0 / (1.0 - gain * gain);
        }
        Self {
            start,
            end,
            at: start,
            lose,
            pole,
            held: [0.0; LINES],
            high: exp2(-TAU * ABOVE / size / rate * core::f32::consts::LOG2_E),
            last_in: 0.0,
            last_out: 0.0,
            // Each loop holds 1 / (1 - g²) of what goes into it, and one Nth goes into
            // each, and one Nth of the sum of their squares comes out.
            level: LINES as f32 / kept.sqrt(),
            mix: MIX * mix,
        }
    }

    /// The next sample of `sound` with the network's resonances in it, where
    /// `share` of the body is heard, with the delays in `memory`.
    #[inline]
    pub(super) fn tick(&mut self, memory: &mut [f32], sound: f32, share: f32) -> f32 {
        if self.mix == 0.0 {
            return sound;
        }
        // Only what lies above the low resonances goes in.
        let high = flushed(self.high * (self.last_out + sound - self.last_in));
        self.last_in = sound;
        self.last_out = high;
        let mut outs = [0.0; LINES];
        for k in 0..LINES {
            outs[k] = memory[self.at[k]];
        }
        let wet = outs.iter().zip(OUT_OF).map(|(out, sign)| out * sign).sum::<f32>();
        let fed = high * SCALE;
        let back = hadamard(outs);
        for k in 0..LINES {
            self.held[k] = self.lose[k] * back[k] + self.pole[k] * self.held[k];
            memory[self.at[k]] = flushed(self.held[k] + INTO[k] * fed);
            self.at[k] = if self.at[k] + 1 == self.end[k] {
                self.start[k]
            } else {
                self.at[k] + 1
            };
        }
        let wet = wet * SCALE * self.level;
        let mix = (self.mix * share).min(MOST);
        // What lies below passes as it is. Above, the plain sound gives way to
        // the network by as much power as the network adds.
        sound + ((1.0 - mix * mix).sqrt() - 1.0) * high + mix * wet
    }

    /// Sets what the loops hold to 0 where it is too small to hear, so that a
    /// silent body costs no more than a sounding one. Once in a while is enough.
    #[inline]
    pub(super) fn rest(&mut self) {
        self.held = self.held.map(flushed);
    }

    /// How loud a steady wave at `hz` comes out, against the sound alone, where
    /// `share` of the body is heard: exactly, with every resonance, as the
    /// network at `rate` answers once it has settled. It solves the four loops
    /// together, so it is for tables made ahead, never for each sample.
    pub(super) fn exact(&self, hz: f32, share: f32, rate: f32) -> f32 {
        if self.mix == 0.0 {
            return 1.0;
        }
        let mix = (self.mix * share).min(MOST);
        let turn = f64::from(hz) / f64::from(rate);
        // z⁻ⁿ at this frequency, with the turns taken out first so that long
        // delays keep their precision.
        let back = |n: f64| -> Complex {
            let (sin, cos) = sin_cos(TAU * (turn * n).rem_euclid(1.0) as f32);
            Complex(cos, -sin)
        };
        let one = back(1.0);
        let high =
            Complex(self.high, 0.0) * (Complex(1.0, 0.0) - one) / (Complex(1.0, 0.0) - Complex(self.high, 0.0) * one);
        // Each loop: the delay with its two taps, and the loss filter.
        let mut delay = [Complex(0.0, 0.0); LINES];
        let mut loss = [Complex(0.0, 0.0); LINES];
        for k in 0..LINES {
            delay[k] = back((self.end[k] - self.start[k]) as f64);
            loss[k] = Complex(self.lose[k], 0.0) / (Complex(1.0, 0.0) - Complex(self.pole[k], 0.0) * one);
        }
        // The outs o of the delays satisfy (I - E L H) o = E INTO.
        let signs = hadamard_rows();
        let mut rows = [[Complex(0.0, 0.0); LINES + 1]; LINES];
        for (k, row) in rows.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().take(LINES).enumerate() {
                let identity = if j == k { 1.0 } else { 0.0 };
                *cell = Complex(identity, 0.0) - delay[k] * loss[k] * Complex(signs[k][j], 0.0);
            }
            row[LINES] = delay[k] * Complex(INTO[k], 0.0);
        }
        let outs = solve(rows);
        let wet = outs
            .iter()
            .zip(OUT_OF)
            .fold(Complex(0.0, 0.0), |sum, (out, sign)| sum + *out * Complex(sign, 0.0));
        let wet = wet * Complex(SCALE * SCALE * self.level * mix, 0.0);
        let kept = (1.0 - mix * mix).sqrt() - 1.0;
        let whole = Complex(1.0, 0.0) + high * (Complex(kept, 0.0) + wet);
        whole.norm()
    }
}

/// The rows of the Hadamard matrix that [`hadamard`] multiplies with.
fn hadamard_rows() -> [[f32; LINES]; LINES] {
    let mut rows = [[0.0; LINES]; LINES];
    for j in 0..LINES {
        let mut unit = [0.0; LINES];
        unit[j] = 1.0;
        let column = hadamard(unit);
        for k in 0..LINES {
            rows[k][j] = column[k];
        }
    }
    rows
}

/// Solves four complex equations by elimination, with the largest pivot.
fn solve(mut rows: [[Complex; LINES + 1]; LINES]) -> [Complex; LINES] {
    for col in 0..LINES {
        let pivot = (col..LINES)
            .max_by(|&a, &b| rows[a][col].norm().total_cmp(&rows[b][col].norm()))
            .unwrap_or(col);
        rows.swap(col, pivot);
        let lead = rows[col][col];
        for row in col + 1..LINES {
            let factor = rows[row][col] / lead;
            for j in col..=LINES {
                let take = factor * rows[col][j];
                rows[row][j] = rows[row][j] - take;
            }
        }
    }
    let mut x = [Complex(0.0, 0.0); LINES];
    for row in (0..LINES).rev() {
        let mut sum = rows[row][LINES];
        for j in row + 1..LINES {
            sum = sum - rows[row][j] * x[j];
        }
        x[row] = sum / rows[row][row];
    }
    x
}

/// A complex number, for [`Grain::exact`].
#[derive(Debug, Clone, Copy)]
struct Complex(f32, f32);

impl Complex {
    /// Its size.
    fn norm(self) -> f32 {
        (self.0 * self.0 + self.1 * self.1).sqrt()
    }
}

impl core::ops::Add for Complex {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self(self.0 + o.0, self.1 + o.1)
    }
}

impl core::ops::Sub for Complex {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self(self.0 - o.0, self.1 - o.1)
    }
}

impl core::ops::Mul for Complex {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
}

impl core::ops::Div for Complex {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        let d = o.0 * o.0 + o.1 * o.1;
        Self((self.0 * o.0 + self.1 * o.1) / d, (self.1 * o.0 - self.0 * o.1) / d)
    }
}

/// What a loop of `seconds` keeps of what goes round, and the pole of its
/// low-pass filter, so that it dies by 60 dB in the times of [`DIES`] at their
/// frequencies, on a body `size` times as large as a violin's.
fn loss(seconds: f32, rate: f32, size: f32) -> (f32, f32) {
    let [(f1, t1), (f2, t2)] = DIES;
    let (f1, f2) = ((f1 / size).min(0.4 * rate), (f2 / size).min(0.45 * rate));
    let kept = |t: f32| exp2(-3.0 * seconds / t * core::f32::consts::LOG2_10);
    let (g1, g2) = (kept(t1), kept(t2));
    let r = g2 / g1;
    let c1 = sin_cos(TAU * f1 / rate).1;
    let c2 = sin_cos(TAU * f2 / rate).1;
    // |H(f)| = g (1 - p) / sqrt(1 - 2 p cos + p²): the ratio of the two answers
    // is r. That is a quadratic in p, whose root between 0 and 1 is the pole.
    let a = r * r - 1.0;
    let b = 2.0 * (c1 - r * r * c2);
    let pole = if a.abs() < 1e-9 {
        0.0
    } else {
        let root = (b * b - 4.0 * a * a).max(0.0).sqrt();
        let one = (-b - root) / (2.0 * a);
        let other = (-b + root) / (2.0 * a);
        if (0.0..1.0).contains(&one) {
            one
        } else {
            other.clamp(0.0, 0.99)
        }
    };
    let keep = g1 * (1.0 - 2.0 * pole * c1 + pole * pole).sqrt() / (1.0 - pole);
    // Where no pole fits both times, the lowest frequencies would ring for
    // seconds. Nothing dies slower than half as long again as near 1 kHz.
    (keep.min(kept(1.5 * t1)), pole)
}

/// What a loop with `keep` and `pole` keeps at `hz`.
fn kept_at(keep: f32, pole: f32, hz: f32, rate: f32) -> f32 {
    let cos = sin_cos(TAU * (hz / rate).min(0.45)).1;
    keep * (1.0 - pole) / (1.0 - 2.0 * pole * cos + pole * pole).sqrt()
}

#[cfg(test)]
mod tests;
