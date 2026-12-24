//! The linear ramp that Selector, the Distributor, and Mute share: a value
//! that moves in a straight line toward its target over the fade time. For
//! Selector and the Distributor it is the gain; for Mute it is the fade's
//! progress, which the sine law turns into a gain. Spec:
//! `docs/design/routing.md`, Distributor and Mute.

/// The most a gain moves in one frame for a fade of `seconds`: one fade's
/// worth of frames to go from 0 to 1, and the whole way at once for a fade
/// of a frame or less.
#[inline]
pub(crate) fn most_per_frame(seconds: f32, sample_rate: f32) -> f32 {
    let frames = seconds * sample_rate;
    if frames > 1.0 { 1.0 / frames } else { 1.0 }
}

/// Moves `gain` one frame toward `target`, by at most `most`.
#[inline]
pub(crate) fn toward(gain: &mut f32, target: f32, most: f32) {
    *gain += (target - *gain).clamp(-most, most);
}
