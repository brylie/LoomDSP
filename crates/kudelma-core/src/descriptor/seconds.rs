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
/// 100 ms, whole milliseconds to 1 s, and one decimal from 1 s to a minute.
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
        upper: 60.0,
        scale: 1.0,
        unit: "s",
        decimals: 1,
    },
];

/// The units of a time from a minute up, largest first, with the names a
/// player can type for each. The first name is the one the format writes.
const LONG: [(f64, &[&str]); 4] = [
    (86_400.0, &["d", "day", "days"]),
    (3_600.0, &["h", "hour", "hours"]),
    (60.0, &["min", "minute", "minutes"]),
    (1.0, &["s", "second", "seconds"]),
];

/// Most decimals the format writes, whatever the step asks.
const MAX_DECIMALS: usize = 6;

/// A time in seconds in the one format: "0.04 ms", "12.4 ms", "375 ms",
/// "1.5 s". The value is rounded in the band it falls in, and a value that
/// rounding takes to the next band is written there, so 0.996 ms reads
/// "1.0 ms", 99.96 ms "100 ms", and 999.6 ms "1.0 s". Zero reads "0 ms".
///
/// From a minute up it takes the two largest units, and drops a second one
/// that is 0: "1 min 30 s", "12 min", "3 h 20 min", "1 d 6 h". *Why two:* a
/// third would be finer than a knob can set, and would not fit its box.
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
    let Some(mut band) = BANDS.iter().position(|band| size / band.scale < band.upper) else {
        return signed(seconds, long_text(size));
    };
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
        if shown >= upper {
            if band + 1 == BANDS.len() {
                return signed(seconds, long_text(size));
            }
            band += 1;
            continue;
        }
        let text = format!("{shown:.decimals$} {unit}");
        return if shown > 0.0 { signed(seconds, text) } else { text };
    }
}

/// `text`, with the minus sign for a time below 0.
fn signed(seconds: f64, text: String) -> String {
    if seconds < 0.0 { format!("\u{2212}{text}") } else { text }
}

/// A time from a minute up, in its two largest units: "3 h 20 min". It is
/// rounded in the smaller of the two, and a value that takes to the next
/// unit is written there, so 59 min 59.7 s reads "1 h".
fn long_text(seconds: f64) -> String {
    let last = LONG.len() - 1;
    // From minutes and seconds up, until the rounded value fits its units.
    for first in (0..last).rev() {
        let [(large, large_names), (small, small_names)] = [LONG[first], LONG[first + 1]];
        let steps = (seconds / small).round();
        if first > 0 && steps * small >= LONG[first - 1].0 {
            continue;
        }
        let per = large / small;
        let (whole, rest) = ((steps / per).floor(), steps % per);
        return if rest == 0.0 {
            format!("{whole} {}", large_names[0])
        } else {
            format!("{whole} {} {rest} {}", large_names[0], small_names[0])
        };
    }
    unreachable!("days take any time")
}

/// Seconds from a typed time in days, hours, minutes, and seconds, as
/// [`seconds_text`] writes one: "3 h 20 min", "90 min", "1.5 days", "1d6h".
/// `None` when it names none of the three longer units, or is no time, so a
/// caller reads "1.5 s" and a bare number its own way. A time too long for
/// an `f32`, which a parameter holds, is no time either.
pub fn read_long_time(text: &str) -> Option<f64> {
    let (mut rest, mut seconds, mut long) = (text.trim(), 0.0, false);
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let (number, after) = rest.split_at(digits);
        let after = after.trim_start();
        let end = after.find(|c: char| !c.is_alphabetic()).unwrap_or(after.len());
        let (name, next) = after.split_at(end);
        let (size, _) = LONG.iter().find(|(_, names)| names.contains(&name))?;
        seconds += number.parse::<f64>().ok()? * size;
        long |= *size > 1.0;
        rest = next.trim_start();
    }
    (long && (seconds as f32).is_finite()).then_some(seconds)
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
