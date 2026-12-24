//! The Multi-Lane Sequencer's line-up readout: how long until every row
//! lines up again, and where the cycle is now (p2-modules.md, Multi-lane
//! sequencer, The line-up readout).

use super::{LANE_COUNT, Lanes, MOST_CYCLE};
use crate::steps::Rate;
use kudelma_core::PanelRead;

/// What the line-up cycle is counted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unit {
    /// Phase mode: bars of `division` steps.
    Bars,
    /// Clock mode: clocks.
    Clocks,
    /// A cable in `phase`: the cable's cycles of `division` steps.
    Cycles,
}

impl Unit {
    /// The unit's name for `count` of it: "bar" or "bars".
    fn name(self, count: f64) -> &'static str {
        let one = (count - 1.0).abs() < 1e-9;
        match (self, one) {
            (Self::Bars, true) => "bar",
            (Self::Bars, false) => "bars",
            (Self::Clocks, true) => "clock",
            (Self::Clocks, false) => "clocks",
            (Self::Cycles, true) => "cycle",
            (Self::Cycles, false) => "cycles",
        }
    }

    /// One place in the cycle, at the start of a line: "Bar".
    const fn place(self) -> &'static str {
        match self {
            Self::Bars => "Bar",
            Self::Clocks => "Clock",
            Self::Cycles => "Cycle",
        }
    }
}

/// The line-up cycle's length in `unit`, for a cycle `twelfths` twelfths of
/// a shared step long with `division` steps to a bar or a cycle.
pub(super) fn length_in(unit: Unit, twelfths: u64, division: u32) -> f64 {
    match unit {
        Unit::Clocks => twelfths as f64 / 12.0,
        Unit::Bars | Unit::Cycles => twelfths as f64 / (12.0 * f64::from(division.max(1))),
    }
}

/// The unit and the length of the line-up cycle the panel's values give,
/// or `None` in Select mode with no cable in `phase`, where the rows follow
/// Select and there is no cycle. A cable in `phase` overrides every mode.
fn line_up(read: &PanelRead<'_>) -> Option<(Unit, f64)> {
    let param = |index: usize| read.params.get(index).copied().unwrap_or(f32::NAN);
    let unit = if read.is_cabled(Lanes::PHASE_IN) {
        Unit::Cycles
    } else {
        match Lanes::whole(Lanes::READ, param(Lanes::READ)) {
            0 => Unit::Bars,
            1 => Unit::Clocks,
            _ => return None,
        }
    };
    let steps: [u32; LANE_COUNT] = Lanes::STEPS.map(|index| Lanes::whole(index, param(index)) as u32);
    let rates = Lanes::RATE.map(|index| Rate::from_value(param(index)));
    let division = Lanes::whole(Lanes::DIVISION, param(Lanes::DIVISION)) as u32;
    Some((unit, length_in(unit, Lanes::cycle_twelfths(steps, rates), division)))
}

/// `count` as the readout writes it: whole, or with ½, ⅓, or ¼, else to
/// one decimal ("2½", "1.4").
pub(super) fn count_text(count: f64) -> String {
    let whole = count.floor();
    let part = count - whole;
    let near = |value: f64| (part - value).abs() < 1e-6;
    let lead = if whole == 0.0 {
        String::new()
    } else {
        format!("{whole:.0}")
    };
    if near(0.0) {
        format!("{whole:.0}")
    } else if near(1.0) {
        format!("{:.0}", whole + 1.0)
    } else if near(0.5) {
        format!("{lead}½")
    } else if near(1.0 / 3.0) {
        format!("{lead}⅓")
    } else if near(0.25) {
        format!("{lead}¼")
    } else {
        format!("{count:.1}")
    }
}

/// What the line-up readout says under its name, "Rows line up again
/// after": "24 bars", "More than 999 bars", or "No cycle: Select leads".
pub(super) fn line_up_text(read: &PanelRead<'_>) -> String {
    match line_up(read) {
        None => "No cycle: Select leads".to_string(),
        Some((unit, length)) if length > MOST_CYCLE => format!("More than 999 {}", unit.name(length)),
        Some((unit, length)) => {
            format!("{} {}", count_text(length), unit.name(length))
        }
    }
}

/// Where the cycle is now, "Bar 3 of 24", from the `cycle` display, for
/// the tile's spoken description; empty where the readout shows no strip.
/// The screen shows the place as the strip alone, with no bar number
/// (Brylie, 2026-12-17), so a screen reader keeps it in words.
pub(super) fn place_text(read: &PanelRead<'_>) -> String {
    match line_up(read) {
        Some((unit, length)) if length <= MOST_CYCLE => {
            let cycle = read.displays.get(Lanes::CYCLE_DISPLAY).copied().unwrap_or(0.0);
            let cycle = if cycle.is_finite() {
                f64::from(cycle).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // The place counts from 1 and never passes the last part.
            let last = length.ceil().max(1.0);
            let place = ((cycle * length).floor() + 1.0).min(last);
            format!("{} {place:.0} of {}", unit.place(), count_text(length))
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests;
