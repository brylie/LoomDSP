use super::*;

/// The wow and the flutter apart add up to the whole offset.
#[test]
fn the_wobble_parts_add_up() {
    let (mut whole, mut parts) = (Wobble::new(7, 0.25, 48_000.0), Wobble::new(7, 0.25, 48_000.0));
    for _ in 0..100_000 {
        let (wow, flutter) = parts.tick_parts();
        assert_eq!(whole.tick(), wow + flutter);
        assert!(wow.abs() <= 0.003 && flutter.abs() <= 0.000_05);
    }
}

/// The wobble's offset stays within 3.05 ms, and its slope, the pitch change,
/// within 1.1%, over minutes of random values (delay-effect.md, rule 20).
#[test]
fn the_wobble_is_bounded_in_reach_and_in_slope() {
    for (seed, start) in [(1, 0.0), (2, 0.25), (0xDEAD_BEEF, 0.0)] {
        let rate = 48_000.0;
        let mut wobble = Wobble::new(seed, start, rate);
        let mut last = wobble.tick();
        let mut most: f64 = 0.0;
        let mut steepest: f64 = 0.0;
        for _ in 0..(rate as usize * 120) {
            let now = wobble.tick();
            most = most.max(now.abs());
            steepest = steepest.max((now - last).abs() * f64::from(rate));
            last = now;
        }
        assert!(most <= WOBBLE_MOST, "reach {most}");
        assert!(steepest <= 0.011, "slope {steepest}");
        // It does move: a wobble that never moves would pass the bounds too.
        assert!(most > 0.001 && steepest > 0.003, "{most} {steepest}");
    }
}

/// The same seed gives the same wobble after a reset, and another seed or
/// start gives another.
#[test]
fn the_wobble_is_seeded() {
    let rate = 48_000.0;
    let run = |wobble: &mut Wobble| (0..10_000).map(|_| wobble.tick()).collect::<Vec<_>>();
    let mut a = Wobble::new(7, 0.0, rate);
    let first = run(&mut a);
    a.reset();
    assert_eq!(run(&mut a), first);
    assert_ne!(run(&mut Wobble::new(8, 0.0, rate)), first);
    assert_ne!(run(&mut Wobble::new(7, 0.25, rate)), first);
}

/// The stage's level in dB on a quiet sine at `hz`, once it has settled. The
/// sine is quiet, so the curve bends it by less than 0.001 dB.
fn stage_db(hz: f32, low_pass_hz: f32, high_pass_hz: f32, rate: f32) -> f64 {
    level_db(hz, LossCoefficients::new(low_pass_hz, high_pass_hz, rate), rate)
}

/// As [`stage_db`], for settings already made.
fn level_db(hz: f32, loss: LossCoefficients, rate: f32) -> f64 {
    let mut stage = Stage::new();
    let step = TAU * f64::from(hz) / f64::from(rate);
    let (from, frames) = (rate as usize / 2, rate as usize);
    let (mut played, mut dry) = (0.0, 0.0);
    for n in 0..from + frames {
        let x = 0.01 * (n as f64 * step).sin();
        let y = f64::from(stage.tick(x as f32, loss));
        if n >= from {
            played += y * y;
            dry += x * x;
        }
    }
    10.0 * (played / dry).log10()
}

/// The stage, the saturation's two-sample average with it, is 6 dB down at
/// the low-pass setting wherever that is at most a quarter of the rate, as a
/// low-pass at Q 0.5 alone is (delay-effect.md, rule 20).
#[test]
fn the_loss_with_its_average_is_6_db_down_at_its_cutoff() {
    for rate in [44_100.0_f32, 48_000.0, 96_000.0] {
        for hz in [3_000.0_f32, 6_000.0, 10_000.0] {
            let got = stage_db(hz, hz, 10.0, rate);
            assert!((got + 6.02).abs() < 0.02, "{hz} Hz at {rate} Hz: {got} dB");
        }
    }
}

