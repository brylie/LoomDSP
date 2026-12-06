//! The M1 envelope, kept as it was before delay, hold, AR, and loop came
//! (docs/design/envelope.md, rule 2 of Changing the mode): with a delay and
//! a hold of 0 and no loop, the envelope gives the same samples, bit for
//! bit, through mode changes between ADSR and AD and through retriggers.
//! At a curve below 0 the shape changed on purpose (the M1 one turned
//! vertical at a stage's end, and clicked), so the comparison runs at a
//! curve of 0 and above.

use super::*;
use crate::random::Rng;
use crate::testing::RATE;

/// The M1 bend: `(1 - x)^k` at every power.
fn m1_fall(x: f32, k: f32) -> f32 {
    let rest = (1.0 - x).max(0.0);
    if k == 1.0 { rest } else { rest.powf(k) }
}

/// Where the envelope is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum M1Stage {
    /// At 0, waiting for a rising gate.
    Idle,
    /// Rising from the level it started at to 1.
    Attack,
    /// Falling from 1 to the sustain level (ADSR) or to 0 (AD).
    Decay,
    /// Holding the sustain level while the gate is high (ADSR only).
    Sustain,
    /// Falling from the level it started at to 0 (ADSR only).
    Release,
}

/// The envelope's settings for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
struct M1Settings {
    /// Attack time in seconds.
    attack: f32,
    /// Decay time in seconds.
    decay: f32,
    /// Sustain level, 0 to 1.
    sustain: f32,
    /// Release time in seconds.
    release: f32,
    /// True for AD: no sustain or release, so it runs to the end once started.
    ad: bool,
    /// The bend, from [`power`].
    power: f32,
}

/// The running state of one envelope.
#[derive(Debug, Clone, PartialEq)]
struct M1Envelope {
    sample_rate: f64,
    stage: M1Stage,
    /// The output level.
    level: f32,
    /// The level when the current stage started.
    start: f32,
    /// Progress through the current stage, from 0 to 1. Kept in `f64`, so
    /// a 10 s stage at a high sample rate still ends on time.
    progress: f64,
    gate_was_high: bool,
    /// Whether the current decay falls to 0 (AD) rather than to the
    /// sustain level, so a mode change mid-decay can restart it.
    decay_ad: bool,
}

impl M1Envelope {
    /// Creates an idle envelope.
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: f64::from(sample_rate),
            stage: M1Stage::Idle,
            level: 0.0,
            start: 0.0,
            progress: 0.0,
            gate_was_high: false,
            decay_ad: false,
        }
    }

    /// Back to idle at 0.
    fn reset(&mut self) {
        self.stage = M1Stage::Idle;
        self.level = 0.0;
        self.start = 0.0;
        self.progress = 0.0;
        self.gate_was_high = false;
        self.decay_ad = false;
    }

    /// The output level.
    fn level(&self) -> f32 {
        self.level
    }

    /// Starts `stage` from the current level.
    fn enter(&mut self, stage: M1Stage) {
        self.stage = stage;
        self.start = self.level;
        self.progress = 0.0;
    }

    /// Moves the progress on by one frame of a stage that lasts `seconds`,
    /// and returns the new progress, at most 1.
    fn advance(&mut self, seconds: f32) -> f32 {
        let frames = (f64::from(seconds) * self.sample_rate).max(1.0);
        self.progress = (self.progress + 1.0 / frames).min(1.0);
        self.progress as f32
    }

    /// Processes one sample and returns the level.
    fn tick(&mut self, gate: bool, settings: M1Settings) -> f32 {
        let M1Settings {
            attack,
            decay,
            sustain,
            release,
            ad,
            power: k,
        } = settings;
        debug_assert!((0.0..=1.0).contains(&sustain), "sustain {sustain}");
        debug_assert!(
            attack >= 0.0 && decay >= 0.0 && release >= 0.0,
            "times {attack}, {decay}, {release}"
        );
        if gate && !self.gate_was_high {
            // Retrigger from the current level: no click. The attack
            // still takes the full attack time.
            self.enter(M1Stage::Attack);
        } else if !gate && self.gate_was_high && !ad && self.stage != M1Stage::Idle {
            self.enter(M1Stage::Release);
        }
        self.gate_was_high = gate;
        // AD has no sustain. A switch to AD while holding falls to 0.
        if ad && self.stage == M1Stage::Sustain {
            self.enter(M1Stage::Decay);
            self.decay_ad = true;
        }
        // A mode change mid-decay moves the decay's end. Restart the
        // stage from the current level, so the output does not jump.
        // With the gate already low, ADSR goes on to the release.
        if self.stage == M1Stage::Decay && self.decay_ad != ad {
            self.enter(if ad || gate { M1Stage::Decay } else { M1Stage::Release });
            self.decay_ad = ad;
        }

        match self.stage {
            M1Stage::Idle => self.level = 0.0,
            M1Stage::Attack => {
                let x = self.advance(attack);
                self.level = self.start + (1.0 - self.start) * (1.0 - m1_fall(x, k));
                if x >= 1.0 {
                    self.level = 1.0;
                    self.enter(M1Stage::Decay);
                    self.decay_ad = ad;
                }
            }
            M1Stage::Decay => {
                let x = self.advance(decay);
                let end = if ad { 0.0 } else { sustain };
                self.level = end + (self.start - end) * m1_fall(x, k);
                if x >= 1.0 {
                    self.level = end;
                    if ad {
                        self.stage = M1Stage::Idle;
                    } else if gate {
                        self.stage = M1Stage::Sustain;
                    } else {
                        // The gate fell while the mode was AD, so no
                        // falling edge will come: release from here.
                        self.enter(M1Stage::Release);
                    }
                }
            }
            M1Stage::Sustain => self.level = sustain,
            M1Stage::Release => {
                let x = self.advance(release);
                self.level = self.start * m1_fall(x, k);
                if x >= 1.0 {
                    self.level = 0.0;
                    self.stage = M1Stage::Idle;
                }
            }
        }
        self.level
    }
}

