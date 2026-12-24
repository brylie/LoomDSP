//! The Reverb's words: the spoken line its taps face says (reverb.md, The
//! Taps face for the Reverb).

use super::{INTERVALS, MODES, Reverb, SHIMMER};
use crate::fx::time_text::time_text;
use kudelma_core::PanelRead;

/// The face's spoken line: "Reverb, Hall. Decay
/// 2.8 s, pre-delay 20.0 ms, size 70%." Times are said as the Delay's readout
/// says them. Shimmer says its interval after its name, then its amount:
/// "Reverb, Shimmer, octave up. Shimmer 30%. Decay 2.8 s, ..." (reverb.md,
/// Panel).
pub(super) fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let mode = Reverb::mode_of(params[Reverb::MODE]);
    let decay = time_text(params[Reverb::DECAY]);
    let predelay = time_text(params[Reverb::PREDELAY]);
    let size = kudelma_core::percent_points(params[Reverb::SIZE].clamp(0.0, 1.0));
    let name = if mode == SHIMMER {
        let interval = INTERVALS[Reverb::interval_of(params[Reverb::INTERVAL]) as usize].to_lowercase();
        let amount = kudelma_core::percent_points(params[Reverb::SHIMMER].clamp(0.0, 1.0));
        format!("{}, {interval}. Shimmer {amount}%", MODES[mode as usize])
    } else {
        MODES[mode as usize].to_string()
    };
    format!("Reverb, {name}. Decay {decay}, pre-delay {predelay}, size {size}%.")
}

#[cfg(test)]
mod tests;
