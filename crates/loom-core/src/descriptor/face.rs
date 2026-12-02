//! A module face: a picture of what the module does with its settings and
//! signals, placed on its panel as one widget (ADR-0053, ADR-0013). Plain
//! static data, like [`PortSpec`](super::PortSpec) and
//! [`ParamSpec`](super::ParamSpec). Spec: `docs/design/module-faces.md`, A
//! face as a panel widget.

/// Which of the face archetypes a face is. The others join as they are
/// built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FaceKind {
    /// Magnitude on a log-frequency axis, with handles for the frequencies a
    /// module sets (module-faces.md, The response curve's handle).
    ResponseCurve,
}

impl FaceKind {
    /// The words a screen reader hears for the kind, after the module's
    /// name: "SVF response curve" (module-faces.md, rule 2).
    pub const fn words(self) -> &'static str {
        match self {
            Self::ResponseCurve => "response curve",
        }
    }
}

/// One face: its archetype, its handles, the display values it reads, and
/// what its archetype needs from the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceSpec {
    /// The archetype.
    pub kind: FaceKind,
    /// Handles that edit the module's parameters, each with a knob twin on
    /// the same panel (module-faces.md, rule 1).
    pub handles: &'static [Handle],
    /// The display values it shows: only what no port carries.
    pub reads: &'static [&'static str],
    /// The choice parameter that is the module's mode, if it has one: the
    /// face's name ends with its choice, and its picture follows it
    /// (module-faces.md, Modes).
    pub mode: Option<&'static str>,
    /// What it draws, and what it needs from the module to draw it.
    pub draws: FaceDraw,
}

/// A handle on a face: the parameter along its main axis, and the one across
/// it, if any. Both are parameter names of the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    /// The parameter along the main axis: frequency on the response curve.
    pub along: &'static str,
    /// The parameter on the second axis: resonance or gain on the response
    /// curve. `None` for a handle that moves along one axis only.
    pub across: Option<&'static str>,
}

impl Handle {
    /// A handle on one axis.
    pub const fn along(along: &'static str) -> Self {
        Self { along, across: None }
    }

    /// A handle on two axes.
    pub const fn both(along: &'static str, across: &'static str) -> Self {
        Self {
            along,
            across: Some(across),
        }
    }

    /// Its parameter names: `along`, then `across` if it has one.
    pub fn params(&self) -> impl Iterator<Item = &'static str> + use<> {
        std::iter::once(self.along).chain(self.across)
    }
}

/// The magnitude of one response of a module, in dB: the module's parameter
/// values, the response's index in [`FaceDraw::ResponseCurve::responses`], a
/// frequency in Hz, and the sample rate. It runs on the control thread when
/// a parameter changes, never on the audio thread. NaN means the response is
/// not there in the module's mode, as Crossover's mid band with two bands,
/// so the face does not draw it.
pub type Magnitude = fn(&[f32], usize, f32, f32) -> f32;

/// What a face's archetype needs from its module.
#[derive(Debug, Clone, Copy)]
pub enum FaceDraw {
    /// A response curve computed from the parameters.
    ResponseCurve {
        /// The outputs that have a response, in output order.
        responses: &'static [&'static str],
        /// The magnitude of each response.
        magnitude: Magnitude,
        /// The axis's dB range, bottom and top: what the picture means, so
        /// part of the face, not a token. A magnitude outside it is drawn
        /// at its edge.
        range_db: [f32; 2],
        /// True to draw every response the mode has, as Crossover draws each
        /// band; false to draw each patched output's, and the first when
        /// none is patched, as SVF does (module-faces.md, SVF's responses).
        every_response: bool,
    },
    /// A response measured from an output's spectrum probe, as Spectrum's
    /// face draws it (module-faces.md, Spectrum's face).
    Measured {
        /// The output whose spectrum it draws.
        output: &'static str,
    },
}

impl PartialEq for FaceDraw {
    /// Compares the visible form. Function addresses are not stable
    /// identities across codegen units, as for a shape's sampler.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::ResponseCurve {
                    responses: a,
                    range_db: ar,
                    every_response: ae,
                    ..
                },
                Self::ResponseCurve {
                    responses: b,
                    range_db: br,
                    every_response: be,
                    ..
                },
            ) => a == b && ar == br && ae == be,
            (Self::Measured { output: a }, Self::Measured { output: b }) => a == b,
            _ => false,
        }
    }
}

impl Eq for FaceDraw {}

impl FaceSpec {
    /// The output a measured face draws, read from its probe.
    pub const fn measured_output(&self) -> Option<&'static str> {
        match self.draws {
            FaceDraw::Measured { output } => Some(output),
            FaceDraw::ResponseCurve { .. } => None,
        }
    }

    /// The outputs whose response a computed curve draws; none for a
    /// measured face.
    pub const fn responses(&self) -> &'static [&'static str] {
        match self.draws {
            FaceDraw::ResponseCurve { responses, .. } => responses,
            FaceDraw::Measured { .. } => &[],
        }
    }

    /// Every parameter a handle edits, in handle order.
    pub fn handle_params(&self) -> impl Iterator<Item = &'static str> + use<> {
        let handles: &'static [Handle] = self.handles;
        handles.iter().flat_map(Handle::params)
    }
}
