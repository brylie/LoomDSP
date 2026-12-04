//! Tunings: a period, usually the octave, divided into pitch classes.
//!
//! A class is an offset in cents from class 0. A cent is one hundredth of a
//! 12-note equal semitone, so an octave is 1,200 cents and a frequency ratio
//! `r` is `1200 × log2(r)` cents. Equal divisions place class `k` of `n` at
//! `k × period / n`. Just tunings place each class at the cents of a
//! whole-number ratio; the two built-in sets are the 5-limit and 7-limit
//! 12-note sets the scale and tuning specification lists.
//!
//! Sources: both formulas are built from first principles, and the tests
//! check them against values worked out apart from the code. The cent is
//! A. J. Ellis's unit, from "On the Musical Scales of Various Nations",
//! *Journal of the Society of Arts*, volume 33, 1885, pages 485 to 527 (a
//! record of the article was checked; the text was not compared with the
//! code). Background on equal
//! divisions and just intonation: W. A. Sethares, *Tuning, Timbre, Spectrum,
//! Scale*, 2nd edition, Springer, 2005, DOI 10.1007/b138848 (publisher record
//! checked; not compared with the code).
//!
//! Class `k` in octave `o` has pitch `(o × period + cents_k) / 12000` in
//! LoomDSP's units, 0.1 per octave of 1,200 cents (ADR-0007), so class 0 of
//! octave 0 is pitch 0.0.

use crate::MAX_CLASSES;

/// Cents in an octave.
pub const OCTAVE_CENTS: f64 = 1_200.0;

/// Cents in one unit of LoomDSP pitch: 0.1 is an octave of 1,200 cents.
const CENTS_PER_PITCH: f64 = 12_000.0;

/// The cents of a frequency ratio: `1200 × log2(ratio)`. A ratio of 2 is
/// 1,200 cents, and 3/2 is about 701.955. A ratio of 0 gives −infinity, and
/// a ratio below 0, or NaN, gives NaN.
#[inline]
pub fn cents(ratio: f64) -> f64 {
    OCTAVE_CENTS * ratio.log2()
}

/// The pitch, in LoomDSP's units, of an offset in cents from pitch 0.0.
#[inline]
pub fn pitch_of_cents(cents: f64) -> f32 {
    (cents / CENTS_PER_PITCH) as f32
}

/// A period divided into 1 to 64 pitch classes, each an offset in cents from
/// class 0, which is at 0 cents. The classes rise and stay under the period.
///
/// It is a plain value of fixed size, so a host can build it on one thread and
/// read it on another without allocating.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// The cents at which the classes repeat: 1,200 for an octave.
    period: f64,
    /// The cents of each class; only the first `count` are used.
    classes: [f64; MAX_CLASSES],
    /// How many classes are used, 1 to 64.
    count: u8,
}

impl Tuning {
    /// Twelve equal divisions of the octave: what a patch plays with no Scale
    /// and tuning module.
    pub const EQUAL_12: Tuning = Tuning::equal_unchecked(12, OCTAVE_CENTS);

    /// `divisions` equal steps of `period_cents`. `None` unless `divisions` is
    /// 1 to 64, the period is finite and above 0, and every class is finite:
    /// a period near the largest `f64` would make the top class infinite.
    #[inline]
    pub const fn equal(divisions: u8, period_cents: f64) -> Option<Tuning> {
        if divisions == 0 || divisions as usize > MAX_CLASSES || !period_is_valid(period_cents) {
            return None;
        }
        // The classes multiply before they divide, so the largest product
        // must be finite too.
        if !(period_cents * (divisions - 1) as f64).is_finite() {
            return None;
        }
        Some(Tuning::equal_unchecked(divisions, period_cents))
    }

    /// Equal divisions, for arguments already checked.
    const fn equal_unchecked(divisions: u8, period: f64) -> Tuning {
        let mut classes = [0.0; MAX_CLASSES];
        let mut k = 0;
        while k < divisions as usize {
            classes[k] = period * k as f64 / divisions as f64;
            k += 1;
        }
        Tuning {
            period,
            classes,
            count: divisions,
        }
    }

    /// A tuning from the cents of each class and the period. `None` unless
    /// there are 1 to 64 classes, the first is 0, each is finite and above the
    /// one before, the last is under the period, and the period is finite and
    /// above 0.
    #[inline]
    pub fn from_cents(classes: &[f64], period_cents: f64) -> Option<Tuning> {
        if classes.is_empty() || classes.len() > MAX_CLASSES || !period_is_valid(period_cents) {
            return None;
        }
        if classes[0] != 0.0 {
            return None;
        }
        let rising = classes.windows(2).all(|pair| pair[1].is_finite() && pair[1] > pair[0]);
        if !rising || classes[classes.len() - 1] >= period_cents {
            return None;
        }
        let mut table = [0.0; MAX_CLASSES];
        table[..classes.len()].copy_from_slice(classes);
        Some(Tuning {
            period: period_cents,
            classes: table,
            count: classes.len() as u8,
        })
    }

    /// A tuning of whole-number ratios over the octave, such as `(3, 2)` for a
    /// just fifth. `None` unless the ratios are as [`Tuning::from_cents`]
    /// needs: 1 to 64 of them, the first 1/1, each above the one before, and
    /// each under 2/1. A ratio with a zero part is refused.
    #[inline]
    pub fn just(ratios: &[(u32, u32)]) -> Option<Tuning> {
        if ratios.is_empty() || ratios.len() > MAX_CLASSES {
            return None;
        }
        let mut table = [0.0; MAX_CLASSES];
        for (slot, &(num, den)) in table.iter_mut().zip(ratios) {
            if num == 0 || den == 0 {
                return None;
            }
            *slot = cents(f64::from(num) / f64::from(den));
        }
        Tuning::from_cents(&table[..ratios.len()], OCTAVE_CENTS)
    }

