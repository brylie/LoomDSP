//! The brief extra ring of a glockenspiel near C6. The four short
//! modes and the filtered noise are our own fit to VCSL Glockenspiel,
//! file C5 (CC0, 2026). The separation of tones and filtered noise
//! follows X. Serra and J. O. Smith (1990).

use super::{LN_1000, Ring, Settings};
use crate::filter::{flushed, svf};
use crate::noise::next_white;

/// The bright steel bars around C6. The nearest G on either side keeps
/// the ordinary balance of a bar.
pub(super) fn focus(hz: f32) -> f32 {
    (1.0 - ((hz / 1046.5).log2() / 0.40).powi(2)).max(0.0).powi(2)
}

/// The short sound of the mallet and the metal together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Contact {
    high: Ring<4>,
    band: svf::Coefficients,
    pass: [svf::Svf; 2],
    seed: u32,
    hit: f32,
    fade: f32,
    rough: f32,
    rise: f32,
    awake: bool,
}

impl Contact {
    /// At rest. Set the bandwidth and the attack in seconds.
    pub(super) fn new(rate: f32) -> Self {
        Self {
            high: Ring::new(rate),
            band: svf::Coefficients::new(9000.0_f32.min(0.35 * rate), 0.88, rate),
            pass: [svf::Svf::new(); 2],
            seed: 70_981_047,
            hit: 0.0,
            fade: (-LN_1000 / (0.44 * rate)).exp(),
            rough: 0.0,
            rise: 1.0 - (-1.0 / (0.004 * rate)).exp(),
            awake: false,
        }
    }

    /// Keep a roll moving through the noise sequence on the same instrument.
    pub(super) fn stop(&mut self) {
        self.high.stop();
        self.hit = 0.0;
        self.rough = 0.0;
        self.pass = [svf::Svf::new(); 2];
        self.awake = false;
    }

    /// Four upper tones. Their positions need only the short part of a blow.
    pub(super) fn strike(&mut self, s: &Settings, speed: f32, even: f32, rate: f32) {
        let v = speed * (2.0 * s.hardness).min(1.0);
        let top = (1.16 * (v - 0.30)).clamp(0.0, 1.0);
        let level = focus(s.hz) * v * top;
        let tones = [
            (3.54, 1.45, 0.092),
            (7.667, 1.55, 0.18),
            (9.344, 2.28, 0.25),
            (11.20, 0.72 * v, 0.55),
        ];
        if level == 0.0 || even == 0.0 {
            return;
        }
        let mut plays = false;
        for (k, (ratio, gain, decay)) in tones.into_iter().enumerate() {
            let hz = s.hz * ratio;
            if hz < 0.45 * rate.min(44_100.0) {
                self.high.set(k, hz, decay, 1.0);
                self.high.hit(k, even * level * gain);
                plays = true;
            }
        }
        if plays {
            self.hit += 0.19 * even * level * (rate / 9000.0).sqrt();
            self.awake = true;
        }
    }

    /// Discard motion that has fallen too far to hear.
    pub(super) fn rest(&mut self) {
        if self.awake {
            self.high.rest();
            self.awake = !self.high.is_still() || self.rough > 1e-8 || self.hit > 1e-8;
        }
    }

    /// As the note rings, only the part that was struck keeps its upper tones.
    pub(super) fn tick(&mut self, keep: f32) -> f32 {
        if !self.awake {
            return 0.0;
        }
        self.hit = flushed(self.hit * self.fade * keep);
        self.rough = flushed((self.rough + self.rise * (self.hit - self.rough)) * keep);
        let a = self.pass[0].tick(next_white(&mut self.seed), self.band).band;
        let b = self.pass[1].tick(a, self.band).band;
        self.high.tick(0.0, keep) + b * self.rough
    }
}
