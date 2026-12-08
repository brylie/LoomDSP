//! The Reverb's words and its tail preview: the spoken line and the shape
//! of the tail (reverb.md, Panel).

use super::{INTERVALS, MODES, MOST_PREDELAY, Reverb, SHIMMER};
use crate::fx::time_text::time_text;
use loom_core::PanelRead;

/// The tile's spoken line, until the face is built: "Reverb, Hall. Decay
/// 2.8 s, pre-delay 20.0 ms, size 70%." Times are said as the Delay's readout
/// says them. Shimmer says its interval after its name, then its amount:
/// "Reverb, Shimmer, octave up. Shimmer 30%. Decay 2.8 s, ..." (reverb.md,
/// Panel).
pub(super) fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let mode = Reverb::mode_of(params[Reverb::MODE]);
    let decay = time_text(params[Reverb::DECAY]);
    let predelay = time_text(params[Reverb::PREDELAY]);
    let size = loom_core::percent_points(params[Reverb::SIZE].clamp(0.0, 1.0));
    let name = if mode == SHIMMER {
        let interval = INTERVALS[Reverb::interval_of(params[Reverb::INTERVAL]) as usize].to_lowercase();
        let amount = loom_core::percent_points(params[Reverb::SHIMMER].clamp(0.0, 1.0));
        format!("{}, {interval}. Shimmer {amount}%", MODES[mode as usize])
    } else {
        MODES[mode as usize].to_string()
    };
    format!("Reverb, {name}. Decay {decay}, pre-delay {predelay}, size {size}%.")
}

/// The tail's level in dB over time, as a height from 0 to 0.9: nothing
/// during the pre-delay, then a straight fall that reaches -60 dB, the
/// bottom, at the decay. The view spans the pre-delay and the decay, and a
/// fifth more, so the end of the fall shows.
pub(super) fn tail_preview(params: &[f32], x: f32, _sample_rate: f32) -> f32 {
    /// The height at 0 dB.
    const TOP: f32 = 0.9;
    let decay = params[Reverb::DECAY].clamp(0.1, 60.0);
    let predelay = params[Reverb::PREDELAY].clamp(0.0, MOST_PREDELAY);
    let seconds = x * (predelay + decay) * 1.2;
    if seconds < predelay {
        return 0.0;
    }
    (TOP * (1.0 - (seconds - predelay) / decay)).max(0.0)
}

#[cfg(test)]
mod tests;