/// The stage has no peak: above the high-pass each level is at most the one
/// below it, and none is above 0 dB. Also where the low-pass is above a
/// quarter of the rate, and where it is held at 0.45 of it: there the full
/// make-up would lift the top by 2 dB and more.
#[test]
fn the_loss_has_no_peak() {
    for rate in [8_000.0_f32, 44_100.0, 48_000.0] {
        for low_pass in [3_000.0_f32, 6_000.0, 15_000.0, 20_000.0] {
            let mut last = f64::INFINITY;
            for share in [0.05_f32, 0.1, 0.2, 0.25, 0.3, 0.35, 0.4, 0.425, 0.45, 0.475] {
                let got = stage_db(share * rate, low_pass, 2.0, rate);
                assert!(got < 0.0, "{share} of {rate} Hz, low-pass {low_pass}: {got} dB");
                assert!(
                    got < last,
                    "{share} of {rate} Hz, low-pass {low_pass}: {got} dB over {last} dB"
                );
                last = got;
            }
        }
    }
}

/// The high-pass is 3 dB down at its setting and falls by 6 dB an octave
/// below it.
#[test]
fn the_loss_takes_the_lowest_lows() {
    let at = |hz: f32| stage_db(hz, 6_000.0, 40.0, 48_000.0);
    assert!((at(40.0) + 3.01).abs() < 0.02, "{} dB", at(40.0));
    let octave = at(10.0) - at(5.0);
    assert!((octave - 6.0).abs() < 0.3, "{octave} dB an octave");
}

/// The Delay's Tape colour stage as it was before [`Stage`], its arithmetic
/// copied here unchanged as an oracle: the move must not change one bit of
/// the Delay's Tape mode, on any machine. A reference render allows a small
/// difference between machines, so it cannot show this alone.
mod old_stage {
    use crate::filter::{one_pole, svf};
    use crate::shaper;

    /// The old filters' settings and state.
    pub struct OldStage {
        loss_coefficients: svf::Coefficients,
        rumble_coefficients: one_pole::Coefficients,
        shaper: shaper::Waveshaper,
        loss: svf::Svf,
        rumble: one_pole::OnePole,
    }

    fn old_shaper() -> shaper::Waveshaper {
        let mut shaper = shaper::Waveshaper::new(shaper::Curve::Saturate);
        shaper.reset_to(0.0);
        shaper
    }

    fn tape_loss_damping(hz: f32, sample_rate: f32) -> f32 {
        (2.0 * (core::f32::consts::PI * hz / sample_rate).cos()).max(core::f32::consts::SQRT_2)
    }

    impl OldStage {
        /// As the old `Colour::new` and `Side`.
        pub fn new(sample_rate: f32) -> Self {
            let cutoff = 6_000.0_f32.min(0.45 * sample_rate);
            Self {
                loss_coefficients: svf::Coefficients::new(cutoff, tape_loss_damping(cutoff, sample_rate), sample_rate),
                rumble_coefficients: one_pole::Coefficients::new(40.0, sample_rate),
                shaper: old_shaper(),
                loss: svf::Svf::new(),
                rumble: one_pole::OnePole::new(),
            }
        }

        /// As the old `Delay::clear_colour`.
        pub fn reset(&mut self) {
            self.shaper = old_shaper();
            self.loss.reset();
            self.rumble.reset();
        }

        /// As the old `Delay::colour`.
        pub fn tick(&mut self, x: f32) -> f32 {
            let lost = self.loss.tick(self.shaper.tick(x) as f32, self.loss_coefficients).low;
            self.rumble.tick(lost, self.rumble_coefficients).high
        }
    }
}

