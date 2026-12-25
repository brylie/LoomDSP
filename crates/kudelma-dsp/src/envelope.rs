//! An envelope with delay, attack, hold, decay, sustain, and release, in
//! three modes (ADSR, AD, AR), an optional loop, and a bend on every timed
//! stage.
//!
//! Each timed stage runs for its set time, whatever level it starts from,
//! so a retrigger does not click and still takes the full attack time. The
//! order of the six stages follows the SoundFont 2.04 envelope model
//! (E-mu Systems, *SoundFont Technical Specification*, version 2.04, 2006,
//! section 9.1.7); the rest is built from first principles. Spec:
//! `docs/design/envelope.md`.
//!
//! ```
//! use kudelma_dsp::envelope::{Envelope, Mode, Settings, power};
//!
//! let settings = Settings {
//!     delay: 0.0,
//!     attack: 0.01,
//!     hold: 0.0,
//!     decay: 0.1,
//!     sustain: 0.5,
//!     release: 0.2,
//!     mode: Mode::Adsr,
//!     looping: false,
//!     power: power(0.0),
//! };
//! let mut envelope = Envelope::new(48_000.0);
//! assert!(envelope.tick(true, settings) > 0.0);
//! ```

/// The shaping power for `curve` from -1 to 1: `2^(3 × curve)`, from 1/8
/// to 8.
#[inline]
pub fn power(curve: f32) -> f32 {
    (3.0 * curve.clamp(-1.0, 1.0)).exp2()
}

/// How far a falling stage has gone, from 1 at `x` = 0 to 0 at `x` = 1. A
/// rising stage uses `1 - fall(x, k)`.
///
/// At `k` of 1 and above it is `(1 - x)^k`: a fast start with a slow tail.
/// Below 1 it is the mirror of that shape, `1 - x^(1/k)`: a slow start whose
/// slope at the end is `1/k`, never vertical, so a stage ends without a
/// click (docs/design/envelope.md, Curve).
#[inline]
pub fn fall(x: f32, k: f32) -> f32 {
    // Skip the `powf` for the straight line, the default.
    if k == 1.0 {
        (1.0 - x).max(0.0)
    } else if k > 1.0 {
        (1.0 - x).max(0.0).powf(k)
    } else {
        1.0 - x.clamp(0.0, 1.0).powf(1.0 / k)
    }
}

/// What the envelope does with the gate.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// Follows the gate: attack, hold, and decay to the sustain level, which
    /// it holds while the gate is high, then releases when it falls.
    #[default]
    Adsr,
    /// A one-shot: attack, hold, and decay to 0, whatever the gate does
    /// after it rises.
    Ad,
    /// Rises to 1 while the gate is high, holds 1, and releases when the
    /// gate falls. Hold, decay, sustain, and loop do not apply.
    Ar,
}

impl Mode {
    /// The mode for a choice index: 0 ADSR, 1 AD, 2 AR. A value between two
    /// choices rounds to the nearer one, and one outside them is held at
    /// the nearer end.
    #[inline]
    pub fn from_index(value: f32) -> Self {
        let index = value.round();
        if index >= 2.0 {
            Self::Ar
        } else if index >= 1.0 {
            Self::Ad
        } else {
            Self::Adsr
        }
    }
}

/// Where the envelope is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    /// At 0, waiting for a rising gate.
    Idle,
    /// Waiting before the attack: the level holds, or a decay or release
    /// that was running when the gate rose goes on falling.
    Delay,
    /// Rising from the level it started at to 1.
    Attack,
    /// Staying at 1 after the attack (ADSR and AD).
    Hold,
    /// Falling from 1 to the sustain level (ADSR) or to 0 (AD).
    Decay,
    /// Holding the sustain level (ADSR), or 1 (AR), while the gate is high.
    Sustain,
    /// Falling from the level it started at to 0.
    Release,
}

/// A fall a delay carries: the stage that was falling when the gate rose,
/// which goes on until the attack starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Carry {
    /// Nothing was falling: the level holds.
    Nothing,
    /// A decay, towards the end of the mode it belongs to.
    Decay,
    /// A release, towards 0.
    Release,
}

