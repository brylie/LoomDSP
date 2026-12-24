//! One pan strip: a pan position smoothed before its gains, and the glide
//! between the pan law for a mono cable and the balance for a stereo one.
//! The Stereo Mixer has four, and Pan has one.
//!
//! Spec: `docs/design/p1-modules.md`, Stereo Mixer, and
//! `docs/design/stereo.md`, The stereo tool.

use kudelma_core::cable_fade::CABLE_FADE_SECONDS;
use kudelma_dsp::blend::{balance, pan};
use kudelma_rt::Smoothed;

/// A pan position and how far its input has moved from a pan to a balance.
#[derive(Clone)]
pub(crate) struct PanStrip {
    /// The pan as a position from -1 to 1, smoothed before its gains.
    pan: Smoothed,
    /// 0 while the input reads a mono cable and 1 while it reads a stereo
    /// one, gliding over the cable fade when the width changes.
    width: Smoothed,
}

impl PanStrip {
    /// A centred strip on a mono cable, whose pan glides over
    /// `smooth_seconds`.
    pub(crate) fn new(sample_rate: f32, smooth_seconds: f32) -> Self {
        Self {
            pan: Smoothed::new(0.0, sample_rate, smooth_seconds),
            width: Smoothed::new(0.0, sample_rate, CABLE_FADE_SECONDS),
        }
    }

    /// Follows the width of the input's cable, once per block. On the first
    /// block the law is set at once, so a patch that opens with a stereo
    /// cable does not glide from a pan.
    pub(crate) fn follow_width(&mut self, stereo: bool, started: bool) {
        let want = if stereo { 1.0 } else { 0.0 };
        if !started {
            self.width.reset(want);
        } else if want != self.width.target() {
            self.width.set_target(want);
        }
    }

    /// The knob's pan position this frame. Ticks once a frame.
    pub(crate) fn tick_pan(&mut self) -> f32 {
        self.pan.tick()
    }

    /// The left and right gains for `position` this frame, between the pan
    /// law and the balance by the cable's width. Ticks once a frame.
    pub(crate) fn gains(&mut self, position: f32) -> (f32, f32) {
        let width = self.width.tick();
        let (pan_left, pan_right) = pan(position);
        let (balance_left, balance_right) = balance(position);
        (
            pan_left + (balance_left - pan_left) * width,
            pan_right + (balance_right - pan_right) * width,
        )
    }

    /// Takes a new knob position.
    pub(crate) fn set_pan(&mut self, value: f32) {
        self.pan.set_target(value);
    }

    /// The pan's glide, for `Module::param_glide`.
    pub(crate) fn glide(&self) -> Option<f32> {
        self.pan.gliding()
    }

    /// Snaps the pan and the law to their targets.
    pub(crate) fn reset(&mut self) {
        for smoothed in [&mut self.pan, &mut self.width] {
            let target = smoothed.target();
            smoothed.reset(target);
        }
    }
}
