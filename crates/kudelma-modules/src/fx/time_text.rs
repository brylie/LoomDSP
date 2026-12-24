//! A time in words, as the effects' readouts and spoken lines say it.

/// A time as the readout and the spoken line say it, in the one format for
/// seconds: "1.4 ms", "16.0 ms", "375 ms", "8.0 s" (module-faces.md, The
/// taps face; delay-effect.md, Panel; reverb.md, Panel).
pub(crate) fn time_text(seconds: f32) -> String {
    kudelma_core::seconds_text(f64::from(seconds), None)
}

#[cfg(test)]
mod tests;
