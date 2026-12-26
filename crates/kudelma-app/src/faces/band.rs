//! The band a handle's frequency or time moves over while something moves
//! it, and the sentence that says so (module-faces.md, The band).

use super::*;

/// What moves a handle's frequency now: a cable into the module's input
/// of the parameter's name, and the enabled assignments on the parameter.
/// Both the band and its sentence ask this, so they agree
/// (module-faces.md, The band).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BandSources {
    /// A cable reaches the input of the parameter's name.
    pub(crate) input: bool,
    /// Key track moves the cutoff with a note (filters.md, Key track).
    pub(crate) note: bool,
    /// How many enabled assignments act on the parameter.
    pub(crate) assignments: usize,
}

impl BandSources {
    /// What moves parameter `along` of module `id` now.
    pub(crate) fn of(graph: &Graph, id: ModuleId, node: &Node, along: usize) -> Self {
        let d = node.descriptor;
        let name = d.params[along].name;
        let input = d
            .inputs
            .iter()
            .position(|p| p.name == name)
            .is_some_and(|port| graph.cables().any(|(_, to)| to.module == id && to.port == port));
        let assignments = graph
            .assignments()
            .filter(|(_, a)| a.target == id && a.param == along && a.enabled)
            .count();
        let note = name == "cutoff" && crate::key_track::is_tracking(graph, id, node);
        Self {
            input,
            note,
            assignments,
        }
    }

    /// True when something moves the frequency.
    pub(crate) fn any(self) -> bool {
        self.input || self.note || self.assignments > 0
    }
}

/// The frequency the module uses when it plays the knob's `knob_hz` with
/// nothing moving it: a module keeps its cutoff below a share of the
/// sample rate, as Ladder keeps 0.45 of it, so a knob above that is
/// compared at the module's ceiling. A reading at least as high as the
/// lowest such ceiling, 0.45, is taken as the ceiling.
pub(super) fn knob_as_played(knob_hz: f32, used: f32, sample_rate: f32) -> f32 {
    let ceiling = sample_rate * 0.45;
    if knob_hz >= used && used >= ceiling {
        used
    } else {
        knob_hz
    }
}

/// The frequency the assignments give parameter `along` now, in Hz.
/// `Controller::modulated` gives a knob position from 0 to 1, so it is
/// mapped back through the parameter's range. `None` when nothing
/// modulates it.
pub(crate) fn modulated_hz(
    controller: &kudelma_core::Controller,
    id: ModuleId,
    node: &Node,
    along: usize,
) -> Option<f32> {
    let position = controller.modulated(id, along)?;
    Some(node.spec(along)?.denormalize(position))
}

/// The frequencies the module used, lowest and highest, in Hz: one reading
/// twice while motion is full, or the last second's range while it is
/// reduced. `None` unless both are positive numbers.
fn used_span(used: Option<[f32; 2]>) -> Option<[f32; 2]> {
    used.filter(|span| span.iter().all(|hz| hz.is_finite() && *hz > 0.0))
}

/// The axis a band lies on: what its places are, and how its anchor is
/// compared with what the module uses (module-faces.md, The band; The taps
/// face, The band shows modulation).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum BandAxis {
    /// A response curve's frequency axis. A knob above a module's ceiling
    /// is compared at the ceiling, which follows the sample rate.
    Hz {
        /// The sample rate.
        sample_rate: f32,
    },
    /// A taps face's time axis: logarithmic, from `ends[0]` to `ends[1]`
    /// seconds. The anchor is the time the module moves to, as it is.
    Seconds {
        /// The axis's ends, in seconds.
        ends: [f32; 2],
    },
}

impl BandAxis {
    /// The anchor as it is compared with `used`, the highest reading.
    fn anchor(self, anchor: f32, used: f32) -> f32 {
        match self {
            Self::Hz { sample_rate } => knob_as_played(anchor, used, sample_rate),
            Self::Seconds { .. } => anchor,
        }
    }

    /// Where `value` falls on the axis, from 0 to 1, clamped.
    fn position(self, value: f32) -> f32 {
        match self {
            Self::Hz { .. } => axis_position(value),
            Self::Seconds { ends } => kudelma_canvas::log_position(value, ends),
        }
    }
}