/// [`Stage`] with the Delay's settings plays bit for bit as the Delay's old
/// colour stage, on noise from quiet to far above full scale, at rates from
/// 8 to 96 kHz, through a reset.
#[test]
fn the_stage_plays_exactly_as_the_delays_old_one() {
    for rate in [8_000.0_f32, 44_100.0, 48_000.0, 96_000.0] {
        let loss = LossCoefficients::new(6_000.0, 40.0, rate);
        let (mut new, mut old) = (Stage::new(), old_stage::OldStage::new(rate));
        let mut rng = crate::random::Rng::new(7);
        for n in 0..96_000 {
            if n == 50_000 {
                new.reset();
                old.reset();
            }
            // Quiet, then louder: the size sweeps from 0.001 to 10 and back.
            let size = 10.0_f32.powf(-1.0 - 2.0 * (n as f32 * 1e-3).cos());
            let x = size * (2.0 * rng.draw() - 1.0);
            assert_eq!(
                new.tick(x, loss).to_bits(),
                old.tick(x).to_bits(),
                "{rate} Hz, frame {n}"
            );
        }
    }
}

/// The saturation starts from 0, also after a reset, so its first output is
/// the average of the curve from 0 to the first input, not the curve at it.
#[test]
fn the_saturation_starts_from_silence() {
    let mut saturation = Saturation::new();
    // The mean of tanh from 0 to 1: ln(cosh 1).
    let mean = 1.0_f64.cosh().ln() as f32;
    assert!((saturation.tick(1.0) - mean).abs() < 1e-6);
    saturation.tick(-3.0);
    saturation.reset();
    assert!((saturation.tick(1.0) - mean).abs() < 1e-6);
}

/// The wobble as it was before its random part became [`crate::random::Drift`],
/// copied here unchanged as an oracle: the refactor must not move one bit of
/// the Delay's wobble, on any machine (B5a, M1). Compared on the same machine,
/// so a difference in the platform's sine cannot hide a change.
mod oracle {
    use crate::random::Rng;
    use core::f64::consts::{PI, TAU};

    const WOW_HZ: f64 = 0.4;
    const WOW_SECONDS: f64 = 0.0015;
    const FLUTTER_HZ: f64 = 6.0;
    const FLUTTER_SECONDS: f64 = 0.000_05;

    /// The old `Wobble`, field for field.
    #[derive(Clone, Copy)]
    pub struct OldWobble {
        wow: f64,
        flutter: f64,
        along: f64,
        from: f64,
        to: f64,
        rng: Rng,
        seed: u32,
        start: f64,
        step: f64,
    }

    impl OldWobble {
        /// As the old `Wobble::new`.
        pub fn new(seed: u32, start: f64, sample_rate: f32) -> Self {
            let mut wobble = Self {
                wow: 0.0,
                flutter: 0.0,
                along: 0.0,
                from: 0.0,
                to: 0.0,
                rng: Rng::new(seed),
                seed,
                start,
                step: 1.0 / f64::from(sample_rate),
            };
            wobble.reset();
            wobble
        }

        /// As the old `Wobble::reset`.
        pub fn reset(&mut self) {
            self.rng = Rng::new(self.seed);
            self.wow = (1.0 - self.start).rem_euclid(1.0);
            self.flutter = self.wow;
            self.along = 0.0;
            self.from = self.draw();
            self.to = self.draw();
        }

        fn draw(&mut self) -> f64 {
            f64::from(self.rng.draw()) * 2.0 - 1.0
        }

        /// As the old `Wobble::tick`.
        pub fn tick(&mut self) -> f64 {
            let (wow, flutter) = self.tick_parts();
            wow + flutter
        }

        /// As the old `Wobble::tick_parts`.
        pub fn tick_parts(&mut self) -> (f64, f64) {
            let joined = self.from + (self.to - self.from) * (1.0 - (PI * self.along).cos()) / 2.0;
            let wow = WOW_SECONDS * (TAU * self.wow).sin() + WOW_SECONDS * joined;
            let flutter = FLUTTER_SECONDS * (TAU * self.flutter).sin();
            self.wow = wrap(self.wow + WOW_HZ * self.step);
            self.flutter = wrap(self.flutter + FLUTTER_HZ * self.step);
            self.along += self.step;
            if self.along >= 1.0 {
                self.along -= 1.0;
                self.from = self.to;
                self.to = self.draw();
            }
            (wow, flutter)
        }
    }

    fn wrap(cycles: f64) -> f64 {
        if cycles >= 1.0 { cycles - 1.0 } else { cycles }
    }
}

