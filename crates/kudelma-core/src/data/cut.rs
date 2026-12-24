//! What did not fit when module data was cut to its limits.

use std::fmt;

/// What was left out of a value, or limited, to make it fit
/// (`docs/design/module-data.md`, In the patch file).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cut {
    /// The curve had fewer than two points, so it becomes the slot's default.
    pub short: bool,
    /// The imported tuning could not be read, so the slot is empty and 12
    /// equal plays. Nothing of it can be cut to fit.
    pub tuning_refused: bool,
    /// Curve points left out.
    pub points: usize,
    /// Curve markers left out.
    pub markers: usize,
    /// Pattern lanes left out.
    pub lanes: usize,
    /// Pattern steps left out.
    pub steps: usize,
    /// Pattern steps that are there, and lost a part.
    pub changed: usize,
    /// Notes left out.
    pub notes: usize,
    /// Numbers moved into their range, and points moved to where the slot
    /// needs them.
    pub limited: usize,
    /// Characters of a text left out.
    pub characters: usize,
}

impl Cut {
    /// True when everything fitted.
    pub fn is_nothing(&self) -> bool {
        *self == Self::default()
    }

    /// `value` moved into `min` to `max`, counted when that changed it. A
    /// value that is not a number becomes 0, and then moves into the range.
    pub(crate) fn limit(&mut self, value: f32, min: f32, max: f32) -> f32 {
        let finite = if value.is_nan() { 0.0 } else { value };
        let limited = finite.clamp(min, max);
        if value != limited {
            self.limited += 1;
        }
        limited
    }
}

/// Both cuts together.
impl std::ops::Add for Cut {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            short: self.short || other.short,
            tuning_refused: self.tuning_refused || other.tuning_refused,
            points: self.points + other.points,
            markers: self.markers + other.markers,
            lanes: self.lanes + other.lanes,
            steps: self.steps + other.steps,
            changed: self.changed + other.changed,
            notes: self.notes + other.notes,
            limited: self.limited + other.limited,
            characters: self.characters + other.characters,
        }
    }
}

/// The words the player reads: `3 steps were left out, 1 value was limited`.
impl fmt::Display for Cut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts = [
            (self.points, "point", "left out"),
            (self.markers, "marker", "left out"),
            (self.lanes, "lane", "left out"),
            (self.steps, "step", "left out"),
            (self.changed, "step", "changed"),
            (self.notes, "note", "left out"),
            (self.limited, "value", "limited"),
            (self.characters, "character", "left out"),
        ];
        let mut between = "";
        if self.short {
            f.write_str("the curve had fewer than 2 points, so the default is used")?;
            between = ", ";
        }
        if self.tuning_refused {
            write!(f, "{between}the imported tuning could not be read, so 12 equal plays")?;
            between = ", ";
        }
        for (count, what, how) in parts.into_iter().filter(|(count, ..)| *count > 0) {
            let (s, were) = if count == 1 { ("", "was") } else { ("s", "were") };
            write!(f, "{between}{count} {what}{s} {were} {how}")?;
            between = ", ";
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