/// The envelope's settings for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Delay time in seconds: the wait between a rising gate and the
    /// attack, counted in whole frames.
    pub delay: f32,
    /// Attack time in seconds.
    pub attack: f32,
    /// Hold time in seconds: how long the level stays at 1 after the
    /// attack, counted in whole frames.
    pub hold: f32,
    /// Decay time in seconds.
    pub decay: f32,
    /// Sustain level, 0 to 1.
    pub sustain: f32,
    /// Release time in seconds.
    pub release: f32,
    /// What the envelope does with the gate.
    pub mode: Mode,
    /// While the gate is high, the end of the decay starts the attack again
    /// (ADSR and AD).
    pub looping: bool,
    /// The bend, from [`power`].
    pub power: f32,
}

/// The running state of one envelope.
#[derive(Debug, Clone, PartialEq)]
pub struct Envelope {
    sample_rate: f64,
    stage: Stage,
    /// The output level.
    level: f32,
    /// The level when the current timed stage started.
    start: f32,
    /// Progress through the current timed stage, from 0 to 1. Kept in
    /// `f64`, so a 10 s stage at a high sample rate still ends on time.
    progress: f64,
    /// Frames spent in the current delay or hold.
    elapsed: u64,
    /// The fall the current delay carries, if it began during a decay or a
    /// release.
    carry: Carry,
    gate_was_high: bool,
    /// The mode the current decay or sustain belongs to, so a mode change
    /// can move its end without a jump.
    held_mode: Mode,
    /// Whether the last frame was the envelope's end ([`Self::ended`]).
    ended: bool,
}