/// The Delay's two wobbles, its seeds and starting phases, play bit for bit
/// as the oracle for 5 s, from `tick` and from `tick_parts`, through a reset
/// at 2.5 s, and a copy made at 3.3 s plays on as the original's copy does.
#[test]
fn the_wobble_plays_exactly_as_the_oracle() {
    use oracle::OldWobble;
    let bits = |(wow, flutter): (f64, f64)| (wow.to_bits(), flutter.to_bits());
    for rate in [48_000.0f32, 44_100.0] {
        let frames = (5.0 * rate) as usize;
        let (reset_at, copy_at) = ((2.5 * rate) as usize, (3.3 * rate) as usize);
        for (seed, start) in [(0x0DE1_A7ED, 0.0), (0x0DE1_A7EE, 0.25)] {
            let (mut new, mut old) = (Wobble::new(seed, start, rate), OldWobble::new(seed, start, rate));
            let (mut new_parts, mut old_parts) = (new, old);
            let mut copies: Option<(Wobble, OldWobble)> = None;
            for n in 0..frames {
                if n == reset_at {
                    new.reset();
                    old.reset();
                    new_parts.reset();
                    old_parts.reset();
                }
                if n == copy_at {
                    copies = Some((new, old));
                }
                assert_eq!(
                    new.tick().to_bits(),
                    old.tick().to_bits(),
                    "{rate} Hz, seed {seed:#x}, frame {n}"
                );
                assert_eq!(
                    bits(new_parts.tick_parts()),
                    bits(old_parts.tick_parts()),
                    "{rate} Hz, seed {seed:#x}, frame {n}"
                );
                if let Some((copy, old_copy)) = &mut copies {
                    assert_eq!(copy.tick().to_bits(), old_copy.tick().to_bits(), "copy, frame {n}");
                }
            }
            assert!(copies.is_some());
        }
    }
}

/// A new seed keeps the sines' place, so the wobble goes on with no step, and
/// parts from the old one once the drift reaches a new value.
#[test]
fn a_new_seed_makes_no_step_in_the_wobble() {
    let rate = 8_000.0;
    let (mut changed, mut old) = (Wobble::new(7, 0.0, rate), Wobble::new(7, 0.0, rate));
    let mut apart = 0.0_f64;
    for n in 0..24_000 {
        if n == 3_000 {
            changed.reseed(8);
        }
        let (a, b) = (changed.tick(), old.tick());
        if n < 8_000 {
            assert_eq!(a, b, "frame {n}");
        }
        apart = apart.max((a - b).abs());
    }
    assert!(apart > 1e-4, "{apart}");
}

/// At each speed the stage is 6 dB down at its low-pass setting, where that
/// is at most a quarter of the rate. At 15 and 30 inches a second and 48 kHz
/// it is 6 dB down at 13.8 and 15.8 kHz, within 2%, as the spec's table says
/// (tape.md, rule 8).
#[test]
fn each_speed_is_6_db_down_where_the_table_says() {
    for rate in [44_100.0_f32, 48_000.0] {
        for speed in &SPEEDS[..3] {
            let got = level_db(speed.low_pass_hz, speed.loss(rate), rate);
            assert!((got + 6.02).abs() < 0.1, "{speed:?} at {rate} Hz: {got} dB");
        }
    }
    for (speed, hz) in [(SPEEDS[3], 13_800.0_f32), (SPEEDS[4], 15_800.0)] {
        let at = |hz: f32| level_db(hz, speed.loss(48_000.0), 48_000.0);
        assert!(at(0.98 * hz) > -6.02 && at(1.02 * hz) < -6.02, "{speed:?}");
    }
}

/// A faster tape is brighter and hisses less, and each halving of the speed
/// adds 2 dB of hiss. The hiss is always brighter than the signal's own loss
/// leaves it, or as bright (tape.md, rule 8).
#[test]
fn a_faster_tape_is_brighter_and_quieter() {
    for pair in SPEEDS.windows(2) {
        assert!(pair[1].low_pass_hz > pair[0].low_pass_hz);
        assert_eq!(pair[0].hiss_db - pair[1].hiss_db, 2.0);
    }
    for speed in SPEEDS {
        assert!(speed.hiss_low_pass_hz >= speed.low_pass_hz, "{speed:?}");
    }
}