/// What one handle's band is measured by: its anchor, its axis, and the
/// parameter whose words its sentence uses. A response curve's handle runs
/// from the knob's frequency on the Hz axis; a taps face's time handle from
/// T, the time the module's own function gives, on its time axis, and its
/// other handles have no band (module-faces.md, The band; The taps face,
/// The band shows modulation).
pub(crate) fn band_terms(
    face: &FaceSpec,
    node: &Node,
    along: usize,
    sample_rate: f32,
    tempo: kudelma_core::Tempo,
) -> Option<(f32, BandAxis, kudelma_core::ParamSpec)> {
    let spec = node.spec(along)?;
    match face.draws {
        FaceDraw::Taps { time, axis, stems, .. } => {
            (taps::time_param(node.descriptor, face) == Some(along)).then_some(())?;
            // A face with a tail marks modulation with its dashed tail, so
            // it has no band (reverb.md, The taps face).
            if stems(&node.params, tempo, f64::from(sample_rate)).tail.is_some() {
                return None;
            }
            let (seconds, _) = time(&node.params, tempo, f64::from(sample_rate));
            Some((seconds as f32, BandAxis::Seconds { ends: axis }, spec))
        }
        FaceDraw::ResponseCurve { .. }
        | FaceDraw::Measured { .. }
        | FaceDraw::NumberLine { .. }
        | FaceDraw::PhaseRing { .. } => Some((node.params[along], BandAxis::Hz { sample_rate }, spec)),
        // A chain face has no handle, and a body's place is read at the
        // strike, so neither has a band; a transfer face's handles stand
        // on its curve, and a split picture has a dashed line of its own.
        FaceDraw::Chain { .. }
        | FaceDraw::ChordKeys { .. }
        | FaceDraw::Body { .. }
        | FaceDraw::Rows(_)
        | FaceDraw::Contour(_)
        | FaceDraw::Bar(_)
        | FaceDraw::Lamps(_)
        | FaceDraw::Fork(_)
        | FaceDraw::Voices(_)
        | FaceDraw::Parts(_)
        | FaceDraw::Fan(_)
        | FaceDraw::Transfer(_)
        | FaceDraw::Waveform(_)
        | FaceDraw::Split(_)
        | FaceDraw::Slopes(_)
        | FaceDraw::Sweep(_)
        | FaceDraw::TimeTrace(_)
        | FaceDraw::Slice(_)
        | FaceDraw::Stems(_)
        | FaceDraw::Notes(_)
        | FaceDraw::StateSpace(_)
        | FaceDraw::Splits(_) => None,
    }
}

/// The band of one handle: from its anchor, the knob's frequency or the
/// time the module moves to, to what the module uses, as places on the
/// axis, or `None` when nothing moves it or they agree. `used` is the
/// module's reading, its display value or the modulated value of the
/// parameter, as a lowest and highest: the one reading twice, or with
/// reduced motion the last second's range, when the band is every place
/// the moving band reached in that second, from the anchor and the range's
/// two ends. A knob still gliding to a new value is no source, so it shows
/// no band (module-faces.md, The band).
pub(crate) fn band(sources: BandSources, anchor: f32, used: Option<[f32; 2]>, axis: BandAxis) -> Option<[f32; 2]> {
    if !sources.any() {
        return None;
    }
    let [low, high] = used_span(used)?;
    let anchor = axis.anchor(anchor, high);
    let (from, to) = if low == high {
        (anchor, high)
    } else {
        (anchor.min(low), anchor.max(high))
    };
    let (from, to) = (axis.position(from), axis.position(to));
    ((to - from).abs() > 1e-4).then_some([from, to])
}

/// The sentence that says what moves a handle's value now, and how far:
/// "Cutoff input and 1 assignment move the cutoff 1.2 to 1.8 kHz."
/// (module-faces.md, The band). `spec` names the value and gives its words,
/// and `anchor` is where the band starts. `None` while nothing moves it.
pub(crate) fn band_sentence(
    sources: BandSources,
    spec: &kudelma_core::ParamSpec,
    anchor: f32,
    used: Option<[f32; 2]>,
    axis: BandAxis,
) -> Option<String> {
    let [used_low, used_high] = used_span(used)?;
    let anchor = axis.anchor(anchor, used_high);
    let (low, high) = (anchor.min(used_low), anchor.max(used_high));
    if !sources.any() || high - low <= anchor * 1e-3 {
        return None;
    }
    let BandSources {
        input,
        note,
        assignments,
    } = sources;
    let mut sources = Vec::new();
    if input {
        sources.push(format!("{} input", spec.label));
    }
    if note {
        sources.push("Key track".to_string());
    }
    match assignments {
        0 => {}
        1 => sources.push("1 assignment".to_string()),
        n => sources.push(format!("{n} assignments")),
    }
    let verb = if sources.len() == 1 { "moves" } else { "move" };
    Some(format!(
        "{} {verb} the {} {}.",
        sentence_case(&sources.join(" and ")),
        spec.label.to_lowercase(),
        span_words(&crate::param::format(spec, low), &crate::param::format(spec, high)),
    ))
}

/// Two ends of a range in words, with a unit they share said once, after
/// the second: "1.2 to 1.8 kHz", "200 to 340 ms". Ends in different units
/// each keep their own: "800 Hz to 1.2 kHz" (module-faces.md, The band).
pub(crate) fn span_words(low: &str, high: &str) -> String {
    let unit = |text: &str| {
        text.rsplit_once(' ')
            .map(|(number, unit)| (number.to_string(), unit.to_string()))
    };
    match (unit(low), unit(high)) {
        (Some((number, low_unit)), Some((_, high_unit))) if low_unit == high_unit => {
            format!("{number} to {high}")
        }
        _ => format!("{low} to {high}"),
    }
}
