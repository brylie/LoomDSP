//! The Modulated Delay's taps face (module-faces.md, A sweep on the taps
//! face; modulated-delay.md, The face): the dry sound, the band the copies
//! sweep through, and each copy now, with handles for Delay and Depth.

use super::{LONGEST, MODULATED_DELAY, ModulatedDelay, SHAPES, copy_count, held, mode_index};
use crate::clock::{NOTE_LENGTHS, rate_index};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, PanelRead, Stem, StemKind, TapsPicture, TapsSweep, Tempo};

/// The time axis's ends in seconds: from the shortest Delay to twice the
/// longest, the deepest a copy reads.
pub(super) const AXIS: [f32; 2] = [super::SHORTEST, 2.0 * LONGEST];

/// How high the Depth handle stands on the band's far end: half way, so it
/// stays apart from the Delay handle on its stem's top, also at Depth 0%.
const DEPTH_HEIGHT: f32 = 0.5;

/// Where a copy at `seconds` stands along the axis, as the face reads it:
/// never 0 for a copy there is, since 0 says there is none.
pub(super) fn place(seconds: f32) -> f32 {
    if seconds <= 0.0 {
        return 0.0;
    }
    let octaves = |ratio: f32| kudelma_dsp::exact::log2(f64::from(ratio));
    let place = octaves(seconds / AXIS[0]) / octaves(AXIS[1] / AXIS[0]);
    (place as f32).clamp(0.001, 1.0)
}

/// Delay as the face draws it: it is never held.
fn swept_time(params: &[f32], _: Tempo, _: f64) -> (f64, bool) {
    let delay = held(params[ModulatedDelay::DELAY], 0.012, super::SHORTEST, LONGEST);
    (f64::from(delay), false)
}

/// The least and the most a copy's delay reaches, in seconds (rule 1).
fn band(params: &[f32]) -> [f32; 2] {
    let delay = held(params[ModulatedDelay::DELAY], 0.012, super::SHORTEST, LONGEST);
    let depth = held(params[ModulatedDelay::DEPTH], 0.0, 0.0, 1.0);
    [delay * (1.0 - depth), delay * (1.0 + depth)]
}

/// The picture: the dry sound at 0, or in Through-zero at Delay, and none in
/// Vibrato; and the copies' rest stem at Delay, at a copy's own level. In
/// Through-zero the dry sound is the rest stem.
fn stems(params: &[f32], tempo: Tempo, rate: f64) -> TapsPicture {
    let (time, held) = swept_time(params, tempo, rate);
    let shape = SHAPES[mode_index(params[ModulatedDelay::MODE])];
    let copies = if shape.ensemble {
        copy_count(params[ModulatedDelay::COPIES])
    } else {
        1
    };
    let level = 1.0 / (copies as f32).sqrt();
    let dry = |time: f32| Stem {
        time,
        level: 1.0,
        faded: true,
        kind: StemKind::Dry,
    };
    let rest = Stem {
        time: time as f32,
        level,
        faded: true,
        kind: StemKind::Echo,
    };
    let stems = if shape.dry_late {
        vec![dry(time as f32)]
    } else if shape.wet_only {
        vec![rest]
    } else {
        vec![dry(0.0), rest]
    };
    let last = stems.len() - 1;
    TapsPicture {
        time,
        held,
        tail: None,
        handles: vec![[time as f32, stems[last].level], [band(params)[1], DEPTH_HEIGHT]],
        handle_stems: vec![Some(last), None],
        stems,
        hollow: None,
    }
}

/// The face's words: "Modulated Delay, Chorus. Delay 12.0 ms, depth 30%.
/// Mix 50%.", with no Mix in Vibrato, which has none (rule 12).
fn line(read: &PanelRead<'_>) -> String {
    let text = |index: usize| MODULATED_DELAY.params[index].value_text(read.params[index]);
    let mode = &MODULATED_DELAY.params[ModulatedDelay::MODE];
    let mode = mode.choice_name(read.params[ModulatedDelay::MODE]).unwrap_or_default();
    let delay = kudelma_core::seconds_text(f64::from(read.params[ModulatedDelay::DELAY]), None);
    let wet_only = SHAPES[mode_index(read.params[ModulatedDelay::MODE])].wet_only;
    let mix = if wet_only {
        String::new()
    } else {
        format!(" Mix {}.", text(ModulatedDelay::MIX))
    };
    format!(
        "Modulated Delay, {mode}. Delay {delay}, depth {}.{mix}",
        text(ModulatedDelay::DEPTH),
    )
}

/// What moves the sweep: "Rate 0.80 Hz.", in Notes "One sweep per 1 bar.",
/// and with a cable in `phase` "Swept by a cable." (rule 12).
fn sweep_words(read: &PanelRead<'_>) -> String {
    let params = read.params;
    if read.is_cabled(ModulatedDelay::PHASE_IN) {
        "Swept by a cable.".to_owned()
    } else if params[ModulatedDelay::RATE_MODE] >= 0.5 {
        let note = NOTE_LENGTHS[rate_index(params[ModulatedDelay::NOTE])];
        format!("One sweep per {note}.")
    } else {
        // As the Rate knob reads: two decimals below 10 Hz.
        let rate = params[ModulatedDelay::RATE];
        let decimals = if rate < 9.995 { 2 } else { 0 };
        format!("Rate {rate:.decimals$} Hz.")
    }
}

/// The Modulated Delay's face: Delay along x on the rest stem, and Depth
/// along x on the band's far end.
pub(super) static MODULATED_DELAY_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Taps,
    handles: &[Handle::along("delay"), Handle::along("depth")],
    reads: &["time_now", "copy1", "copy2", "copy3", "copy4", "copy5", "copy6"],
    mode: Some("mode"),
    draws: FaceDraw::Taps {
        time: swept_time,
        stems,
        line,
        axis: AXIS,
        follows_tempo: false,
        beats: false,
        signed: false,
        choice_place: None,
        band: 0,
        direct: Some("Dry"),
        sweep: Some(TapsSweep {
            band,
            depth: "depth",
            copies: &["copy1", "copy2", "copy3", "copy4", "copy5", "copy6"],
            words: sweep_words,
        }),
        edge: None,
    },
};

#[cfg(test)]
mod tests;
