//! Pattern data: lanes of steps (`docs/design/module-data.md`, Patterns and
//! Chords).

use super::Cut;
use crate::descriptor::{LaneKind, PatternSpec};

mod chord;
pub use chord::{Chord, ChordEntry, ChordRoot, ChordShape, NoteName};

/// One step of a lane that is not a chord lane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Whether the gate is on.
    pub on: bool,
    /// The value, from 0 to 1.
    pub value: f32,
    /// How likely the step plays, from 0 to 1.
    pub chance: f32,
    /// How many equal parts the step has, from 1 to 4.
    pub repeat: u8,
    /// Whether the step is accented.
    pub accent: bool,
}

impl Step {
    /// The step that a lane holds where it lists none.
    pub const DEFAULT: Self = Self {
        on: false,
        value: 0.0,
        chance: 1.0,
        repeat: 1,
        accent: false,
    };

    /// Most parts a step has.
    pub const MAX_REPEAT: u8 = 4;

    /// The step with every number in its range.
    fn limited(self, cut: &mut Cut) -> Self {
        Self {
            value: cut.limit(self.value, 0.0, 1.0),
            chance: cut.limit(self.chance, 0.0, 1.0),
            repeat: cut.limit(f32::from(self.repeat), 1.0, f32::from(Self::MAX_REPEAT)) as u8,
            ..self
        }
    }
}

impl Default for Step {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// One lane of a [`Pattern`]. Steps past the end of the list are at their
/// default.
#[derive(Debug, Clone, PartialEq)]
pub enum Lane {
    /// Gates and values. The module says which of them play.
    Steps(Vec<Step>),
    /// At most one entry in each step: a chord or a Rest. `None` is an empty
    /// step, which goes on with the entry before it.
    Chords(Vec<Option<ChordEntry>>),
}

impl Lane {
    /// A lane with no step set.
    const EMPTY: Self = Self::Steps(Vec::new());

    /// True when no step is set. Such a lane fits a slot of either variant.
    fn is_empty(&self) -> bool {
        match self {
            Self::Steps(steps) => steps.is_empty(),
            Self::Chords(chords) => chords.is_empty(),
        }
    }

    /// True when a step is not at its default, in a lane that was not trimmed.
    fn holds_anything(&self) -> bool {
        match self {
            Self::Steps(steps) => steps.iter().any(|step| *step != Step::DEFAULT),
            Self::Chords(chords) => chords.iter().any(Option::is_some),
        }
    }

    /// Takes the steps at their default off the end.
    fn trim(&mut self) {
        fn trim<T: PartialEq>(steps: &mut Vec<T>, default: &T) {
            let kept = steps
                .iter()
                .rposition(|step| step != default)
                .map_or(0, |last| last + 1);
            steps.truncate(kept);
            // A short lane takes no more memory than its steps.
            steps.shrink_to_fit();
        }
        match self {
            Self::Steps(steps) => trim(steps, &Step::DEFAULT),
            Self::Chords(chords) => trim(chords, &None),
        }
        if self.is_empty() {
            *self = Self::EMPTY;
        }
    }

    /// Takes what is past `steps` off the end, and counts what was set there.
    fn cut_to(&mut self, steps: usize, cut: &mut Cut) {
        match self {
            Self::Steps(list) => {
                let past = list.iter().skip(steps);
                cut.steps += past.filter(|step| **step != Step::DEFAULT).count();
                list.truncate(steps);
            }
            Self::Chords(list) => {
                cut.steps += list.iter().skip(steps).flatten().count();
                list.truncate(steps);
            }
        }
    }
}

/// Lanes of steps. Every number in it is in range, so a module can read it
/// without a check.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pattern {
    /// Lanes and steps at their default are left off the end, so one value
    /// stands for each pattern.
    lanes: Vec<Lane>,
    /// The names of roots and shapes this build does not know, in the order
    /// the chords hold them.
    names: Vec<String>,
}

impl Pattern {
    /// Most lanes a pattern has.
    pub const MAX_LANES: usize = 8;

    /// Most steps a lane has.
    pub const MAX_STEPS: usize = 64;

    /// The pattern with nothing set.
    pub const fn empty() -> Self {
        Self {
            lanes: Vec::new(),
            names: Vec::new(),
        }
    }

