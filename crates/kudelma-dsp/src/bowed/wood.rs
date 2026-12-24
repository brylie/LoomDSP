//! The wooden body of a bowed string, as a tone filter.
//!
//! The wave on the string is taken from its loop and goes through one filter
//! after another: peaks, a dip, and a cut at each end. The sections are the
//! peaking and cut filters of R. Bristow-Johnson's "Audio EQ Cookbook", from
//! the bilinear transform of second-order analogue filters. [`crate::filter::eq`]
//! has the same shapes one at a time. Here all eight work at once, which is what a
//! section of players can afford.
//!
//! The tops of the violin and the double bass follow recordings. The string here
//! gives a wave whose partial `n` is `1/n` as high as the first, at any weight
//! and place of the bow. So what a recorded note has above or below that is
//! the body's, the player's, and the room's. It was read from the fortissimo
//! takes of the University of Iowa Musical Instrument Samples (five of the
//! violin from E5 to C6, and the double bass's E1 and A1), as the level of each
//! partial over the steady part of the note, on 2026-12-20. `docs/design/bowed-string.md`
//! has the table.

use crate::exact::exp2_wide;
use crate::filter::flushed;
use crate::share::{far, sin_cos};
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

/// How many sections the body has.
const PARTS: usize = 8;

/// One section.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Part {
    /// A peak, or a dip if its level is below 0: hertz, decibels, and Q.
    Peak(f32, f32, f32),
    /// Nothing below this, in hertz.
    LowCut(f32),
    /// Nothing above this, in hertz.
    HighCut(f32),
}

/// The highest a section's frequency goes, as a share of the sample rate.
const HIGHEST: f32 = 0.45;

/// What sets one body apart.
pub(super) type Body = [Part; PARTS];

/// A violin's body. The first four peaks are the modes A0, C2, T1, and A2 in A. W.
/// Brown's table (*Acoustical Studies on the Flat-backed and Round-backed Double
/// Bass*, Vienna, 2004, table 6.1), which is partly from other authors. The last
/// is the bridge's, a wide hill from 2 to 3 kHz in J. Woodhouse's *Euphonics*,
/// section 5.3. As for each body here, the dip, the levels, the widths, and the
/// cuts are our own round numbers, but for the hill and the high cut. Those two
/// are fitted to the five Iowa takes, whose partials stand 3 to 10 dB over the
/// string's own from 1.6 to 6.3 kHz, and fall from there by 6 dB in each third of
/// an octave. A hill of 6 dB at 2,300 Hz under a cut at 5,500 Hz left the notes
/// from G5 to C6 half an octave to an octave and a half duller than the takes.
pub(super) const VIOLIN: Body = [
    Part::LowCut(150.0),
    Part::Peak(275.0, 8.0, 4.0),
    Part::Peak(405.0, 6.0, 6.0),
    Part::Peak(460.0, 8.0, 6.0),
    Part::Peak(620.0, -8.0, 4.0),
    Part::Peak(816.0, 5.0, 5.0),
    Part::Peak(3000.0, 10.0, 0.7),
    Part::HighCut(8000.0),
];

/// A viola's body. The frequencies are read by eye from a plot of one viola's
/// bridge (E. Maestre, G. P. Scavone, and J. O. Smith, 2013). The levels, the
/// widths, and the cuts are our own round numbers.
pub(super) const VIOLA: Body = [
    Part::LowCut(130.0),
    Part::Peak(245.0, 8.0, 4.0),
    Part::Peak(360.0, 6.0, 6.0),
    Part::Peak(450.0, 8.0, 6.0),
    Part::Peak(585.0, -8.0, 4.0),
    Part::Peak(780.0, 5.0, 5.0),
    Part::Peak(2100.0, 6.0, 1.0),
    Part::HighCut(4000.0),
];

/// A cello's body: the same modes in the same table. The bridge's peak is cello 1's
/// in A. Zhang and J. Woodhouse, *JASA* 140(4), 2016.
pub(super) const CELLO: Body = [
    Part::LowCut(56.0),
    Part::Peak(102.0, 8.0, 4.0),
    Part::Peak(170.0, 6.0, 6.0),
    Part::Peak(203.0, 8.0, 6.0),
    Part::Peak(250.0, -8.0, 4.0),
    Part::Peak(302.0, 5.0, 5.0),
    Part::Peak(1200.0, 6.0, 1.0),
    Part::HighCut(2800.0),
];

