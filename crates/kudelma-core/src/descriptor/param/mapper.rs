//! A control position mapped to a parameter's value, with the one logarithm
//! a mapping needs taken once ([`ParamSpec::mapper`]).

use super::*;

/// Maps a control's position to a parameter's value, as
/// [`ParamSpec::denormalize`] does. Made by [`ParamSpec::mapper`], which takes the
/// one logarithm a mapping needs, so each sample pays for one power only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamMapper {
    /// The parameter, with the bounds of its selected range.
    pub(super) spec: ParamSpec,
    /// Where a decibel or time mapping's curve starts: in dB for a decibel
    /// one, in seconds for a time one. `None` for the other mappings, and
    /// for a narrowed range mapped linearly (`ParamSpec::decibel_low`,
    /// `ParamSpec::time_low`).
    pub(super) low: Option<f32>,
    /// The whole travel: in the parameter's units for a linear mapping or a
    /// narrowed range mapped linearly, in octaves for a logarithmic one and a
    /// time one (from where its curve starts), and in dB for a decibel one.
    /// Octaves need the double precision: a rounding step there is multiplied
    /// by the value, so a wide range in single precision is off by more than a
    /// millionth. The others hold an `f32` exactly.
    pub(super) span: f64,
}

impl ParamMapper {
    /// The parameter it maps, with the bounds of its selected range.
    #[inline]
    pub fn spec(&self) -> &ParamSpec {
        &self.spec
    }

    /// The value at `position`. See [`ParamSpec::denormalize`].
    #[inline]
    pub fn denormalize(&self, position: f32) -> f32 {
        let spec = &self.spec;
        if position.is_nan() {
            return spec.default;
        }
        let t = position.clamp(0.0, 1.0);
        let value = match spec.options.mapping {
            ParamMapping::Linear => spec.min + t * self.span as f32,
            // The ends of the travel are exactly the bounds, with no rounding
            // from going through octaves or dB and back.
            ParamMapping::Logarithmic if t == 0.0 => spec.min,
            ParamMapping::Logarithmic if t == 1.0 => spec.max,
            ParamMapping::Logarithmic => spec.min * kudelma_dsp::exact::exp2_wide(f64::from(t) * self.span),
            ParamMapping::Decibels { .. } | ParamMapping::Time { .. } if t == 0.0 => spec.min,
            ParamMapping::Decibels { .. } | ParamMapping::Time { .. } if t == 1.0 => spec.max,
            ParamMapping::Decibels { .. } => match self.low {
                Some(low) => db_to_gain(low + t * self.span as f32),
                None => spec.min + t * self.span as f32,
            },
            ParamMapping::Time { .. } => match self.low {
                Some(low) => low * kudelma_dsp::exact::exp2_wide(f64::from(t) * self.span),
                None => spec.min + t * self.span as f32,
            },
            ParamMapping::Fader if t == 1.0 => spec.max,
            ParamMapping::Fader => fader_gain(t, spec.max),
        };
        spec.clamp(value)
    }
}