    /// The pattern of `lanes`, cut to fit, with what that changed. Control
    /// thread only, as it allocates. `names` are the names that the chords in
    /// `lanes` use, as [`ChordRoot::Unknown`] and [`ChordShape::Unknown`] number
    /// them.
    pub fn new(mut lanes: Vec<Lane>, names: Vec<String>) -> (Self, Cut) {
        let past = lanes.iter().skip(Self::MAX_LANES);
        let mut cut = Cut {
            lanes: past.filter(|lane| lane.holds_anything()).count(),
            ..Cut::default()
        };
        lanes.truncate(Self::MAX_LANES);
        for lane in &mut lanes {
            lane.cut_to(Self::MAX_STEPS, &mut cut);
            match lane {
                Lane::Steps(steps) => steps.iter_mut().for_each(|step| *step = step.limited(&mut cut)),
                Lane::Chords(chords) => {
                    let set = chords.iter_mut().flatten();
                    set.for_each(|entry| *entry = entry.limited(&mut cut));
                }
            }
        }
        (Self { lanes, names }.tidied(), cut)
    }

    /// The gates of `lanes` on, at each number listed.
    pub(crate) fn gates(lanes: &[&[usize]]) -> Self {
        let lane = |on: &&[usize]| {
            let steps = on.iter().max().map_or(0, |last| last + 1);
            let step = |step| Step {
                on: on.contains(&step),
                ..Step::DEFAULT
            };
            Lane::Steps((0..steps).map(step).collect())
        };
        Self::new(lanes.iter().map(lane).collect(), Vec::new()).0
    }

    /// The values of `lanes`, each from its first step on.
    pub(crate) fn values(lanes: &[&[f32]]) -> Self {
        let step = |&value: &f32| Step { value, ..Step::DEFAULT };
        let lane = |values: &&[f32]| Lane::Steps(values.iter().map(step).collect());
        Self::new(lanes.iter().map(lane).collect(), Vec::new()).0
    }

    /// The lanes that are not at their default, and those before them.
    pub fn lanes(&self) -> &[Lane] {
        &self.lanes
    }

    /// Step `step` of lane `lane`. A chord lane's steps are at their default.
    #[inline]
    pub fn step(&self, lane: usize, step: usize) -> Step {
        match self.lanes.get(lane) {
            Some(Lane::Steps(steps)) => steps.get(step).copied().unwrap_or(Step::DEFAULT),
            _ => Step::DEFAULT,
        }
    }

    /// The entry in step `step` of lane `lane`: a chord or a Rest. `None` for
    /// an empty step.
    #[inline]
    pub fn chord(&self, lane: usize, step: usize) -> Option<ChordEntry> {
        match self.lanes.get(lane) {
            Some(Lane::Chords(chords)) => *chords.get(step)?,
            _ => None,
        }
    }

    /// The entry step `step` of chord lane `lane` plays: its own, or the
    /// last one at or before it, wrapping round the lane's `steps` steps. A
    /// Rest is an entry. A chord this build does not know is passed over, so
    /// it plays as a Continue step. `None` when the lane has no entry. A step
    /// past `steps` is the last step. Pure, and searches at most
    /// [`Self::MAX_STEPS`] steps with no allocation, so the audio thread may
    /// call it (p2-modules.md, The chord picker).
    #[inline]
    pub fn chord_entry_at(&self, lane: usize, step: usize, steps: usize) -> Option<ChordEntry> {
        let steps = steps.clamp(1, Self::MAX_STEPS);
        let step = step.min(steps - 1);
        (0..steps)
            .map(|back| (step + steps - back) % steps)
            .find_map(|at| self.chord(lane, at).filter(|entry| !entry.is_unknown()))
    }

    /// The name a chord holds that this build does not know.
    pub fn name(&self, number: u16) -> &str {
        self.names.get(usize::from(number)).map_or("", String::as_str)
    }

    /// This pattern with another step. `None` when there is no such step, or
    /// the lane holds chords. Control thread only, as it allocates.
    pub fn with_step(&self, lane: usize, step: usize, value: Step) -> Option<Self> {
        self.with_steps(lane, &[(step, value)])
    }

    /// This pattern with many steps of one lane changed at once, as a drag
    /// across a step grid changes them: one copy, however many cells. Each
    /// change is a step number and its new value, and a later change of one
    /// step wins. `None` when a step does not exist or the lane holds
    /// chords, and then nothing changes. Control thread only, as it
    /// allocates.
    pub fn with_steps(&self, lane: usize, changes: &[(usize, Step)]) -> Option<Self> {
        if changes.iter().any(|&(step, _)| step >= Self::MAX_STEPS) {
            return None;
        }
        let last = changes.iter().map(|&(step, _)| step).max().unwrap_or(0);
        self.with(lane, last, |lane| {
            let Lane::Steps(steps) = lane else { return false };
            let count = steps.len().max(last + 1);
            steps.resize(count, Step::DEFAULT);
            for &(step, value) in changes {
                steps[step] = value.limited(&mut Cut::default());
            }
            true
        })
    }