/// The new settings that match `m1`: no delay, no hold, no loop.
fn matching(m1: M1Settings) -> Settings {
    Settings {
        delay: 0.0,
        attack: m1.attack,
        hold: 0.0,
        decay: m1.decay,
        sustain: m1.sustain,
        release: m1.release,
        mode: if m1.ad { Mode::Ad } else { Mode::Adsr },
        looping: false,
        power: m1.power,
    }
}

/// Runs both envelopes over `frames` of a seeded random gate and mode,
/// with gates of every length from one frame (a trigger) up and a rare
/// reset, and asserts every sample is the same bit for bit.
fn compare(seed: u32, curve: f32, frames: usize) {
    let mut rng = Rng::new(seed);
    let mut old = M1Envelope::new(RATE);
    let mut new = Envelope::new(RATE);
    let mut settings = M1Settings {
        attack: 0.002,
        decay: 0.003,
        sustain: 0.6,
        release: 0.004,
        ad: false,
        power: power(curve),
    };
    let mut gate = false;
    for frame in 0..frames {
        // About one gate change every 40 frames, and a mode change every
        // 150, so changes land in every stage.
        if rng.draw() < 1.0 / 40.0 {
            gate = !gate;
        }
        if rng.draw() < 1.0 / 150.0 {
            settings.ad = !settings.ad;
        }
        if rng.draw() < 1.0 / 5_000.0 {
            old.reset();
            new.reset();
            assert_eq!(old.level().to_bits(), new.level().to_bits());
        }
        let a = old.tick(gate, settings);
        let b = new.tick(gate, matching(settings));
        assert_eq!(
            a.to_bits(),
            b.to_bits(),
            "seed {seed}, curve {curve}, frame {frame}: {a} and {b}"
        );
    }
}

/// With no delay, hold, or loop, the envelope is the M1 envelope, bit for
/// bit, through random gates, retriggers in every stage, and mode changes
/// between ADSR and AD, at three curves of 0 and above. Below 0 the curve
/// is a new shape (docs/design/envelope.md, Curve).
#[test]
fn the_defaults_are_the_m1_envelope_bit_for_bit() {
    for seed in 1..=8 {
        for curve in [0.0, 0.6, 1.0] {
            compare(seed, curve, 48_000);
        }
    }
}