/// Between two speeds each frequency is on a line in log frequency and the
/// hiss on one in dB, and both ends are exact (tape.md, rule 9).
#[test]
fn a_speed_moves_on_a_log_line() {
    let (slow, fast) = (SPEEDS[0], SPEEDS[4]);
    assert_eq!(slow.toward(fast, 0.0), slow);
    assert_eq!(slow.toward(fast, 1.0), fast);
    let middle = slow.toward(fast, 0.5);
    assert!((middle.low_pass_hz / (3_000.0_f32 * 20_000.0).sqrt() - 1.0).abs() < 1e-5);
    assert!((middle.bump_hz / (50.0_f32 * 102.0).sqrt() - 1.0).abs() < 1e-5);
    assert!((middle.hiss_low_pass_hz / (12_000.0_f32 * 20_000.0).sqrt() - 1.0).abs() < 1e-5);
    assert_eq!(middle.hiss_db, 4.0);
}

/// The hiss's loss is 3 dB down at its low-pass setting, at every speed and
/// rate, and it has the same treble at every rate: at 10 kHz its level at 96
/// and 192 kHz is within 0.5 dB of the one at 48 kHz (tape.md, rules 8 and
/// 13). A make-up for the saturation's average, which the hiss does not pass,
/// would make a cassette's hiss 3 dB duller there at 192 kHz.
#[test]
fn the_hiss_has_the_same_treble_at_every_rate() {
    let at = |speed: Speed, hz: f32, rate: f32| {
        let (loss, mut state) = (speed.hiss_loss(rate), Loss::new());
        let (gain, _) = crate::testing::tone_response(f64::from(hz), rate, |x| state.tick(x, loss));
        20.0 * gain.log10()
    };
    for speed in SPEEDS {
        let at_48 = at(speed, 10_000.0, 48_000.0);
        for rate in [48_000.0, 96_000.0, 192_000.0] {
            let edge = at(speed, speed.hiss_low_pass_hz, rate);
            assert!((edge + 3.01).abs() < 0.02, "{speed:?} at {rate} Hz: {edge} dB");
            let change = at(speed, 10_000.0, rate) - at_48;
            assert!(change.abs() < 0.5, "{speed:?} at {rate} Hz: {change} dB");
        }
    }
}

/// The bump lifts its middle by 6 dB times its amount, and the high-pass
/// takes 0.26 dB there at every amount (tape.md, rule 10).
#[test]
fn the_bump_lifts_the_lows_by_its_amount() {
    for speed in SPEEDS {
        for (amount, lift) in [(0.0, 0.0), (0.5, 3.0), (1.0, 6.0)] {
            let got = speed.bump(amount).gain_db(speed.bump_hz, 48_000.0);
            assert!((got - lift).abs() < 0.01, "{speed:?} at {amount}: {got} dB");
        }
        // The loss's high-pass, two octaves under the bump, through the stage.
        let fall = level_db(speed.bump_hz, speed.loss(48_000.0), 48_000.0);
        assert!((fall + 0.263).abs() < 0.01, "{speed:?}: {fall} dB");
    }
}

/// White noise times [`HISS_FULL`] has an RMS level of 1, so a hiss has the
/// level it is given.
#[test]
fn the_hiss_has_the_level_it_is_given() {
    let mut noise = crate::noise::Noise::new(48_000.0);
    let count = 480_000;
    let power: f64 = (0..count)
        .map(|_| f64::from(noise.tick(crate::noise::Colour::White) * HISS_FULL).powi(2))
        .sum();
    let db = 10.0 * (power / f64::from(count)).log10();
    assert!(db.abs() < 0.05, "{db} dB");
}

