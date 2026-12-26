//! Equality for `FaceDraw`: each draw compared by its own fields.

use super::*;

impl PartialEq for FaceDraw {
    /// Compares the visible form. Function addresses are not stable
    /// identities across codegen units, as for a shape's sampler.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::ResponseCurve {
                    responses: a,
                    axis: ar,
                    every_response: ae,
                    ..
                },
                Self::ResponseCurve {
                    responses: b,
                    axis: br,
                    every_response: be,
                    ..
                },
            ) => a == b && ar == br && ae == be,
            (Self::Measured { output: a }, Self::Measured { output: b }) => a == b,
            (Self::PhaseRing { form: a }, Self::PhaseRing { form: b }) => {
                std::mem::discriminant(a) == std::mem::discriminant(b)
                    && a.input() == b.input()
                    && a.outputs() == b.outputs()
                    && a.reads() == b.reads()
            }
            (Self::NumberLine { form: a }, Self::NumberLine { form: b }) => {
                std::mem::discriminant(a) == std::mem::discriminant(b)
                    && a.inputs() == b.inputs()
                    && a.output() == b.output()
            }
            (Self::Taps { .. }, Self::Taps { .. }) => same_taps(self, other),
            (Self::Chain { words: a, .. }, Self::Chain { words: b, .. }) => a == b,
            (Self::ChordKeys { words: a, .. }, Self::ChordKeys { words: b, .. }) => a == b,
            (
                Self::Body {
                    glow: ag,
                    swing: a,
                    rings: ar,
                    rattle: at,
                    moves: am,
                    hardness: ah,
                    tones: an,
                    ..
                },
                Self::Body {
                    glow: bg,
                    swing: b,
                    rings: br,
                    rattle: bt,
                    moves: bm,
                    hardness: bh,
                    tones: bn,
                    ..
                },
            ) => {
                ag == bg
                    && a == b
                    && ar == br
                    && at == bt
                    && am == bm
                    && ah == bh
                    && an.map(|t| (t.beats, t.hardness)) == bn.map(|t| (t.beats, t.hardness))
            }
            (Self::Rows(a), Self::Rows(b)) => a == b,
            (Self::Contour(a), Self::Contour(b)) => a.parts == b.parts && a.place == b.place,
            (Self::Bar(a), Self::Bar(b)) => a == b,
            (Self::Lamps(a), Self::Lamps(b)) => a == b,
            (Self::Fork(a), Self::Fork(b)) => a == b,
            (Self::Voices(a), Self::Voices(b)) => a.words == b.words,
            (Self::Parts(a), Self::Parts(b)) => a.words == b.words && a.first == b.first,
            (Self::Fan(a), Self::Fan(b)) => a.amount == b.amount,
            (Self::Transfer(a), Self::Transfer(b)) => {
                a.range == b.range && a.form.reads() == b.form.reads() && a.band == b.band
            }
            (Self::Waveform(a), Self::Waveform(b)) => {
                a.range == b.range
                    && a.phase == b.phase
                    && a.notes == b.notes
                    && a.stack == b.stack
                    && a.capture.map(|c| (c.input, c.phase, c.out)) == b.capture.map(|c| (c.input, c.phase, c.out))
            }
            (Self::TimeTrace(a), Self::TimeTrace(b)) => a == b,
            (Self::Split(a), Self::Split(b)) => a == b,
            (Self::Slopes(a), Self::Slopes(b)) => a == b,
            (Self::Sweep(a), Self::Sweep(b)) => a == b,
            (Self::StateSpace(a), Self::StateSpace(b)) => a == b,
            (Self::Splits(a), Self::Splits(b)) => a == b,
            (Self::Notes(a), Self::Notes(b)) => {
                a.choice_place.is_some() == b.choice_place.is_some() && a.own_scale == b.own_scale && a.rows == b.rows
            }
            (Self::Slice(a), Self::Slice(b)) => a == b,
            (Self::Stems(a), Self::Stems(b)) => a == b,
            // Every variant named, so a new one fails to build here until
            // it says how it compares.
            (
                Self::ResponseCurve { .. }
                | Self::Measured { .. }
                | Self::NumberLine { .. }
                | Self::PhaseRing { .. }
                | Self::Taps { .. }
                | Self::Chain { .. }
                | Self::ChordKeys { .. }
                | Self::Body { .. }
                | Self::Rows(_)
                | Self::Contour(_)
                | Self::Bar(_)
                | Self::Lamps(_)
                | Self::Fork(_)
                | Self::Voices(_)
                | Self::Parts(_)
                | Self::Fan(_)
                | Self::Transfer(_)
                | Self::Waveform(_)
                | Self::Slice(_)
                | Self::Stems(_)
                | Self::TimeTrace(_)
                | Self::Split(_)
                | Self::Slopes(_)
                | Self::Sweep(_)
                | Self::Notes(_)
                | Self::StateSpace(_)
                | Self::Splits(_),
                _,
            ) => false,
        }
    }
}

impl Eq for FaceDraw {}

/// True for two taps draws with one visible form: their axis, their
/// switches, their named parts, and what their sweep reads.
fn same_taps(one: &FaceDraw, other: &FaceDraw) -> bool {
    let form = |draw: &FaceDraw| match *draw {
        FaceDraw::Taps {
            axis,
            follows_tempo,
            beats,
            signed,
            choice_place,
            band,
            edge,
            direct,
            sweep,
            ..
        } => Some((
            (axis, band, edge, direct),
            [follows_tempo, beats, signed, choice_place.is_some()],
            sweep.map(|sweep| (sweep.depth, sweep.copies)),
        )),
        _ => None,
    };
    form(one) == form(other)
}
