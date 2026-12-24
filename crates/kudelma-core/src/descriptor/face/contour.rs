//! The contour form of the Transfer curve archetype: the shape a gate
//! starts, laid out on a time axis, with a handle at each stage's corner
//! and a dot where voice 1 is (module-faces.md, The contour form). Plain
//! data and arithmetic with no allocation, so the app and the tests share
//! one picture of the shape.

use kudelma_dsp::envelope::fall;

/// Most stages one contour has: delay, attack, hold, decay, the plateau or
/// one looped cycle of three, and release.
pub const CONTOUR_STAGES: usize = 9;

/// The share of the axis a sustain plateau takes, whatever the times
/// (module-faces.md, The contour form, The axis).
pub const PLATEAU_SHARE: f32 = 0.25;

/// A stage of a contour, as the module's display value `place` numbers it:
/// the stage's number plus how far through it the envelope is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContourPart {
    /// The wait before the attack.
    Delay = 1,
    /// The rise to 1.
    Attack = 2,
    /// The stay at 1.
    Hold = 3,
    /// The fall to the sustain level.
    Decay = 4,
    /// The held level while the gate is high: the plateau.
    Sustain = 5,
    /// The fall to 0 after the gate closes.
    Release = 6,
}

impl ContourPart {
    /// The part numbered `number` in the `place` display value, if any: 0
    /// is idle, which has none.
    pub const fn from_number(number: u32) -> Option<Self> {
        Some(match number {
            1 => Self::Delay,
            2 => Self::Attack,
            3 => Self::Hold,
            4 => Self::Decay,
            5 => Self::Sustain,
            6 => Self::Release,
            _ => return None,
        })
    }

    /// The word a screen reader hears for it: "Voice 1: decay."
    pub const fn word(self) -> &'static str {
        match self {
            Self::Delay => "delay",
            Self::Attack => "attack",
            Self::Hold => "hold",
            Self::Decay => "decay",
            Self::Sustain => "sustain",
            Self::Release => "release",
        }
    }
}

/// One stage of the drawn shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContourStage {
    /// Which stage it is.
    pub part: ContourPart,
    /// How long it lasts, in seconds. The plateau's is ignored: it takes
    /// `PLATEAU_SHARE` of the axis.
    pub seconds: f32,
    /// The level it starts at, from 0 to 1.
    pub from: f32,
    /// The level it ends at.
    pub to: f32,
    /// True for a timed stage the Curve parameter bends.
    pub bends: bool,
    /// True for a stage of a looped cycle, drawn after the first: the
    /// handles and the dot stand on the first stage of their part.
    pub again: bool,
}

impl ContourStage {
    /// A stage of `seconds` from `from` to `to`, bent when `bends`.
    pub const fn new(part: ContourPart, seconds: f32, from: f32, to: f32, bends: bool) -> Self {
        Self {
            part,
            seconds,
            from,
            to,
            bends,
            again: false,
        }
    }
}

/// A contour: the stages a module's parameters give, in the order they run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contour {
    stages: [ContourStage; CONTOUR_STAGES],
    count: usize,
    /// The bend of each timed stage, from `kudelma_dsp::envelope::power`.
    pub power: f32,
}

/// Where each stage lies on the axis, from 0 at the left to 1 at the right:
/// the start of each stage, and the end of the last.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContourAxis {
    /// The seconds the timed stages span across the axis's timed share.
    pub seconds: f32,
    starts: [f32; CONTOUR_STAGES + 1],
}

impl Contour {
    /// An empty contour with the bend `power`.
    pub const fn new(power: f32) -> Self {
        Self {
            stages: [ContourStage::new(ContourPart::Delay, 0.0, 0.0, 0.0, false); CONTOUR_STAGES],
            count: 0,
            power,
        }
    }

    /// Adds `stage` at the end; a stage past the most is dropped.
    pub fn push(&mut self, stage: ContourStage) {
        if let Some(slot) = self.stages.get_mut(self.count) {
            *slot = stage;
            self.count += 1;
        }
    }

    /// Its stages, in order.
    pub fn stages(&self) -> &[ContourStage] {
        &self.stages[..self.count]
    }

    /// True when it has a sustain plateau.
    pub fn has_plateau(&self) -> bool {
        self.stages().iter().any(|s| s.part == ContourPart::Sustain)
    }

