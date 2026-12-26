//! What a sweep face needs from its module (module-faces.md, The sweep
//! face): the path its frequency takes, and the output that says where it
//! is now.

use super::FaceSpec;
use crate::descriptor::ModuleDescriptor;
use crate::signal::SignalType;

/// What a sweep face draws: a frequency that moves from a start to an end,
/// time across and frequency up.
#[derive(Debug, Clone, Copy)]
pub struct SweepDraw {
    /// The frequency in Hz at a place through the sweep, from 0 to 1, by the
    /// module's parameters. It only rises or only falls.
    pub path: fn(&[f32], f32) -> f32,
    /// The same for the curve not chosen, drawn faint, to compare.
    pub other: fn(&[f32], f32) -> f32,
    /// The axis's bottom and top, in Hz, on a logarithmic scale: the range
    /// of both handles' parameters.
    pub axis: [f32; 2],
    /// The pitch output that carries the frequency now, which the dot reads.
    pub now: &'static str,
    /// The phase input whose cable sets the place through the sweep.
    pub follows: &'static str,
    /// The parameter for how long a sweep takes, which sets nothing while
    /// [`Self::follows`] has a cable.
    pub time: &'static str,
    /// The parameter whose list picks the curve.
    pub curve: &'static str,
}

/// Equal by what a face names; the module's own functions do not compare.
impl PartialEq for SweepDraw {
    fn eq(&self, other: &Self) -> bool {
        self.axis == other.axis
            && self.now == other.now
            && self.follows == other.follows
            && self.time == other.time
            && self.curve == other.curve
    }
}

impl SweepDraw {
    /// Checks the face against its module: an axis that runs up, a pitch
    /// output, a phase input, its two other parameters, and two handles that
    /// move up and down over the whole axis.
    pub(crate) fn check(&self, d: &ModuleDescriptor, face: &FaceSpec) -> Result<(), String> {
        let [low, high] = self.axis;
        if !(low.is_finite() && high.is_finite() && 0.0 < low && low < high) {
            return Err("a sweep face's axis starts above 0 Hz and runs up".to_string());
        }
        let has = |name: &str| d.params.iter().any(|p| p.name == name);
        if !d
            .outputs
            .iter()
            .any(|p| p.name == self.now && p.signal == SignalType::Pitch)
        {
            return Err(format!("sweep now `{}`: no such pitch output", self.now));
        }
        if d.input_index(self.follows).is_none() {
            return Err(format!("sweep follows `{}`: no such input", self.follows));
        }
        for name in [self.time, self.curve] {
            if !has(name) {
                return Err(format!("sweep face: no parameter `{name}`"));
            }
        }
        let spans = |name: &str| {
            d.params
                .iter()
                .any(|p| p.name == name && p.unit == "Hz" && [p.min, p.max] == self.axis)
        };
        match face.handles {
            [start, end] if start.level && end.level && spans(start.along) && spans(end.along) => Ok(()),
            _ => Err("a sweep face has two level handles, each over its whole axis".to_string()),
        }
    }
}