/// Every dropout of `seconds` at `amount` from `seed`: its length in frames
/// and its deepest lift.
fn dropouts(seed: u32, amount: f32, seconds: f32, rate: f32) -> Vec<(u32, f32)> {
    let mut dropout = Dropout::new(seed, rate);
    let (mut found, mut now) = (Vec::new(), (0, 0.0_f32));
    for _ in 0..(seconds * rate) as usize {
        let lifted = dropout.tick(amount);
        assert!((0.0..=1.0).contains(&lifted), "{lifted}");
        if lifted > 0.0 {
            now = (now.0 + 1, now.1.max(lifted));
        } else if now.0 > 0 {
            found.push(now);
            now = (0, 0.0);
        }
    }
    found
}

/// At 100% the wait is half a second on average and a dropout 145 ms, so 60 s
/// hold about 93 (tape.md, rule 15). 40 seeds must average that within 4,
/// about three times the spread of such an average. The lengths and depths
/// fill their ranges and never pass them. Half the amount is twice the wait,
/// also at 192 kHz, where the chance of one frame is about 5e-6.
#[test]
fn dropouts_come_as_often_and_as_long_as_they_should() {
    let rate = 8_000.0;
    let all: Vec<_> = (0..40).flat_map(|seed| dropouts(seed, 1.0, 60.0, rate)).collect();
    let a_minute = all.len() as f64 / 40.0;
    assert!((a_minute - 60.0 / 0.645).abs() < 4.0, "{a_minute} a minute");
    let (mut shortest, mut longest) = (f32::MAX, 0.0_f32);
    let (mut shallowest, mut deepest) = (f32::MAX, 0.0_f32);
    for &(frames, depth) in &all {
        let seconds = (frames + 1) as f32 / rate;
        shortest = shortest.min(seconds);
        longest = longest.max(seconds);
        shallowest = shallowest.min(depth);
        deepest = deepest.max(depth);
    }
    let edge = 1.0 / rate;
    assert!((0.040 - edge..0.043).contains(&shortest), "{shortest} s");
    assert!(longest > 0.246 && longest <= 0.250 + edge, "{longest} s");
    // The middle of a dropout can fall between two frames, by a hair.
    assert!(shallowest > 0.399 && shallowest < 0.41, "{shallowest}");
    assert!(deepest > 0.99, "{deepest}");

    let half: usize = (0..4).map(|seed| dropouts(seed, 0.5, 120.0, 192_000.0).len()).sum();
    let expected = 480.0 / 1.145;
    assert!((half as f64 - expected).abs() < 65.0, "{half}, expected {expected}");
}

/// Near 0 the dropouts are shallow as well as rare, and from 40% up they have
/// their whole depth (tape.md, rule 15).
#[test]
fn a_few_dropouts_are_shallow_ones() {
    let deepest = |amount: f32| {
        (0..20)
            .flat_map(|seed| dropouts(seed, amount, 120.0, 8_000.0))
            .map(|(_, depth)| depth)
            .fold(0.0, f32::max)
    };
    let few = deepest(0.05);
    assert!(few > 0.31 && few < 0.345, "{few}");
    let some = deepest(0.4);
    assert!(some > 0.98, "{some}");
}

/// At 0 none starts. One that runs goes on to its end when the amount falls
/// to 0 or the seed changes, and none of them steps.
#[test]
fn a_running_dropout_finishes() {
    assert!(dropouts(1, 0.0, 60.0, 8_000.0).is_empty());
    let rate = 48_000.0;
    let mut dropout = Dropout::new(3, rate);
    let mut last = 0.0;
    while last < 0.1 {
        last = dropout.tick(1.0);
    }
    let mut whole = dropout;
    dropout.reseed(4);
    for n in 0..(0.25 * rate) as usize {
        let (now, was) = (dropout.tick(0.0), whole.tick(0.0));
        assert_eq!(now, was, "frame {n}");
        // The steepest a whole lift of 40 ms moves: pi / 1,920 a frame.
        assert!((now - last).abs() <= 0.00165, "frame {n}: {last} to {now}");
        last = now;
    }
    assert_eq!(last, 0.0);
}

