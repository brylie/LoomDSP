//! What a response curve reads from its module: its levels or phase, its
//! peaks, its axis, and a handle that stands on it (module-faces.md, The
//! curve's points, The phase axis, A handle on a distance).

/// What a response curve is drawn for, beside the module's own parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResponseContext<'a> {
    /// The engine's sample rate, in Hz.
    pub sample_rate: f32,
    /// The patch's tuning and its scale in force, for a face that
    /// `follows_scale`; twelve equal steps, all of them in, for the rest.
    pub scale: crate::ScaleView<'a>,
}

impl From<f32> for ResponseContext<'static> {
    /// At a sample rate, in a patch with no scale of its own.
    fn from(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            scale: crate::ScaleView {
                tuning: &crate::scale::Tuning::EQUAL_12,
                scale: &crate::scale::Scale::CHROMATIC,
            },
        }
    }
}

/// The magnitude of one response of a module, in dB: the module's parameter
/// values, the response's index in [`crate::FaceDraw::ResponseCurve::responses`], a
/// frequency in Hz, and the sample rate. It runs on the control thread when
/// a parameter changes, never on the audio thread. NaN means the response is
/// not there in the module's mode, as Crossover's mid band with two bands,
/// so the face does not draw it.
pub type Magnitude = fn(&[f32], usize, f32, f32) -> f32;

/// Where a response curve has a peak narrower than its even points, in Hz:
/// the module's parameter values and what the curve is drawn for. The face puts a point
/// on each, so the peak is drawn to its full height, as Formant's are
/// (module-faces.md, The curve's points). It runs on the control thread,
/// with the magnitude.
pub type ResponsePeaks = fn(&[f32], &ResponseContext<'_>) -> Vec<f32>;

/// Where a response curve turns, in Hz, low to high: every peak and every
/// floor, by turns, of a curve that may have more of them than it has points,
/// as the Comb Filter's teeth. The module's parameter values and the sample
/// rate. The face draws each tooth that has room, and the line of the peaks
/// over a fill where they crowd (module-faces.md, A curve with many teeth).
/// It runs on the control thread, with the magnitude.
pub type ResponseTurns = fn(&[f32], f32) -> Vec<f32>;

/// The levels of a response at many places at once: the module's parameter
/// values, the response's index, the places in Hz, and what the curve is
/// drawn for. It
/// gives what the magnitude gives at each place, and runs on the control
/// thread (module-faces.md, The live curve).
pub type ResponseLevels = fn(&[f32], usize, &[f32], &ResponseContext<'_>) -> Vec<f32>;

/// Where a handle of a response curve stands when its parameter is no
/// frequency, as the Filter Bank's Spacing: at a frequency the parameter
/// sets together with others (module-faces.md, A handle on a distance).
#[derive(Debug, Clone, Copy)]
pub struct HandleStand {
    /// The handle's parameter, a handle's `along`.
    pub param: &'static str,
    /// Its place now.
    pub at: StandAt,
}

/// The mark a handle stands on, by its number, and its frequency in Hz, from
/// the module's parameter values and what the curve is drawn for: `None`
/// hides the handle. With a number, the mark a drag holds: it gives that one
/// again wherever it went, so the handle never moves to another mark under
/// the pointer. It runs on the control thread, with the magnitude.
pub type StandAt = fn(&[f32], &ResponseContext<'_>, Option<usize>) -> Option<(usize, f32)>;

/// What the axis up a response curve reads. One face has one kind, and its
/// name says which (module-faces.md, The phase axis).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResponseAxis {
    /// A level in dB, between these ends, bottom and top.
    Level([f32; 2]),
    /// A phase in cycles, from one cycle late at the bottom to 0 at the top,
    /// for a module that changes only the phase.
    Phase,
}

impl ResponseAxis {
    /// The axis's bottom and top, in its own unit.
    pub const fn range(self) -> [f32; 2] {
        match self {
            Self::Level(range) => range,
            Self::Phase => [-1.0, 0.0],
        }
    }
}
