//! What a pitch line is worked out from and what it holds (module-faces.md,
//! The pitch line): the notes of the scale as ticks on an axis of pitch, and
//! what the module does to the pitch that arrives.
//!
//! A module works these out from the functions its `process` runs, so the
//! picture is the sound. They run on the control thread and may allocate.

use crate::scale::{Scale, Tuning};

/// What a pitch line needs from its module.
#[derive(Debug, Clone, Copy)]
pub struct PitchLineDraw {
    /// The input whose pitch it draws.
    pub input: &'static str,
    /// The output whose pitch it draws.
    pub output: &'static str,
    /// The data slot of the module's own scale, on a module that has one.
    pub own_scale: Option<&'static str>,
    /// What it draws and says.
    pub line: fn(&PitchLineInput<'_>) -> PitchLine,
}

/// What a pitch line is worked out from. A pitch is in Kudelma's units, 0.1
/// an octave with 0 at middle C.
#[derive(Debug, Clone, Copy)]
pub struct PitchLineInput<'a> {
    /// The module's parameters as they are now, in the descriptor's order.
    pub params: &'a [f32],
    /// The patch's tuning.
    pub tuning: &'a Tuning,
    /// The patch's active scale.
    pub patch_scale: Scale,
    /// The module's own scale, used when its `scale` setting says so.
    pub own_scale: Scale,
    /// The pitches at the two ends of the axis.
    pub range: [f32; 2],
    /// The pitch at the input, or `None` before one arrives.
    pub input: Option<f32>,
    /// The pitch at the output, or `None` before one arrives.
    pub output: Option<f32>,
}

impl PitchLineInput<'_> {
    /// The scale the module follows, its own when `own` says so, fitted to
    /// the tuning.
    pub fn scale(&self, own: bool) -> Scale {
        let scale = if own { self.own_scale } else { self.patch_scale };
        scale.fit(self.tuning.count())
    }

    /// The pitches at the input and the output, once both have arrived.
    pub fn both(&self) -> Option<(f32, f32)> {
        let finite = |pitch: Option<f32>| pitch.filter(|pitch| pitch.is_finite());
        finite(self.input).zip(finite(self.output))
    }
}

/// What a pitch line draws and says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PitchLine {
    /// The scale's notes inside the axis, from the lowest.
    pub notes: Vec<f32>,
    /// How far the input must go before the output moves to the next note.
    pub threshold: Option<f32>,
    /// How the input's dot meets the output's.
    pub join: PitchJoin,
    /// The two pitches either side of the output, lower first.
    pub pair: Option<[f32; 2]>,
    /// Its live sentences.
    pub words: Vec<String>,
}

/// How a pitch line's input meets its output.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PitchJoin {
    /// The input stands over the line and drops to the output.
    #[default]
    Drop,
    /// The input stands over the line, and the output waits.
    Wait,
    /// The input is on the line, and an arrow walks to the output.
    Walk,
}