/// The same seed gives the same dropouts after a reset, and another seed
/// others.
#[test]
fn the_dropouts_are_seeded() {
    let run = |dropout: &mut Dropout| (0..100_000).map(|_| dropout.tick(1.0)).collect::<Vec<_>>();
    let mut a = Dropout::new(7, 8_000.0);
    let first = run(&mut a);
    a.reset();
    assert_eq!(run(&mut a), first);
    assert_ne!(run(&mut Dropout::new(8, 8_000.0)), first);
}

/// The level in dB of a lift of `lifted` on a sine at `hz`, for a tape whose
/// own low-pass is at `low_pass_hz`.
fn lift_db(lifted: f32, low_pass_hz: f32, hz: f32, rate: f32) -> f64 {
    let coefficients = LiftCoefficients::new(lifted, low_pass_hz, rate);
    let mut lift = Lift::new();
    let (gain, _) = crate::testing::tone_response(f64::from(hz), rate, |x| lift.tick(x, coefficients));
    20.0 * gain.log10()
}

/// At every speed a whole lift is 18 dB quieter in the lows and 3 dB more at
/// an eighth of the speed's low-pass. The treble goes first: a quarter of a
/// lift takes about 1 dB of the lows and much more at the low-pass. At rest
/// the lift takes at most 0.07 dB at 16 kHz at 44.1 kHz and 0.21 dB at 48 kHz.
#[test]
fn a_lift_dips_the_treble_and_then_the_level() {
    let rate = 48_000.0;
    for Speed { low_pass_hz, .. } in SPEEDS {
        let at = |lifted: f32, hz: f32| lift_db(lifted, low_pass_hz, hz, rate);
        assert!((at(1.0, 20.0) + 18.0).abs() < 0.02, "{}", at(1.0, 20.0));
        assert!((at(1.0, low_pass_hz / 8.0) + 21.01).abs() < 0.02);
        assert!((at(0.25, 20.0) + 1.125).abs() < 0.02);
        for lifted in [0.4, 0.7, 1.0] {
            let more = at(lifted, 20.0) - at(lifted, low_pass_hz);
            assert!(more > 1.5 * 18.0 * f64::from(lifted * lifted), "{more} dB at {lifted}");
        }
    }
    for (rate, most) in [(44_100.0, 0.07), (48_000.0, 0.21)] {
        let got = lift_db(0.0, 3_000.0, 16_000.0, rate);
        assert!((-most..=0.0001).contains(&got), "{got} dB at {rate} Hz");
    }
}

/// A wobble moved to a new start ends where one that began there is, within
/// the 4 s of the longest way, and no frame of the way is a step. A reset
/// starts at the new start at once, also in the middle of the way, and then
/// moves no further.
#[test]
fn a_moved_start_lands_on_the_new_one() {
    for (from, to) in [(0.0, 0.4), (0.0, 0.9), (0.25, 0.75), (0.9, 0.1)] {
        let mut moved = Wobble::new(7, from, 48_000.0);
        let mut there = Wobble::new(7, to, 48_000.0);
        let mut last = moved.tick();
        there.tick();
        moved.move_start(to);
        for frame in 0..5 * 48_000 {
            let (now, want) = (moved.tick(), there.tick());
            // 2.1% of a frame is the most the read may move in one.
            assert!(
                (now - last).abs() < 0.021 / 48_000.0,
                "a step at {frame}, {from} to {to}"
            );
            last = now;
            if frame > 4 * 48_000 + 1 {
                assert!((now - want).abs() < 1e-9, "{now} and {want} at {frame}, {from} to {to}");
            }
        }
        moved.reset();
        assert_eq!(moved.tick(), Wobble::new(7, to, 48_000.0).tick());

        let mut halfway = Wobble::new(7, from, 48_000.0);
        halfway.move_start(to);
        for _ in 0..4_800 {
            halfway.tick();
        }
        halfway.reset();
        let mut fresh = Wobble::new(7, to, 48_000.0);
        for frame in 0..4_800 {
            assert_eq!(halfway.tick(), fresh.tick(), "frame {frame}, {from} to {to}");
        }
    }
}