    /// How many pitch classes the tuning has, 1 to 64.
    #[inline]
    pub const fn count(&self) -> usize {
        self.count as usize
    }

    /// The cents at which the classes repeat.
    #[inline]
    pub const fn period_cents(&self) -> f64 {
        self.period
    }

    /// The cents of each class, from class 0.
    #[inline]
    pub fn classes(&self) -> &[f64] {
        &self.classes[..self.count()]
    }

    /// The cents of `class` in `octave`, counted from class 0 of octave 0. A
    /// class past the last carries into the octaves above, so class `count`
    /// of octave 0 is class 0 of octave 1. An octave here is one period.
    #[inline]
    pub fn cents_of(&self, class: usize, octave: i32) -> f64 {
        let count = self.count();
        let carry = (class / count) as f64;
        let class = class % count;
        (f64::from(octave) + carry) * self.period + self.classes[class]
    }

    /// The pitch of `class` in `octave`: `(octave × period + cents) / 12000`,
    /// in LoomDSP's units. Class 0 of octave 0 is pitch 0.0, and a class past
    /// the last carries as [`Tuning::cents_of`] says.
    #[inline]
    pub fn pitch_of(&self, class: usize, octave: i32) -> f32 {
        pitch_of_cents(self.cents_of(class, octave))
    }
}

impl Default for Tuning {
    /// Twelve equal divisions of the octave.
    #[inline]
    fn default() -> Self {
        Tuning::EQUAL_12
    }
}

/// True for a period a tuning can use: finite and above 0.
const fn period_is_valid(period: f64) -> bool {
    period.is_finite() && period > 0.0
}

/// The 5-limit just set of 12 classes over the octave.
pub const JUST_5_LIMIT: [(u32, u32); 12] = [
    (1, 1),
    (16, 15),
    (9, 8),
    (6, 5),
    (5, 4),
    (4, 3),
    (45, 32),
    (3, 2),
    (8, 5),
    (5, 3),
    (9, 5),
    (15, 8),
];

/// The 7-limit just set of 12 classes over the octave.
pub const JUST_7_LIMIT: [(u32, u32); 12] = [
    (1, 1),
    (15, 14),
    (8, 7),
    (7, 6),
    (5, 4),
    (4, 3),
    (7, 5),
    (3, 2),
    (8, 5),
    (5, 3),
    (7, 4),
    (15, 8),
];

/// The built-in tunings, in the order the scale and tuning specification
/// lists them: equal divisions of the octave from 5 to 53, then the two just
/// sets. The words a player reads for each belong to the module that offers
/// them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BuiltIn {
    /// 5 equal divisions of the octave.
    Equal5,
    /// 7 equal divisions of the octave.
    Equal7,
    /// 12 equal divisions of the octave, the default.
    #[default]
    Equal12,
    /// 17 equal divisions of the octave.
    Equal17,
    /// 19 equal divisions of the octave.
    Equal19,
    /// 22 equal divisions of the octave.
    Equal22,
    /// 24 equal divisions of the octave.
    Equal24,
    /// 31 equal divisions of the octave.
    Equal31,
    /// 41 equal divisions of the octave.
    Equal41,
    /// 53 equal divisions of the octave.
    Equal53,
    /// The 5-limit just set, [`JUST_5_LIMIT`].
    Just5Limit,
    /// The 7-limit just set, [`JUST_7_LIMIT`].
    Just7Limit,
}

impl BuiltIn {
    /// Every built-in tuning, in the specification's order.
    pub const ALL: [BuiltIn; 12] = [
        BuiltIn::Equal5,
        BuiltIn::Equal7,
        BuiltIn::Equal12,
        BuiltIn::Equal17,
        BuiltIn::Equal19,
        BuiltIn::Equal22,
        BuiltIn::Equal24,
        BuiltIn::Equal31,
        BuiltIn::Equal41,
        BuiltIn::Equal53,
        BuiltIn::Just5Limit,
        BuiltIn::Just7Limit,
    ];

    /// The number of equal divisions, or `None` for a just set.
    #[inline]
    pub const fn divisions(self) -> Option<u8> {
        match self {
            BuiltIn::Equal5 => Some(5),
            BuiltIn::Equal7 => Some(7),
            BuiltIn::Equal12 => Some(12),
            BuiltIn::Equal17 => Some(17),
            BuiltIn::Equal19 => Some(19),
            BuiltIn::Equal22 => Some(22),
            BuiltIn::Equal24 => Some(24),
            BuiltIn::Equal31 => Some(31),
            BuiltIn::Equal41 => Some(41),
            BuiltIn::Equal53 => Some(53),
            BuiltIn::Just5Limit | BuiltIn::Just7Limit => None,
        }
    }

    /// The ratios of a just set, or `None` for equal divisions.
    #[inline]
    pub const fn ratios(self) -> Option<&'static [(u32, u32)]> {
        match self {
            BuiltIn::Just5Limit => Some(&JUST_5_LIMIT),
            BuiltIn::Just7Limit => Some(&JUST_7_LIMIT),
            _ => None,
        }
    }

    /// The tuning itself.
    #[inline]
    pub fn tuning(self) -> Tuning {
        if let Some(divisions) = self.divisions() {
            return Tuning::equal_unchecked(divisions, OCTAVE_CENTS);
        }
        // Each just set is a valid table, which a test checks, so the
        // fallback is never taken.
        self.ratios().and_then(Tuning::just).unwrap_or(Tuning::EQUAL_12)
    }
}

#[cfg(test)]
mod tests;