    /// The seconds its timed stages last: what the axis spans, less the
    /// plateau's share.
    pub fn seconds(&self) -> f32 {
        let timed = self.stages().iter().filter(|s| s.part != ContourPart::Sustain);
        timed.map(|s| s.seconds.max(0.0)).sum()
    }

    /// Its axis, spanning `seconds` of timed stages: its own
    /// [`Contour::seconds`], or the span the face held when a drag began
    /// (module-faces.md, The contour form, The axis holds still during a
    /// drag). A contour of no time at all spreads its stages evenly.
    pub fn axis(&self, seconds: f32) -> ContourAxis {
        let plateau = if self.has_plateau() { PLATEAU_SHARE } else { 0.0 };
        let timed_share = 1.0 - plateau;
        let mut starts = [0.0; CONTOUR_STAGES + 1];
        let mut at = 0.0;
        for (i, stage) in self.stages().iter().enumerate() {
            starts[i] = at;
            at += if stage.part == ContourPart::Sustain {
                plateau
            } else if seconds > 0.0 {
                stage.seconds.max(0.0) / seconds * timed_share
            } else {
                0.0
            };
        }
        starts[self.count] = at;
        ContourAxis { seconds, starts }
    }

    /// The level of stage `index` at `x` through it, from 0 to 1.
    pub fn level_in(&self, index: usize, x: f32) -> f32 {
        let Some(stage) = self.stages().get(index) else {
            return 0.0;
        };
        let x = x.clamp(0.0, 1.0);
        // A rise and a fall both go `1 - fall` of their way, as the sound's
        // attack and decay do (`kudelma_dsp::envelope`).
        let gone = if stage.bends { 1.0 - fall(x, self.power) } else { x };
        stage.from + (stage.to - stage.from) * gone
    }

    /// The first stage of `part` that is not a looped repeat.
    fn first(&self, part: ContourPart) -> Option<usize> {
        self.stages().iter().position(|s| s.part == part && !s.again)
    }

    /// Where the handle of `part` stands, `[x, y]` from 0 to 1: at the end
    /// of its stage, or for the sustain at the middle of the plateau, at its
    /// level. A contour with no plateau puts the sustain at the decay's end.
    pub fn handle(&self, axis: &ContourAxis, part: ContourPart) -> Option<[f32; 2]> {
        if part == ContourPart::Sustain
            && let Some(i) = self.first(ContourPart::Sustain)
        {
            let x = (axis.starts[i] + axis.starts[i + 1]) * 0.5;
            return Some([x, self.stages[i].from]);
        }
        let part = if part == ContourPart::Sustain {
            ContourPart::Decay
        } else {
            part
        };
        let i = self.first(part)?;
        Some([axis.starts[i + 1], self.stages[i].to])
    }

    /// Where the dot for `place` stands, `[x, y]` from 0 to 1: on the first
    /// stage of its part, `progress` of the way through it. `None` at idle
    /// or for a stage the contour does not draw.
    pub fn dot(&self, axis: &ContourAxis, place: f32) -> Option<[f32; 2]> {
        if !place.is_finite() || place < 1.0 {
            return None;
        }
        let part = ContourPart::from_number(place as u32)?;
        let progress = place.fract();
        let i = self.first(part)?;
        let x = axis.starts[i] + (axis.starts[i + 1] - axis.starts[i]) * progress;
        Some([x, self.level_in(i, progress)])
    }

    /// Points along the whole shape, `[x, y]` from 0 to 1, left to right:
    /// `per_stage` points across each stage with width, and its corners.
    pub fn points(&self, axis: &ContourAxis, per_stage: usize, out: &mut Vec<[f32; 2]>) {
        let per_stage = per_stage.max(1);
        for (i, stage) in self.stages().iter().enumerate() {
            let (a, b) = (axis.starts[i], axis.starts[i + 1]);
            let steps = if stage.bends && b > a { per_stage } else { 1 };
            for k in 0..=steps {
                let x = k as f32 / steps as f32;
                out.push([a + (b - a) * x, self.level_in(i, x)]);
            }
        }
    }
}

impl ContourAxis {
    /// Where stage `index` starts on the axis, from 0 to 1.
    pub fn start(&self, index: usize) -> f32 {
        self.starts.get(index).copied().unwrap_or(1.0)
    }
}

#[cfg(test)]
mod tests;
