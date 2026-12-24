//! The one format for a time in seconds (module-faces.md, rule 8 and The
//! taps face): every knob, readout, band sentence, and spoken line that
//! shows a value in seconds writes it with [`seconds_text`].

/// One band of the format: the times from the band before it up to
/// `upper`, written in `unit` with `decimals` decimals.
struct Band {
    /// Where the next band starts, in this band's unit.
    upper: f64,
    /// Seconds per unit.
    scale: f64,
    /// The unit's name.
    unit: &'static str,
    /// Decimals the format gives this band.
    decimals: usize,
}

/// The bands, shortest first: two decimals below 1 ms, one from 1 to
/// 100 ms, whole milliseconds to 1 s, and one decimal from 1 s.
const BANDS: [Band; 4] = [
    Band {
        upper: 1.0,
        scale: 0.001,
        unit: "ms",
        decimals: 2,
    },
    Band {
        upper: 100.0,
        scale: 0.001,
        unit: "ms",
        decimals: 1,
    },
    Band {
        upper: 1000.0,
        scale: 0.001,
        unit: "ms",
        decimals: 0,
    },
    Band {
        upper: f64::INFINITY,
        scale: 1.0,
        unit: "s",
        decimals: 1,
    },
];

/// Most decimals the format writes, whatever the step asks.
const MAX_DECIMALS: usize = 6;

/// A time in seconds in the one format: "0.04 ms", "12.4 ms", "375 ms",
/// "1.5 s". The value is rounded in the band it falls in, and a value that
/// rounding takes to the next band is written there, so 0.996 ms reads
/// "1.0 ms", 99.96 ms "100 ms", and 999.6 ms "1.0 s". Zero reads "0 ms".
///
/// `step` is the size of one 1% step of a linear time's span, in seconds:
/// each band then shows at least the decimals that make one step change
/// the text, so a linear time on 0 to 2 s reads "1.50 s"
/// (control-ranges.md, Which parameters). The decimals follow the span,
/// never the value, so the text keeps its width within a band. `None` for
/// a logarithmic time, a readout, or a spoken line.
pub fn seconds_text(seconds: f64, step: Option<f64>) -> String {
    if !seconds.is_finite() {
        return "--".to_string();
    }
    let size = seconds.abs();
    if size == 0.0 {
        return "0 ms".to_string();
    }
    let mut band = BANDS
        .iter()
        .position(|band| size / band.scale < band.upper)
        .unwrap_or(BANDS.len() - 1);
    loop {
        let Band {
            upper,
            scale,
            unit,
            decimals,
        } = BANDS[band];
        let decimals = band_decimals(decimals, scale, step);
        let tens = 10_f64.powi(decimals as i32);
        let shown = (size / scale * tens).round() / tens;
        if shown >= upper && band + 1 < BANDS.len() {
            band += 1;
            continue;
        }
        let sign = if seconds < 0.0 && shown > 0.0 { "\u{2212}" } else { "" };
        return format!("{sign}{shown:.decimals$} {unit}");
    }
}

/// A band's decimals, raised so that one `step` changes the text: the
/// first decimal place finer than the step, in the band's unit.
fn band_decimals(decimals: usize, scale: f64, step: Option<f64>) -> usize {
    let Some(step) = step.filter(|step| step.is_finite() && *step > 0.0) else {
        return decimals;
    };
    let needed = (-(step / scale).log10()).ceil();
    let needed = if needed > 0.0 { needed as usize } else { 0 };
    decimals.max(needed).min(MAX_DECIMALS)
}

#[cfg(test)]
mod tests;
