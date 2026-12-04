//! Scales: a root and the set of pitch classes that are in.
//!
//! A scale names classes of a tuning, not pitches, so the same scale can be
//! read over any tuning. Its steps are its classes in order from the root
//! upward, going round at the period: in C major, step 0 is C and step 7 is
//! the C an octave up. Counting the steps of a scale from its root is the
//! ordinary reading of scale degrees (E. Aldwell and C. Schachter, *Harmony
//! and Voice Leading*), here made general to any number of classes, as for
//! equal divisions in W. A. Sethares, *Tuning, Timbre, Spectrum, Scale*, 2nd
//! edition, Springer, 2005.

use crate::MAX_CLASSES;

/// The most scales a [`ScaleSet`] holds.
pub const MAX_SCALES: usize = 8;

/// A root class and the set of classes that are in, as one bit per class:
/// bit `k` is class `k`. Classes are counted from class 0 of the tuning, not
/// from the root.
///
/// A scale does not know its tuning. The methods that take `count`, the
/// tuning's number of classes, ignore the bits from `count` up and read the
/// root as at most `count − 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scale {
    /// The root class, 0 to 63.
    root: u8,
    /// Bit `k` is set when class `k` is in.
    classes: u64,
}

impl Scale {
    /// Every class in, root 0: what a new Scale and tuning module holds.
    pub const CHROMATIC: Scale = Scale {
        root: 0,
        classes: u64::MAX,
    };

    /// A scale from its root and its bits. A root past 63 is read as 63.
    #[inline]
    pub const fn new(root: u8, classes: u64) -> Scale {
        let root = if root as usize >= MAX_CLASSES {
            (MAX_CLASSES - 1) as u8
        } else {
            root
        };
        Scale { root, classes }
    }

    /// A scale from its root and a list of classes. A class past 63 is left
    /// out, and a class listed twice is in once.
    #[inline]
    pub fn from_classes(root: u8, classes: &[usize]) -> Scale {
        let bits = classes
            .iter()
            .filter(|&&class| class < MAX_CLASSES)
            .fold(0u64, |bits, &class| bits | (1u64 << class));
        Scale::new(root, bits)
    }

    /// The root class.
    #[inline]
    pub const fn root(self) -> usize {
        self.root as usize
    }

    /// One bit per class, bit `k` for class `k`.
    #[inline]
    pub const fn bits(self) -> u64 {
        self.classes
    }

    /// True when `class` is in. A class past 63 never is.
    #[inline]
    pub const fn contains(self, class: usize) -> bool {
        class < MAX_CLASSES && self.classes & (1u64 << class) != 0
    }

    /// The scale over a tuning of `count` classes: the bits from `count` up
    /// cleared, and the root at most `count − 1`. A `count` past 64 is read
    /// as 64, and a `count` of 0 leaves no class in.
    #[inline]
    pub const fn fit(self, count: usize) -> Scale {
        let count = if count > MAX_CLASSES { MAX_CLASSES } else { count };
        if count == 0 {
            return Scale { root: 0, classes: 0 };
        }
        let mask = if count == MAX_CLASSES {
            u64::MAX
        } else {
            (1u64 << count) - 1
        };
        let root = if self.root as usize >= count {
            (count - 1) as u8
        } else {
            self.root
        };
        Scale {
            root,
            classes: self.classes & mask,
        }
    }

    /// How many classes are in, over a tuning of `count` classes.
    #[inline]
    pub const fn notes(self, count: usize) -> usize {
        self.fit(count).classes.count_ones() as usize
    }

    /// Step `n` of the scale over a tuning of `count` classes, as a class and
    /// an octave counted from the root's octave. Step 0 is the first class in
    /// at or above the root, so it is the root when the root is in. Steps go
    /// up from there and on into the next octave, and a negative `n` counts
    /// down. A class below the root is reached going round, so it is in the
    /// octave above: in A minor, step 2 is C in octave 1. An octave here is
    /// one period of the tuning. `None` when no class is in.
    #[inline]
    pub fn step(self, n: i32, count: usize) -> Option<(usize, i32)> {
        let scale = self.fit(count);
        let notes = scale.classes.count_ones() as i32;
        if notes == 0 {
            return None;
        }
        let count = count.min(MAX_CLASSES);
        let root = scale.root();
        let wanted = n.rem_euclid(notes);
        let octave = n.div_euclid(notes);
        let mut seen = 0;
        for offset in 0..count {
            let class = (root + offset) % count;
            if !scale.contains(class) {
                continue;
            }
            if seen == wanted {
                let wrapped = i32::from(class < root);
                return Some((class, octave + wrapped));
            }
            seen += 1;
        }
        None
    }
}

impl Default for Scale {
    /// Every class in, root 0.
    #[inline]
    fn default() -> Self {
        Scale::CHROMATIC
    }
}

/// One to eight scales, of which one is active at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScaleSet {
    /// The scales; only the first `count` are used.
    scales: [Scale; MAX_SCALES],
    /// How many scales are used, 1 to 8.
    count: u8,
}

impl ScaleSet {
    /// A set of the given scales. `None` unless there are 1 to 8.
    #[inline]
    pub fn new(scales: &[Scale]) -> Option<ScaleSet> {
        if scales.is_empty() || scales.len() > MAX_SCALES {
            return None;
        }
        let mut table = [Scale::CHROMATIC; MAX_SCALES];
        table[..scales.len()].copy_from_slice(scales);
        Some(ScaleSet {
            scales: table,
            count: scales.len() as u8,
        })
    }

    /// How many scales the set holds, 1 to 8.
    #[inline]
    pub const fn count(&self) -> usize {
        self.count as usize
    }

    /// The scales, from the first.
    #[inline]
    pub fn scales(&self) -> &[Scale] {
        &self.scales[..self.count()]
    }

    /// Scale `index`, counted from 0. An index past the last gives the last.
    #[inline]
    pub fn get(&self, index: usize) -> Scale {
        self.scales[index.min(self.count() - 1)]
    }
}

impl Default for ScaleSet {
    /// One scale, every class in, root 0.
    #[inline]
    fn default() -> Self {
        ScaleSet {
            scales: [Scale::CHROMATIC; MAX_SCALES],
            count: 1,
        }
    }
}

#[cfg(test)]
mod tests;