    /// This pattern with another entry, a chord or a Rest, or none, in a step.
    /// `None` when there is no such step, or the lane holds gates or values.
    /// A root or a shape this build does not know must be one this pattern
    /// holds. Control thread only, as it allocates.
    pub fn with_chord(&self, lane: usize, step: usize, chord: Option<ChordEntry>) -> Option<Self> {
        self.with(lane, step, |lane| {
            if lane.is_empty() {
                *lane = Lane::Chords(Vec::new());
            }
            let Lane::Chords(chords) = lane else { return false };
            let count = chords.len().max(step + 1);
            chords.resize(count, None);
            chords[step] = chord.map(|entry| entry.limited(&mut Cut::default()));
            true
        })
    }

    /// This pattern with step `step` of a chord lane taken out, and every
    /// later entry one step earlier. A lane that ends before `step` stays as
    /// it is. `None` when there is no such step, or the lane holds gates or
    /// values. Control thread only, as it allocates.
    pub fn without_chord_step(&self, lane: usize, step: usize) -> Option<Self> {
        self.with(lane, step, |lane| {
            match lane {
                Lane::Chords(chords) if step < chords.len() => {
                    chords.remove(step);
                }
                Lane::Chords(_) => {}
                other => return other.is_empty(),
            }
            true
        })
    }

    /// This pattern with lane `lane` as `edit` leaves it.
    fn with(&self, lane: usize, step: usize, edit: impl FnOnce(&mut Lane) -> bool) -> Option<Self> {
        if lane >= Self::MAX_LANES || step >= Self::MAX_STEPS {
            return None;
        }
        let mut pattern = self.clone();
        let count = pattern.lanes.len().max(lane + 1);
        pattern.lanes.resize(count, Lane::EMPTY);
        edit(&mut pattern.lanes[lane]).then(|| pattern.tidied())
    }

    /// This pattern as one value stands for it: with nothing at its default on
    /// the end, and only the names its chords use.
    fn tidied(mut self) -> Self {
        for lane in &mut self.lanes {
            lane.trim();
        }
        let kept = self.lanes.iter().rposition(|lane| !lane.is_empty());
        self.lanes.truncate(kept.map_or(0, |last| last + 1));
        let mut names: Vec<String> = Vec::new();
        for lane in &mut self.lanes {
            let Lane::Chords(chords) = lane else { continue };
            for entry in chords.iter_mut().flatten() {
                for number in entry.unknown_names() {
                    let name = self.names.get(usize::from(*number)).cloned().unwrap_or_default();
                    let place = names.iter().position(|known| *known == name);
                    let place = place.unwrap_or_else(|| {
                        names.push(name);
                        names.len() - 1
                    });
                    // At most two for each of 512 steps.
                    *number = place as u16;
                }
            }
        }
        self.names = names;
        self
    }

    /// Whether each lane is of the variant that a slot with `spec` holds there.
    pub(crate) fn has_lanes_of(&self, spec: &PatternSpec) -> bool {
        self.lanes.iter().zip(spec.lanes).all(|(lane, kind)| {
            let chords = matches!(lane, Lane::Chords(_));
            lane.is_empty() || chords == (*kind == LaneKind::Chords)
        })
    }

    /// This pattern as a slot with `spec` needs it, with what that changed, or
    /// `None` when it fits as it is. Its lanes must be of the slot's variants.
    pub(crate) fn fitted(&self, spec: &PatternSpec) -> Option<(Self, Cut)> {
        let mut cut = Cut::default();
        let mut pattern = self.clone();
        let past = pattern.lanes.iter().skip(spec.lanes.len());
        cut.lanes = past.filter(|lane| !lane.is_empty()).count();
        pattern.lanes.truncate(spec.lanes.len());
        for (lane, kind) in pattern.lanes.iter_mut().zip(spec.lanes) {
            lane.cut_to(spec.steps, &mut cut);
            let Lane::Steps(steps) = lane else { continue };
            for step in steps {
                let mut kept = *step;
                kept.on &= *kind != LaneKind::Values;
                if *kind == LaneKind::Gates {
                    kept.value = 0.0;
                }
                if !spec.attributes {
                    kept = Step {
                        on: kept.on,
                        value: kept.value,
                        ..Step::DEFAULT
                    };
                }
                if kept != *step {
                    if kept == Step::DEFAULT {
                        cut.steps += 1;
                    } else {
                        cut.changed += 1;
                    }
                    *step = kept;
                }
            }
        }
        (!cut.is_nothing()).then(|| (pattern.tidied(), cut))
    }
}

#[cfg(test)]
mod tests;