impl Envelope {
    /// Creates an idle envelope.
    #[inline]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: f64::from(sample_rate),
            stage: Stage::Idle,
            level: 0.0,
            start: 0.0,
            progress: 0.0,
            elapsed: 0,
            carry: Carry::Nothing,
            gate_was_high: false,
            held_mode: Mode::Adsr,
            ended: false,
        }
    }

    /// Back to idle at 0.
    #[inline]
    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
        self.level = 0.0;
        self.start = 0.0;
        self.progress = 0.0;
        self.elapsed = 0;
        self.carry = Carry::Nothing;
        self.gate_was_high = false;
        self.held_mode = Mode::Adsr;
        self.ended = false;
    }

    /// The output level.
    #[inline]
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Whether the envelope ended on the last frame: the frame its level
    /// reached 0 at the end of its release, or of its decay in AD. A looped
    /// pass that falls to 0 ends too. A fall that a new gate caught in a
    /// delay does not (docs/design/envelope.md, End).
    #[inline]
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Where the envelope is: 0 at idle, else its stage's number plus how
    /// far through the stage it is, from 0 to just under 1. Delay is 1,
    /// attack 2, hold 3, decay 4, sustain 5, and release 6. `delay` and
    /// `hold` are the times the delay and the hold count their frames by.
    /// A face reads it to put a dot on the drawn shape (module-faces.md,
    /// The contour form).
    #[inline]
    pub fn place(&self, delay: f32, hold: f32) -> f32 {
        let counted = |seconds: f32| {
            let frames = self.whole_frames(seconds);
            if frames == 0 {
                0.0
            } else {
                self.elapsed as f32 / frames as f32
            }
        };
        let (number, progress) = match self.stage {
            Stage::Idle => return 0.0,
            Stage::Delay => (1.0, counted(delay)),
            Stage::Attack => (2.0, self.progress as f32),
            Stage::Hold => (3.0, counted(hold)),
            Stage::Decay => (4.0, self.progress as f32),
            Stage::Sustain => (5.0, 0.0),
            Stage::Release => (6.0, self.progress as f32),
        };
        // Never the next stage's number, so the stage is always the floor:
        // 6 + 0.999 still rounds below 7 in f32, where 6 plus the largest
        // f32 under 1 would not.
        number + progress.clamp(0.0, 0.999)
    }

    /// Starts `stage` from the current level.
    #[inline]
    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.start = self.level;
        self.progress = 0.0;
        self.elapsed = 0;
        self.carry = Carry::Nothing;
    }

    /// Starts the decay towards the end `mode` gives it.
    #[inline]
    fn enter_decay(&mut self, mode: Mode) {
        self.enter(Stage::Decay);
        self.held_mode = mode;
    }

    /// Holds `level` for as long as the gate is high: the sustain of
    /// `mode`.
    #[inline]
    fn enter_sustain(&mut self, mode: Mode) {
        self.enter(Stage::Sustain);
        self.held_mode = mode;
    }

    /// Releases from the present level, or lets a release that a delay
    /// carries go on as it was.
    #[inline]
    fn release(&mut self) {
        if self.stage == Stage::Delay && self.carry == Carry::Release {
            self.stage = Stage::Release;
            self.carry = Carry::Nothing;
        } else {
            self.enter(Stage::Release);
        }
    }

    /// Moves the progress on by one frame of a stage that lasts `seconds`,
    /// and returns the new progress, at most 1.
    #[inline]
    fn advance(&mut self, seconds: f32) -> f32 {
        let frames = (f64::from(seconds) * self.sample_rate).max(1.0);
        self.progress = (self.progress + 1.0 / frames).min(1.0);
        self.progress as f32
    }

    /// `seconds` in whole frames, rounded: a delay or hold of 0 takes no
    /// frame.
    #[inline]
    fn whole_frames(&self, seconds: f32) -> u64 {
        // A cast from a negative or NaN float saturates at 0.
        (f64::from(seconds) * self.sample_rate).round() as u64
    }

    /// One frame of the release: falls from where it started to 0, then
    /// idles. Returns true when it has ended.
    #[inline]
    fn release_step(&mut self, release: f32, k: f32) -> bool {
        let x = self.advance(release);
        self.level = self.start * fall(x, k);
        if x >= 1.0 {
            self.level = 0.0;
            return true;
        }
        false
    }

    /// One frame of the decay: falls from where it started to the end of
    /// the mode it belongs to. Returns true when it has ended, at that end.
    #[inline]
    fn decay_step(&mut self, decay: f32, sustain: f32, k: f32) -> bool {
        let x = self.advance(decay);
        let end = if self.held_mode == Mode::Ad { 0.0 } else { sustain };
        self.level = end + (self.start - end) * fall(x, k);
        if x >= 1.0 {
            self.level = end;
            return true;
        }
        false
    }

    /// Processes one sample and returns the level.
    #[inline]
    pub fn tick(&mut self, gate: bool, settings: Settings) -> f32 {
        let Settings {
            delay,
            attack,
            hold,
            decay,
            sustain,
            release,
            mode,
            looping,
            power: k,
        } = settings;
        debug_assert!((0.0..=1.0).contains(&sustain), "sustain {sustain}");
        debug_assert!(
            delay >= 0.0 && attack >= 0.0 && hold >= 0.0 && decay >= 0.0 && release >= 0.0,
            "times {delay}, {attack}, {hold}, {decay}, {release}"
        );
        let delay_frames = self.whole_frames(delay);
        if gate && !self.gate_was_high {
            // Retrigger from the current level: no click. The attack
            // still takes the full attack time.
            if delay_frames == 0 {
                self.enter(Stage::Attack);
            } else {
                // A decay or a release that is running goes on falling
                // through the delay, and a delay's own fall goes on; any
                // other level holds.
                let carry = match self.stage {
                    Stage::Decay => Carry::Decay,
                    Stage::Release => Carry::Release,
                    Stage::Delay => self.carry,
                    _ => Carry::Nothing,
                };
                self.stage = Stage::Delay;
                self.elapsed = 0;
                self.carry = carry;
            }
        } else if !gate && self.gate_was_high && mode != Mode::Ad && self.stage != Stage::Idle {
            self.release();
        }
        self.gate_was_high = gate;
        self.ended = false;
        self.change_mode(gate, mode);

        // A delay or hold that has run its frames hands over to the next
        // stage on the same frame, so a time of 0 takes no frame.
        loop {
            match self.stage {
                Stage::Idle => self.level = 0.0,
                Stage::Delay => {
                    if self.elapsed >= delay_frames {
                        self.enter(Stage::Attack);
                        continue;
                    }
                    self.elapsed += 1;
                    let ended = match self.carry {
                        Carry::Nothing => false,
                        Carry::Decay => self.decay_step(decay, sustain, k),
                        Carry::Release => self.release_step(release, k),
                    };
                    if ended {
                        // The fall reached its end: the level stays there
                        // for the rest of the delay.
                        self.carry = Carry::Nothing;
                    }
                }
                Stage::Attack => {
                    let x = self.advance(attack);
                    self.level = self.start + (1.0 - self.start) * (1.0 - fall(x, k));
                    if x >= 1.0 {
                        self.level = 1.0;
                        match mode {
                            Mode::Ar => self.enter_sustain(Mode::Ar),
                            _ if self.whole_frames(hold) > 0 => self.enter(Stage::Hold),
                            _ => self.enter_decay(mode),
                        }
                    }
                }
                Stage::Hold => {
                    if self.elapsed >= self.whole_frames(hold) {
                        match mode {
                            Mode::Ar => self.enter_sustain(Mode::Ar),
                            _ => self.enter_decay(mode),
                        }
                        continue;
                    }
                    self.elapsed += 1;
                    self.level = 1.0;
                }
                Stage::Decay => {
                    // A change of mode has already moved the decay to the
                    // new mode's end, so `held_mode` is `mode` here.
                    if self.decay_step(decay, sustain, k) {
                        // In ADSR only a looped pass can end here: with no
                        // loop, the release is still to come.
                        self.ended = self.level == 0.0 && (mode == Mode::Ad || (gate && looping));
                        if gate && looping {
                            // Loop: the attack starts again from here. Hold
                            // repeats; the delay does not.
                            self.enter(Stage::Attack);
                        } else if mode == Mode::Ad {
                            self.stage = Stage::Idle;
                        } else if gate {
                            self.enter_sustain(mode);
                        } else {
                            // The gate fell while the mode was AD, so no
                            // falling edge will come: release from here.
                            self.enter(Stage::Release);
                        }
                    }
                }
                Stage::Sustain => {
                    self.level = if self.held_mode == Mode::Ar { 1.0 } else { sustain };
                }
                Stage::Release => {
                    if self.release_step(release, k) {
                        self.stage = Stage::Idle;
                        self.ended = true;
                    }
                }
            }
            break;
        }
        self.level
    }

    /// Applies a change of mode to the stage running now, without moving
    /// the level (docs/design/envelope.md, Changing the mode).
    #[inline]
    fn change_mode(&mut self, gate: bool, mode: Mode) {
        match self.stage {
            Stage::Sustain if self.held_mode != mode => match mode {
                // AD has no sustain: fall to 0 from here.
                Mode::Ad => self.enter_decay(Mode::Ad),
                // From AR's held 1, decay to the sustain level.
                Mode::Adsr if gate => self.enter_decay(Mode::Adsr),
                // From ADSR's sustain, rise to AR's held 1.
                Mode::Ar if gate => self.enter(Stage::Attack),
                _ => self.release(),
            },
            Stage::Decay if self.held_mode != mode => match mode {
                Mode::Ar if gate => self.enter(Stage::Attack),
                Mode::Ar => self.release(),
                // The decay's end moved: restart it from here, towards the
                // new end. With the gate already low, ADSR goes on to the
                // release.
                Mode::Ad => self.enter_decay(Mode::Ad),
                Mode::Adsr if gate => self.enter_decay(Mode::Adsr),
                Mode::Adsr => self.enter(Stage::Release),
            },
            Stage::Delay | Stage::Attack | Stage::Hold if mode == Mode::Ar && !gate => self.release(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod m1_tests;
