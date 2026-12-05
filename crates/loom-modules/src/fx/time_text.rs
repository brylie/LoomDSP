//! A time in words, as the effects' readouts and spoken lines say it.

/// A time as the readout and the spoken line say it: whole milliseconds
/// from 10 ms, one decimal below, and seconds with up to two decimals from
/// 1 s: "375 ms", "1.4 ms", "1.5 s", "8 s" (delay-effect.md, Panel; reverb.md, Panel).
pub(crate) fn time_text(seconds: f32) -> String {
    if !seconds.is_finite() {
        return "--".to_string();
    }
    let ms = seconds * 1000.0;
    if ms.round() >= 1000.0 {
        let text = format!("{seconds:.2}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        format!("{text} s")
    } else if ms >= 9.95 {
        format!("{ms:.0} ms")
    } else {
        format!("{ms:.1} ms")
    }
}

#[cfg(test)]
mod tests;