/// A double bass's body: A0, T1, and C2 in the same table, and the first brace of
/// Brown's flat-backed bass. No source was found for its bridge. In the two Iowa
/// takes the partials fall under the string's own from 250 Hz up: by 9 dB near
/// 800 Hz and by 14 dB near 2 kHz, against the partials from 80 to 160 Hz. So
/// there is a shallow, wide dip in the place of a bridge's hill. With a hill of
/// 6 dB at 700 Hz under a cut at 2,500 Hz, both notes were half an octave
/// brighter than the takes. With a dip of 3 dB under a cut at 2,000 Hz they are
/// within a fifth of an octave. A dip of 9 dB at 1 kHz under a cut at 1,700 Hz
/// fits the steady part of the takes more closely still, and their start less
/// closely. But
/// the notes are made equally loud, and so a body that gives so little above
/// 800 Hz has its high notes and harmonics made much louder, with the push of
/// the bow under them: random settings in the lab then came to full scale.
pub(super) const BASS: Body = [
    Part::LowCut(36.0),
    Part::Peak(65.0, 8.0, 4.0),
    Part::Peak(115.0, 8.0, 6.0),
    Part::Peak(145.0, 6.0, 6.0),
    Part::Peak(185.0, -8.0, 4.0),
    Part::Peak(240.0, 5.0, 5.0),
    Part::Peak(700.0, -3.0, 0.7),
    Part::HighCut(2000.0),
];

/// A bass viola da gamba's body. No source was read that gives the modes of one,
/// so every number is ours: those of the cello, moved up a little.
pub(super) const GAMBA: Body = [
    Part::LowCut(65.0),
    Part::Peak(123.0, 8.0, 4.0),
    Part::Peak(143.0, 5.0, 6.0),
    Part::Peak(296.0, 7.0, 6.0),
    Part::Peak(220.0, -6.0, 4.0),
    Part::Peak(450.0, 4.0, 5.0),
    Part::Peak(1400.0, 5.0, 1.0),
    Part::HighCut(3000.0),
];

/// An erhu's sound box: a skin on a short tube. C. Waltham, "A simple model of the
/// Erhu soundbox", *POMA* 35, 2018, says that pairs of skin and air
/// resonances stand out, as the formants of a voice do. So there are such pairs
/// here. No source was read that gives their pitches, so every number is ours.
pub(super) const ERHU: Body = [
    Part::LowCut(260.0),
    Part::Peak(500.0, 9.0, 4.0),
    Part::Peak(600.0, 5.0, 5.0),
    Part::Peak(1300.0, 9.0, 4.0),
    Part::Peak(900.0, -8.0, 3.0),
    Part::Peak(1550.0, 5.0, 5.0),
    Part::Peak(2700.0, 8.0, 2.5),
    Part::HighCut(5200.0),
];

