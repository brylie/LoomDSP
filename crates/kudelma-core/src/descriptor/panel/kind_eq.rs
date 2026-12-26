//! Equality for `WidgetKind`, written by hand: each kind compares what it shows.

use super::*;

/// Written by hand, not derived: a Shape holds its sampler, a function
/// whose address is no stable identity, and a Readout compares only its
/// width, so each kind compares what it shows.
impl PartialEq for WidgetKind {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Fader {
                    vertical: a,
                    meters: am,
                },
                Self::Fader {
                    vertical: b,
                    meters: bm,
                },
            ) => a == b && am == bm,
            (Self::XyPad { y: a, corners: ac }, Self::XyPad { y: b, corners: bc }) => a == b && ac == bc,
            (Self::Range { high: a, vertical: av }, Self::Range { high: b, vertical: bv }) => a == b && av == bv,
            (
                Self::Readout {
                    width: a,
                    height: ah,
                    status: sa,
                    strip: xa,
                    lines: la,
                    ..
                },
                Self::Readout {
                    width: b,
                    height: bh,
                    status: sb,
                    strip: xb,
                    lines: lb,
                    ..
                },
            ) => a == b && ah == bh && sa.is_some() == sb.is_some() && xa == xb && la == lb,
            (Self::Number { symbol: a }, Self::Number { symbol: b }) => a == b,
            (Self::Ring { steps: a }, Self::Ring { steps: b }) => a == b,
            (Self::Knob, Self::Knob)
            | (Self::Toggle, Self::Toggle)
            | (Self::Select, Self::Select)
            | (Self::Cases, Self::Cases)
            | (Self::TwoWay, Self::TwoWay)
            | (Self::Light, Self::Light)
            | (Self::Meter, Self::Meter)
            | (Self::Scope, Self::Scope)
            | (Self::LevelHistory, Self::LevelHistory)
            | (Self::Spectrum, Self::Spectrum) => true,
            (
                Self::XyScope {
                    y: a,
                    trail: ta,
                    unipolar: ua,
                    dots: da,
                    state: sa,
                },
                Self::XyScope {
                    y: b,
                    trail: tb,
                    unipolar: ub,
                    dots: db,
                    state: sb,
                },
            ) => a == b && ta == tb && ua == ub && da == db && sa == sb,
            // Kinds compare their visible form. Function addresses are not
            // stable identities for a shape sampler across codegen units.
            (
                Self::Shape {
                    width: a,
                    label: al,
                    decorative: ad,
                    ..
                },
                Self::Shape {
                    width: b,
                    label: bl,
                    decorative: bd,
                    ..
                },
            ) => a == b && al == bl && ad == bd,
            (Self::Button { mode: am, hold: ah }, Self::Button { mode: bm, hold: bh }) => am == bm && ah == bh,
            (
                Self::Face {
                    face: a,
                    width: aw,
                    height: ah,
                },
                Self::Face {
                    face: b,
                    width: bw,
                    height: bh,
                },
            ) => a == b && aw == bw && ah == bh,
            (Self::Grid { spec: a }, Self::Grid { spec: b }) => a == b,
            (Self::Crossings { spec: a }, Self::Crossings { spec: b }) => a == b,
            (Self::Curve { spec: a }, Self::Curve { spec: b }) => a == b,
            (Self::GridShow, Self::GridShow) => true,
            (Self::Keys { octave: a }, Self::Keys { octave: b }) => a == b,
            (Self::ChordField { field: a }, Self::ChordField { field: b }) => a == b,
            // Every kind is named here, not matched by `_`, so a new kind
            // does not build until it has an arm above.
            (
                Self::Knob
                | Self::Fader { .. }
                | Self::Number { .. }
                | Self::Toggle
                | Self::Select
                | Self::TwoWay
                | Self::Light
                | Self::Ring { .. }
                | Self::Readout { .. }
                | Self::Meter
                | Self::Scope
                | Self::LevelHistory
                | Self::Spectrum
                | Self::XyScope { .. }
                | Self::Shape { .. }
                | Self::XyPad { .. }
                | Self::Range { .. }
                | Self::Face { .. }
                | Self::Button { .. }
                | Self::Keys { .. }
                | Self::Cases
                | Self::Grid { .. }
                | Self::Crossings { .. }
                | Self::Curve { .. }
                | Self::GridShow
                | Self::ChordField { .. },
                _,
            ) => false,
        }
    }
}

impl Eq for WidgetKind {}
