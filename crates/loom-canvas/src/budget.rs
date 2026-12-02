//! The moving faces' shared frame budget (module-faces.md, rule 5;
//! ui-layer.md, section 3, rule 9).
//!
//! Moving faces share one tick of at most 30 fps and a fixed slice of each
//! frame, [`SLICE`]. A face's work is counted in units, the segments its
//! moving picture builds ([`Trace::units`](crate::Trace::units)). The host
//! times each canvas frame it builds and uploads, and counts every unit that
//! frame drew ([`CanvasFrame::units`](crate::CanvasFrame::units)), so the
//! budget knows what a unit costs on this machine ([`FrameBudget::measured`]).
//!
//! Each tick goes through the faces that have a new picture in priority
//! order: the focused face, then selected ones, then the rest by area. A
//! face whose cost fits in what is left of the slice draws its new picture.
//! One that does not skips the tick. Three misses in a row step it down to
//! 15 fps, three more to redrawing only on change, and while stepped down
//! it shows a "Simplified" mark. A second of ticks with room for it steps
//! it back up, one step at a time. Plain data, with the time passed in, so
//! a headless test drives it, and nothing here reads a clock.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The shared tick: at most 30 pictures a second for a moving face.
pub const TICK: Duration = Duration::from_micros(33_333);

/// The slice of each frame the moving faces share. It is set by
/// measurement (ui-layer.md, section 3, rule 9).
pub const SLICE: Duration = Duration::from_millis(4);

/// Misses in a row that step a face down.
const MISSES: u8 = 3;

/// Ticks in a row with room for a stepped-down face that step it back up:
/// one second at 30 fps.
const ROOM: u8 = 30;

/// The words on a stepped-down face, at its bottom right.
pub const SIMPLIFIED: &str = "Simplified";

/// The hover text of the [`SIMPLIFIED`] mark.
pub const SIMPLIFIED_WHY: &str = "Simplified to keep the frame rate.";

/// How often a moving face draws a new picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// On every tick it fits: up to 30 fps.
    #[default]
    Full,
    /// On every other tick: up to 15 fps.
    Half,
    /// Only when its still picture changed, such as a parameter.
    OnChange,
}

impl Pace {
    /// One step down.
    fn down(self) -> Self {
        match self {
            Self::Full => Self::Half,
            Self::Half | Self::OnChange => Self::OnChange,
        }
    }

    /// One step up.
    fn up(self) -> Self {
        match self {
            Self::Full | Self::Half => Self::Full,
            Self::OnChange => Self::Half,
        }
    }
}

/// A face with a new picture this tick, by module and widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    /// The face's module and widget.
    pub face: (u32, usize),
    /// The units its new picture builds.
    pub units: u32,
    /// True for the face that has the keyboard focus.
    pub focused: bool,
    /// True when its tile is selected.
    pub selected: bool,
    /// Its area on the canvas, for the order among the rest.
    pub area: f32,
    /// True when its still picture changed since the picture it shows, so a
    /// face that redraws only on change draws.
    pub changed: bool,
}

/// What the budget keeps for one face.
#[derive(Debug, Clone, Copy, Default)]
struct Kept {
    pace: Pace,
    /// Misses in a row.
    misses: u8,
    /// Ticks in a row with room, while stepped down.
    room: u8,
    /// At [`Pace::Half`], whether it sits this tick out.
    resting: bool,
}

/// The shared budget: each face's pace, the next tick, and what a unit
/// costs.
#[derive(Debug, Default)]
pub struct FrameBudget {
    faces: HashMap<(u32, usize), Kept>,
    /// When the next tick is due, after the first.
    next: Option<Instant>,
    /// What one unit costs, as a running mean of the frames measured.
    /// `None` before the first: then every face fits.
    unit: Option<Duration>,
}

impl FrameBudget {
    /// Notes a canvas frame that took `took` to build and upload and drew
    /// `units` units, so a unit's cost follows the machine and the patch.
    pub fn measured(&mut self, took: Duration, units: u32) {
        if units == 0 {
            return;
        }
        let now = took / units;
        self.unit = Some(match self.unit {
            Some(unit) => (unit * 3 + now) / 4,
            None => now,
        });
    }

    /// When the next tick is due: `None` before the first, which is due at
    /// once.
    pub fn next_tick(&self) -> Option<Instant> {
        self.next
    }

    /// Whether a tick is due at `now`.
    pub fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }

    /// One tick at `now`: which of `candidates` draw their new picture.
    /// The rest keep the picture they show. A face that is not among them
    /// keeps its pace for its next new picture; [`FrameBudget::retain`]
    /// forgets faces that left the screen.
    pub fn tick(&mut self, now: Instant, candidates: &[Candidate]) -> Vec<(u32, usize)> {
        self.next = Some(now + TICK);
        let mut order: Vec<&Candidate> = candidates.iter().collect();
        order.sort_by(|a, b| {
            (b.focused, b.selected)
                .cmp(&(a.focused, a.selected))
                .then(b.area.total_cmp(&a.area))
        });
        let unit = self.unit.unwrap_or_default();
        let mut left = SLICE;
        let mut drawn = Vec::new();
        for candidate in order {
            let kept = self.faces.entry(candidate.face).or_default();
            let cost = unit * candidate.units;
            if kept.pace == Pace::Half {
                kept.resting = !kept.resting;
                if kept.resting {
                    continue;
                }
            }
            if cost <= left {
                kept.misses = 0;
                if kept.pace != Pace::OnChange || candidate.changed {
                    left -= cost;
                    drawn.push(candidate.face);
                }
                if kept.pace != Pace::Full {
                    kept.room += 1;
                    if kept.room >= ROOM {
                        kept.pace = kept.pace.up();
                        kept.room = 0;
                    }
                }
            } else {
                kept.room = 0;
                kept.misses += 1;
                if kept.misses >= MISSES {
                    kept.pace = kept.pace.down();
                    kept.misses = 0;
                }
                if kept.pace == Pace::OnChange && candidate.changed {
                    drawn.push(candidate.face);
                }
            }
        }
        crate::stats::add(crate::stats::Counter::FaceDraws, drawn.len() as u64);
        crate::stats::add(
            crate::stats::Counter::FaceSkips,
            (candidates.len() - drawn.len()) as u64,
        );
        drawn
    }

    /// Forgets every face `keep` says no to, such as one off screen.
    pub fn retain(&mut self, mut keep: impl FnMut((u32, usize)) -> bool) {
        self.faces.retain(|face, _| keep(*face));
    }

    /// A face's pace.
    pub fn pace(&self, face: (u32, usize)) -> Pace {
        self.faces.get(&face).map_or(Pace::Full, |kept| kept.pace)
    }

    /// The faces stepped down, which show the "Simplified" mark.
    pub fn simplified(&self) -> impl Iterator<Item = (u32, usize)> + '_ {
        self.faces
            .iter()
            .filter(|(_, kept)| kept.pace != Pace::Full)
            .map(|(face, _)| *face)
    }
}

#[cfg(test)]
mod tests;