impl Part {
    /// The section's filter at `rate`: three numbers for what comes in, and two
    /// for what went out.
    fn at(self, rate: f32) -> [f32; 5] {
        let (hz, q) = match self {
            Self::Peak(hz, _, q) => (hz, q),
            Self::LowCut(hz) | Self::HighCut(hz) => (hz, FRAC_1_SQRT_2),
        };
        // Above half the rate there is no filter, so a section stops short of it.
        let (sin, cos) = sin_cos(TAU * (hz / rate).min(HIGHEST));
        let alpha = sin / (2.0 * q);
        let (forward, a0, a2) = match self {
            Self::Peak(_, db, _) => {
                let a = exp2_wide(f64::from(db) / 40.0 * core::f64::consts::LOG2_10);
                (
                    [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
                    1.0 + alpha / a,
                    1.0 - alpha / a,
                )
            }
            Self::LowCut(_) => {
                let b = 0.5 * (1.0 + cos);
                ([b, -2.0 * b, b], 1.0 + alpha, 1.0 - alpha)
            }
            Self::HighCut(_) => {
                let b = 0.5 * (1.0 - cos);
                ([b, 2.0 * b, b], 1.0 + alpha, 1.0 - alpha)
            }
        };
        let [b0, b1, b2] = forward;
        [b0, b1, b2, -2.0 * cos, a2].map(|x| x / a0)
    }
}

/// `body`, `size` times as large: what it does happens that much lower.
pub(super) fn sized(body: &Body, size: f32) -> Body {
    body.map(|part| match part {
        Part::Peak(hz, db, q) => Part::Peak(hz / size, db, q),
        Part::LowCut(hz) => Part::LowCut(hz / size),
        Part::HighCut(hz) => Part::HighCut(hz / size),
    })
}

/// How much louder a wave at `hz` comes out of [`Wood::mixed`] with `body` at `share`, worked
/// out well below half of any sample rate.
pub(super) fn answer(body: &Body, hz: f32, share: f32) -> f32 {
    let times = |(re, im): (f32, f32), part: &Part| {
        let (hr, hi) = of(part.at(96_000.0), hz);
        (re * hr - im * hi, re * hi + im * hr)
    };
    // The wave without the body has the body's two cuts: its first part and its
    // last.
    let plain = times((1.0, 0.0), &body[0]);
    let coloured = body[1..PARTS - 1].iter().fold(plain, times);
    let (re, im) = times(
        (
            (1.0 - share) * plain.0 + share * coloured.0,
            (1.0 - share) * plain.1 + share * coloured.1,
        ),
        &body[PARTS - 1],
    );
    far(re, im)
}

/// What a section with the numbers `set`, made for 96 kHz, does to a wave at `hz`:
/// the real and the imaginary part.
fn of([b0, b1, b2, a1, a2]: [f32; 5], hz: f32) -> (f32, f32) {
    let (sin, cos) = sin_cos(TAU * hz / 96_000.0);
    let (sin2, cos2) = (2.0 * sin * cos, 1.0 - 2.0 * sin * sin);
    let (nr, ni) = (b0 + b1 * cos + b2 * cos2, -b1 * sin - b2 * sin2);
    let (dr, di) = (1.0 + a1 * cos + a2 * cos2, -a1 * sin - a2 * sin2);
    let d = dr * dr + di * di;
    ((nr * dr + ni * di) / d, (ni * dr - nr * di) / d)
}

/// A wooden body.
///
/// Each section hands its sound to the next one sample later, so no section
/// waits for another and the processor works them all out at once. The wave
/// comes out seven samples late for it.
///
/// The first section is the body's low cut and the last is its high cut, and the
/// wave without the body goes through both. A bow that turns pushes the string
/// the other way, which is a slow thump on the wave, and no instrument sounds
/// below its body. Nor does one sound far above it: in the Iowa takes the
/// partials of the cello and the double bass lie 20 to 50 dB under the string's
/// own from 4 kHz up, where a wave that passed beside the high cut lay 14 dB
/// under it at most. So what the first section gives is kept until the sections
/// between have coloured it, and the two are mixed in front of the last one.
///
/// The two waves no longer cancel near the high cut, as they did when one passed
/// beside it. So the high cuts of the viola, the cello, the viola da gamba, and
/// the erhu are a fifth lower than they were. That leaves each curve within 1 dB
/// of what it was up to 5 kHz and within 3 dB up to 10 kHz, and above that it now
/// goes on falling. The violin and the double bass have new tops altogether.
///
/// What a section gives is read again one place further on. That is slow when the
/// numbers lie across the blocks of 16 bytes that a processor reads and writes, so
/// they start on one. It takes a tenth off the cost of a string.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(align(16))]
pub(super) struct Wood {
    /// The five numbers of every section, by number.
    set: [[f32; PARTS]; 5],
    /// What each section holds, in the transposed direct form II.
    held: [[f32; PARTS]; 2],
    /// What each section gave last.
    out: [f32; PARTS],
    /// What the first section gave in the samples before, the newest first: the
    /// wave without the body.
    plain: [f32; PARTS],
    /// The last sample of the wave.
    last: f32,
}

impl Wood {
    /// A silent `body`, which begins with its low cut and ends with its high cut.
    pub(super) fn new(body: &Body, rate: f32) -> Self {
        debug_assert!(matches!(body[0], Part::LowCut(_)));
        debug_assert!(matches!(body[PARTS - 1], Part::HighCut(_)));
        let parts = body.map(|part| part.at(rate));
        Self {
            set: std::array::from_fn(|n| parts.map(|part| part[n])),
            held: [[0.0; PARTS]; 2],
            out: [0.0; PARTS],
            plain: [0.0; PARTS],
            last: 0.0,
        }
    }

    /// A body for the string that `other` was on, which starts where that string
    /// rests. A bow pushes its string to one side, and a body that starts from
    /// nothing hears that push arrive as a thump.
    pub(super) fn after(body: &Body, rate: f32, other: &Self) -> Self {
        let mut wood = Self::new(body, rate);
        let rests = other.last;
        wood.last = rests;
        // A low cut that has heard `rests` for a long time gives nothing. Every
        // body begins with its low cut, so nothing of the push goes further.
        let [b0, _, b2, _, _]: [f32; 5] = std::array::from_fn(|n| wood.set[n][0]);
        wood.held[0][0] = -b0 * rests;
        wood.held[1][0] = b2 * rests;
        wood
    }

    /// The next sample of `wave`, with `share` of it through the body: from the
    /// wave between the body's two cuts alone, 0, to the whole body, 1.
    #[inline]
    pub(super) fn mixed(&mut self, wave: f32, share: f32) -> f32 {
        let after = |first: f32, all: [f32; PARTS]| -> [f32; PARTS] {
            let mut next = [first; PARTS];
            next[1..].copy_from_slice(&all[..PARTS - 1]);
            next
        };
        let wave = flushed(wave);
        self.last = wave;
        let mut input = after(wave, self.out);
        // What the first section gave when the wave that now reaches the last
        // section left it.
        self.plain = after(self.out[0], self.plain);
        let plain = self.plain[PARTS - 2];
        input[PARTS - 1] = plain + share * (input[PARTS - 1] - plain);
        let [b0, b1, b2, a1, a2] = &self.set;
        let [first, second] = &mut self.held;
        for k in 0..PARTS {
            let out = b0[k] * input[k] + first[k];
            first[k] = flushed(b1[k] * input[k] - a1[k] * out + second[k]);
            second[k] = flushed(b2[k] * input[k] - a2[k] * out);
            self.out[k] = out;
        }
        self.out[PARTS - 1]
    }
}

#[cfg(test)]
mod tests;
