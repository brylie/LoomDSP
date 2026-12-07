use super::*;
use loom_core::testing::run_with_transport;
use loom_core::{TimeSignature, TransportInfo, TransportSettings};

const RATE: f32 = 48_000.0;

/// The index of a note name in the Notes list.
fn note(name: &str) -> f32 {
    NOTE_NAMES.iter().position(|&n| n == name).expect("a note name") as f32
}

/// Every parameter at its default, then `changes` set.
fn params(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut values: Vec<f32> = DELAY.params.iter().map(|p| p.default).collect();
    for &(index, value) in changes {
        values[index] = value;
    }
    values
}

/// A Delay with `changes` set, and reset, at [`RATE`].
fn delay_with(changes: &[(usize, f32)], max_block: usize) -> Delay {
    let mut delay = Delay::new(&ModuleConfig {
        sample_rate: RATE,
        max_block,
    });
    for (index, value) in params(changes).into_iter().enumerate() {
        delay.set_param(index, value);
    }
    delay.reset();
    delay
}

/// Runs a Delay on `frames` of silence at `tempo`.
fn run(delay: &mut Delay, tempo: f64, frames: usize) {
    let settings = TransportSettings {
        tempo,
        time_signature: TimeSignature::FOUR_FOUR,
        running: false,
    };
    let silence = vec![0.0; frames];
    let mut out = vec![0.0; frames];
    run_with_transport(
        delay,
        RATE,
        TransportInfo::new(RATE, settings, 0.0),
        &[&silence],
        &[true],
        &mut [&mut out],
        &[],
    );
}

/// A Delay with `changes` set, run for `frames` at `tempo`, and its two
/// display values after.
fn displays_after(changes: &[(usize, f32)], tempo: f64, frames: usize) -> [f32; 2] {
    let mut delay = delay_with(changes, frames);
    run(&mut delay, tempo, frames);
    let mut values = [0.0; 2];
    delay.displays(&mut values);
    values
}

/// Tape and Analog at 100% wobble, with 1 and 4 taps: from the first frame
/// after a reset, the wobble's amount stays within rule 20's depth for the
/// first tap's time, `T / N` (rule 26), so the first tap never reads closer
/// than 2 samples and the last never past the buffer, at 1 ms, 3 ms, and
/// 8 s.
#[test]
fn a_wobbled_read_stays_inside_its_floor_and_the_buffer() {
    let rate = f64::from(RATE);
    let most = (MOST_SECONDS + HEADROOM_SECONDS) * rate;
    for (mode, taps, seconds) in [TAPE, ANALOG]
        .into_iter()
        .flat_map(|mode| [1.0_f32, 4.0].map(|taps| (mode, taps)))
        .flat_map(|(mode, taps)| [0.001_f32, 0.003, 8.0].map(|seconds| (mode, taps, seconds)))
    {
        let mut delay = delay_with(
            &[
                (Delay::MODE, mode as f32),
                (Delay::WOBBLE, 100.0),
                (Delay::TIME, seconds),
                (Delay::TAPS, taps),
            ],
            64,
        );
        let depth = (f64::from(seconds) / f64::from(taps) / WOBBLE_FULL_SECONDS).min(1.0);
        let case = format!("mode {mode}, {taps} taps, {seconds} s");
        // Frame by frame at first, then in blocks, past the 250 ms glide.
        for step in 0..(480 + 400) {
            run(&mut delay, 120.0, if step < 480 { 1 } else { 64 });
            let amount = f64::from(delay.wobble_amount.current());
            assert!(
                amount <= depth + 1e-6,
                "{case}, step {step}: amount {amount}, depth {depth}"
            );
            let reach = amount * echo::WOBBLE_MOST * rate;
            let heads = delay.sides[0].heads.moving_to();
            let first = heads.used()[0];
            assert!(
                first - reach >= 2.0,
                "{case}, step {step}: read {} samples back",
                first - reach
            );
            assert!(
                heads.last() + reach <= most,
                "{case}, step {step}: read past the buffer"
            );
        }
    }
}

/// Tape moves the read by the wow and the flutter, Analog by half the wow
/// and no flutter, and the other modes not at all (rules 20 and 21).
#[test]
fn each_mode_wobbles_by_its_own_share() {
    let (wow, flutter, amount, rate) = (0.001, 0.000_05, 0.6, 48_000.0);
    assert_eq!(
        wobble_offset(TAPE, (wow, flutter), amount, rate),
        (wow + flutter) * amount * rate
    );
    assert_eq!(
        wobble_offset(ANALOG, (wow, flutter), amount, rate),
        0.5 * wow * amount * rate
    );
    assert_eq!(wobble_offset(ANALOG, (0.0, flutter), amount, rate), 0.0);
    for mode in [CLEAN, DIFFUSE] {
        assert_eq!(wobble_offset(mode, (wow, flutter), amount, rate), 0.0);
    }
}

/// Each set of taps holds the amount at its own first tap's depth: at 60 ms,
/// one tap takes the full amount and four taps half of it (rules 20 and 26).
#[test]
fn each_set_of_taps_wobbles_by_its_own_depth() {
    let rate = f64::from(RATE);
    let set = |taps| {
        let mut heads = echo::Heads::new(0.0, RATE);
        heads.settle(Target {
            time: 0.06 * rate,
            taps,
            shift: 0.0,
        });
        heads.moving_to()
    };
    let part = (0.001, 0.0);
    let full = wobble_offset(TAPE, part, 1.0, rate);
    assert_eq!(set_offset(TAPE, part, 1.0, &set(1), rate), full);
    assert!((set_offset(TAPE, part, 1.0, &set(4), rate) - 0.5 * full).abs() < 1e-9);
    // Below the depth, the amount itself is used.
    assert!((set_offset(TAPE, part, 0.25, &set(4), rate) - 0.25 * full).abs() < 1e-9);
}

/// Tone reads "Dark 40%", "Flat", and "Thin 40%" (delay-effect.md,
/// acceptance).
#[test]
fn tone_reads_in_words() {
    let tone = &DELAY.params[Delay::TONE];
    assert_eq!(tone.value_text(-0.4), "Dark 40%");
    assert_eq!(tone.value_text(0.0), "Flat");
    assert_eq!(tone.value_text(0.4), "Thin 40%");
}

/// In Notes at 20 BPM, "1 bar" is 12 s, so it is held at 8 s with `held` 1;
/// at 120 BPM a dotted eighth is 0.375 s and not held.
#[test]
fn a_note_past_the_longest_time_is_held() {
    let bar = [(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("1 bar"))];
    assert_eq!(displays_after(&bar, 20.0, 64), [8.0, 1.0]);
    let eighth = [(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("1/8 dotted"))];
    assert_eq!(displays_after(&eighth, 120.0, 64), [0.375, 0.0]);
}

/// Diffuse holds a time shorter than its all-pass chain at its floor, the
/// right chain plus 2 samples, with `held` 1 (rule 19).
#[test]
fn diffuse_holds_a_short_time_at_its_floor() {
    let [time, held] = displays_after(&[(Delay::MODE, 2.0), (Delay::TIME, 0.001)], 120.0, 64);
    assert_eq!(held, 1.0);
    let right: usize = DIFFUSER_SECONDS
        .iter()
        .map(|s| echo::nearest_prime((s * RIGHT_LONGER * f64::from(RATE)).round() as usize))
        .sum();
    assert!((time - (right as f32 + 2.0) / RATE).abs() < 1e-7, "{time}");
    // Clean holds the same time at 2 samples only where it is shorter.
    assert_eq!(displays_after(&[(Delay::TIME, 0.001)], 120.0, 64), [0.001, 0.0]);
    // With 4 taps the floor is four times as long, so the first tap still
    // reads 2 samples behind the write (rule 26).
    let four = [(Delay::MODE, 2.0), (Delay::TAPS, 4.0), (Delay::TIME, 0.010)];
    let [time, held] = displays_after(&four, 120.0, 64);
    assert_eq!(held, 1.0);
    assert!((time - 4.0 * (right as f32 + 2.0) / RATE).abs() < 1e-7, "{time}");
    let clean = [(Delay::TAPS, 4.0), (Delay::TIME, 0.0001)];
    assert_eq!(displays_after(&clean, 120.0, 64), [8.0 / RATE, 1.0]);
}

/// `frames` of `input` through `delay` at 120 BPM: its output.
fn play(delay: &mut Delay, input: &[f32]) -> Vec<f32> {
    let settings = TransportSettings {
        tempo: 120.0,
        time_signature: TimeSignature::FOUR_FOUR,
        running: false,
    };
    let mut out = vec![0.0; input.len()];
    run_with_transport(
        delay,
        RATE,
        TransportInfo::new(RATE, settings, 0.0),
        &[input],
        &[true],
        &mut [&mut out],
        &[],
    );
    out
}

/// A copy taken while Analog's time glides, so its cutoff moves, plays on
/// exactly as the original: the cutoff and its filters' settings are state
/// (rule 30).
#[test]
fn analog_copies_while_its_clock_moves() {
    let input: Vec<f32> = (0..4_800).map(|n| (n as f32 * 0.05).sin() * 0.5).collect();
    let changes = [(Delay::MODE, 3.0), (Delay::FEEDBACK, 70.0), (Delay::TIME, 0.05)];
    let mut first = delay_with(&changes, 4_800);
    play(&mut first, &input);
    first.set_param(Delay::TIME, 0.2);
    play(&mut first, &input);
    let mut copy = delay_with(&changes, 4_800);
    copy.set_param(Delay::TIME, 0.2);
    assert!(copy.copy_state_from(&first));
    assert_eq!(copy.chain_hz, first.chain_hz);
    for _ in 0..4 {
        let (a, b) = (play(&mut first, &input), play(&mut copy, &input));
        assert!(a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()));
    }
    // The clock moved while they played.
    assert!(first.chain_hz < 6_000.0, "{}", first.chain_hz);
}

/// A copy taken inside Shimmer's interval blend, 360 frames into its 1440,
/// plays on exactly as the original: the blend and the warm shifters are
/// state (rule 30).
#[test]
fn shimmer_copies_inside_its_interval_blend() {
    let input: Vec<f32> = (0..4_800).map(|n| (n as f32 * 0.03).sin() * 0.5).collect();
    let changes = [(Delay::MODE, 5.0), (Delay::FEEDBACK, 70.0), (Delay::TIME, 0.05)];
    let mut first = delay_with(&changes, 4_800);
    play(&mut first, &input);
    first.set_param(Delay::INTERVAL, 1.0);
    play(&mut first, &input[..360]);
    assert_eq!(first.intervals.leaving(), Some(0), "the blend runs");
    let mut copy = delay_with(&changes, 4_800);
    copy.set_param(Delay::INTERVAL, 1.0);
    assert!(copy.copy_state_from(&first));
    assert_eq!(copy.intervals, first.intervals);
    for _ in 0..3 {
        let (a, b) = (play(&mut first, &input), play(&mut copy, &input));
        assert!(a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()));
    }
}

/// Reverse holds its window between 20 ms and 4 s, with `held` 1 at either
/// limit (rules 8 and 22).
#[test]
fn reverse_holds_its_window_between_20_ms_and_4_s() {
    assert_eq!(
        displays_after(&[(Delay::MODE, 4.0), (Delay::TIME, 6.0)], 120.0, 64),
        [4.0, 1.0]
    );
    assert_eq!(
        displays_after(&[(Delay::MODE, 4.0), (Delay::TIME, 0.005)], 120.0, 64),
        [0.02, 1.0]
    );
    assert_eq!(
        displays_after(&[(Delay::MODE, 4.0), (Delay::TIME, 1.0)], 120.0, 64),
        [1.0, 0.0]
    );
    // Taps left at 4 do not lengthen Reverse's floor: it plays one tap.
    let taps = [(Delay::MODE, 4.0), (Delay::TIME, 0.03), (Delay::TAPS, 4.0)];
    assert_eq!(displays_after(&taps, 120.0, 64), [0.03, 0.0]);
}

/// Change reaches only the modes that show it: Reverse left on Glide still
/// moves its main heads by Fade, so they sit on whole samples when Reverse
/// is left (rule 11).
#[test]
fn change_does_not_reach_reverse() {
    let mut delay = delay_with(&[(Delay::MODE, 4.0), (Delay::CHANGE, 1.0), (Delay::TIME, 0.1)], 64);
    run(&mut delay, 120.0, 64);
    delay.set_param(Delay::TIME, 0.2);
    // Within one 30 ms fade the heads are at their target, on a whole sample.
    for _ in 0..30 {
        run(&mut delay, 120.0, 64);
    }
    let heads = delay.sides[0].heads.moving_to();
    assert_eq!(heads.last(), 0.2 * f64::from(RATE));
    assert_eq!(delay.sides[0].heads.delay(), 0.2 * f64::from(RATE));
}

/// The Delay's help page, whose hand-written notes these tests pin.
const HELP_PAGE: &str = include_str!("../../../../../docs/modules/loom.fx.delay.md");

/// The help page says, word for word, what a player meets in Reverse: what
/// it hides, its swell and buzz, its tail at 100%, and a way to try it.
#[test]
fn the_help_page_says_what_reverse_does() {
    for words in [
        "Reverse plays one echo and has no wobble. Taps, Change and Wobble come back when you leave Reverse, with the values you set.",
        "Reverse swells at each splice. At very short times it turns into a buzz.",
        "At 100% feedback Reverse fades very slowly and settles into a buzz.",
        "Play short notes. Set Time to 1 s and Mix to 50%. Each note's echo swells into the note.",
    ] {
        assert!(HELP_PAGE.contains(words), "the help page lacks: {words}");
    }
}

/// The level, in dB, that Shimmer's low-pass `k` (0 before Octave up, 1
/// before Fifth up) passes a steady sine at `share` of the sample rate.
fn low_pass_db(k: usize, share: f64) -> f32 {
    let delay = delay_with(&[], 64);
    let mut sections = delay.sides[0].low_passes[k];
    let coefficients = delay.colour.low_passes[k];
    let (mut power_in, mut power_out) = (0.0f64, 0.0f64);
    for n in 0..48_000 {
        let x = (core::f64::consts::TAU * share * n as f64).sin() as f32;
        let mut y = x;
        for (section, &c) in sections.iter_mut().zip(&coefficients) {
            y = section.tick(y, c).low;
        }
        if n >= 24_000 {
            power_in += f64::from(x) * f64::from(x);
            power_out += f64::from(y) * f64::from(y);
        }
    }
    (10.0 * (power_out / power_in).log10()) as f32
}

/// Shimmer's low-passes are 8th-order Butterworths at `0.45 f_s / ratio`,
/// four SVF sections each, and pass each frequency as the sections' own
/// responses say, within 0.1 dB. Before Octave up, 0.3 f_s is at least
/// 30 dB down and 0.45 f_s at least 45 dB down; before Fifth up, 0.4 f_s is
/// at least 45 dB down (delay-effect.md, rule 24, criterion 21).
#[test]
fn shimmers_low_passes_cut_what_would_fold() {
    for (k, cutoff) in [(0, 0.225_f32), (1, 0.3)] {
        for share in [0.05_f32, 0.1, 0.2, cutoff, 1.1 * cutoff] {
            let wanted: f32 = loom_dsp::filter::butterworth_dampings::<4>()
                .iter()
                .map(|&d| svf::magnitude_db(svf::Response::Low, cutoff * RATE, d, share * RATE, RATE))
                .sum();
            let measured = low_pass_db(k, f64::from(share));
            assert!(
                (measured - wanted).abs() < 0.1,
                "low-pass {k} at {share} f_s: {measured} dB, wanted {wanted} dB"
            );
        }
    }
    assert!(low_pass_db(0, 0.3) <= -30.0, "{}", low_pass_db(0, 0.3));
    assert!(low_pass_db(0, 0.45) <= -45.0, "{}", low_pass_db(0, 0.45));
    assert!(low_pass_db(1, 0.4) <= -45.0, "{}", low_pass_db(1, 0.4));
}

/// Shimmer's low-passes delay the shifted echo a little at low frequencies:
/// 3 samples before Octave up and about 2 before Fifth up, their impulse
/// responses' centres. Octave down has none, so its echo is on `time`
/// (delay-effect.md, rule 23).
#[test]
fn shimmers_low_passes_delay_the_echo_by_a_few_samples() {
    let delay = delay_with(&[], 64);
    for (k, wanted) in [(0, 3.0), (1, 1.86)] {
        let mut sections = delay.sides[0].low_passes[k];
        let coefficients = delay.colour.low_passes[k];
        let (mut sum, mut moment) = (0.0f64, 0.0f64);
        for n in 0..4096 {
            let mut y = if n == 0 { 1.0 } else { 0.0 };
            for (section, &c) in sections.iter_mut().zip(&coefficients) {
                y = section.tick(y, c).low;
            }
            sum += f64::from(y);
            moment += n as f64 * f64::from(y);
        }
        let centre = moment / sum;
        assert!((centre - wanted).abs() < 0.01, "low-pass {k}: {centre} samples");
    }
}

/// Shimmer's main head reads the shifters' mean sooner, 1441 samples at
/// 48 kHz, so its shortest time is that plus 2 samples, held with `held` 1:
/// the readout says "held at 30 ms" (rules 8 and 23).
#[test]
fn shimmer_holds_its_time_above_the_shifters_window() {
    let floor = (1441.0 + 2.0) / RATE;
    assert_eq!(
        displays_after(&[(Delay::MODE, 5.0), (Delay::TIME, 0.01)], 120.0, 64),
        [floor, 1.0]
    );
    assert_eq!(
        displays_after(&[(Delay::MODE, 5.0), (Delay::TIME, 0.1)], 120.0, 64),
        [0.1, 0.0]
    );
    assert_eq!(delay_with(&[], 64).shimmer_shift, 1441.0);
}

/// Shimmer fades its main head whatever `change` holds: left on Glide, the
/// head still lands on its whole sample within one 30 ms fade (rule 11).
#[test]
fn shimmer_with_change_at_glide_still_fades() {
    let mut delay = delay_with(&[(Delay::MODE, 5.0), (Delay::CHANGE, 1.0), (Delay::TIME, 0.1)], 64);
    run(&mut delay, 120.0, 64);
    delay.set_param(Delay::TIME, 0.2);
    for _ in 0..30 {
        run(&mut delay, 120.0, 64);
    }
    let read = 0.2 * f64::from(RATE) - delay.shimmer_shift;
    assert_eq!(delay.sides[0].heads.delay(), read);
}

/// A modulated interval rounds to the nearest choice and is held to the
/// list, and a reset puts the interval in place with no blend running
/// (rule 30).
#[test]
fn the_interval_rounds_and_resets_without_a_blend() {
    assert_eq!(Delay::interval_of(1.4), 1);
    assert_eq!(Delay::interval_of(1.6), 2);
    assert_eq!(Delay::interval_of(7.0), 2);
    assert_eq!(Delay::interval_of(-3.0), 0);
    assert_eq!(Delay::interval_of(f32::NAN), 0);
    let mut delay = delay_with(&[(Delay::MODE, 5.0), (Delay::INTERVAL, 2.0)], 64);
    run(&mut delay, 120.0, 64);
    delay.set_param(Delay::INTERVAL, 0.0);
    run(&mut delay, 120.0, 64);
    assert!(delay.intervals.level(1440).is_some(), "a change blends");
    delay.reset();
    assert_eq!(delay.intervals, crate::fx::blend::Blend::new(0));
}

/// The help page says, word for word, what a player meets in Shimmer.
#[test]
fn the_help_page_says_what_shimmer_does() {
    for words in [
        "The repeats climb once per pass and get darker as the low-pass cuts them. Octave up is darker than Fifth up, by design. The echo is a little soft.",
        "A new Interval shifts the next repeat. Repeats already in the loop keep their pitch and fade away.",
        "At 100% feedback the repeats fade slowly, as the low-pass and the shifter keep a little loss on each pass.",
    ] {
        assert!(HELP_PAGE.contains(words), "the help page lacks: {words}");
    }
}

/// A copy of Shimmer's warm parts as they were before they moved to
/// loom-dsp: two 8th-order low-passes at 0.225 and 0.3 f_s, then three
/// shifters at 2, 3/2, and 1/2 over a 60 ms window (rules 23 to 25). The
/// code that runs now must give exactly what this gives, on the same
/// machine, so the move changes no output.
#[derive(Clone)]
struct OldShift {
    sections: [[svf::Svf; 4]; 2],
    coefficients: [[svf::Coefficients; 4]; 2],
    shifters: [PitchShifter; 3],
}

impl OldShift {
    /// The parts at `sample_rate`, cleared.
    fn new(sample_rate: f32) -> Self {
        Self {
            sections: [[svf::Svf::new(); 4]; 2],
            coefficients: [0.225_f32, 0.3].map(|share| {
                loom_dsp::filter::butterworth_dampings::<4>()
                    .map(|damping| svf::Coefficients::new(share * sample_rate, damping, sample_rate))
            }),
            shifters: [2.0, 1.5, 0.5].map(|ratio| PitchShifter::new(ratio, 0.060, sample_rate)),
        }
    }

    /// The old `shimmer::shift`: the low-passes, then the shifters.
    fn tick(&mut self, read: f32) -> [f32; 3] {
        let mut low = [read; 2];
        for ((low, sections), coefficients) in low.iter_mut().zip(&mut self.sections).zip(&self.coefficients) {
            for (section, &c) in sections.iter_mut().zip(coefficients) {
                *low = section.tick(*low, c).low;
            }
        }
        [
            self.shifters[0].tick(low[0]),
            self.shifters[1].tick(low[1]),
            self.shifters[2].tick(read),
        ]
    }

    /// Clears every section and shifter.
    fn reset(&mut self) {
        self.sections.iter_mut().flatten().for_each(svf::Svf::reset);
        self.shifters.iter_mut().for_each(PitchShifter::reset);
    }
}

/// The Delay's own warm parts on side 0, driven as the Delay drives them.
/// This is the one place the tests below reach the code that runs.
struct Live(Delay);

impl Live {
    /// A Delay at `sample_rate`, reset.
    fn new(sample_rate: f32) -> Self {
        let mut delay = Delay::new(&ModuleConfig {
            sample_rate,
            max_block: 64,
        });
        delay.reset();
        Self(delay)
    }

    /// One frame of the warm parts on `read`.
    fn tick(&mut self, read: f32) -> [f32; 3] {
        let delay = &mut self.0;
        shimmer::shift(&delay.colour, &mut delay.sides[0], &mut delay.memory[0].shifters, read)
    }

    /// Clears the warm parts, as the Delay's reset does.
    fn reset(&mut self) {
        self.0.reset();
    }

    /// Takes over `other`'s warm parts, as the Delay's copy does.
    fn copy_from(&mut self, other: &Self) -> bool {
        self.0.copy_state_from(&other.0)
    }
}

/// A test signal: a sweep from 50 Hz to 18 kHz over the run, plus seeded
/// noise at -20 dB, and every 0.25 s a step to 0.9 held for 10 ms, so the
/// low-passes ring and every shifter's heads cross.
fn shift_input(sample_rate: f32, frames: usize) -> Vec<f32> {
    let mut noise = loom_dsp::random::Rng::new(0x5eed);
    let rate = f64::from(sample_rate);
    let mut phase = 0.0f64;
    (0..frames)
        .map(|n| {
            let t = n as f64 / frames as f64;
            phase += 50.0 * (18_000.0f64 / 50.0).powf(t) / rate;
            let sweep = (core::f64::consts::TAU * phase.fract()).sin() as f32;
            let step = if n % (sample_rate as usize / 4) < sample_rate as usize / 100 {
                0.9
            } else {
                0.0
            };
            0.5 * sweep + 0.1 * noise.draw() + step
        })
        .collect()
}

/// Asserts that `live` and `old` give the same three outputs, bit for bit,
/// on every frame of `input`.
fn same_shifts(live: &mut Live, old: &mut OldShift, input: &[f32], what: &str) {
    for (n, &x) in input.iter().enumerate() {
        let (a, b) = (live.tick(x), old.tick(x));
        assert!(
            a.iter().zip(&b).all(|(a, b)| a.to_bits() == b.to_bits()),
            "{what}: frame {n}: {a:?} against {b:?}"
        );
    }
}

/// Shimmer's warm parts give exactly what the old `shimmer::shift` gave,
/// bit for bit, for 3 s at 44.1, 48, and 96 kHz: every interval's output,
/// since all three run in every mode (rules 23 to 25).
#[test]
fn shimmers_warm_parts_match_the_old_shift() {
    for sample_rate in [44_100.0, 48_000.0, 96_000.0] {
        let input = shift_input(sample_rate, 3 * sample_rate as usize);
        let (mut live, mut old) = (Live::new(sample_rate), OldShift::new(sample_rate));
        same_shifts(&mut live, &mut old, &input, &format!("{sample_rate} Hz"));
    }
}

/// A reset 1.5 s in clears the warm parts as the old code's reset did, and
/// both then run on alike.
#[test]
fn shimmers_warm_parts_reset_as_the_old_shift() {
    let input = shift_input(RATE, 3 * RATE as usize);
    let (first, second) = input.split_at(input.len() / 2);
    let (mut live, mut old) = (Live::new(RATE), OldShift::new(RATE));
    same_shifts(&mut live, &mut old, first, "before the reset");
    live.reset();
    old.reset();
    same_shifts(&mut live, &mut old, second, "after the reset");
}

/// A copy taken 1.3 s in takes over the warm parts: it then runs on as the
/// old code's copy does, bit for bit.
#[test]
fn shimmers_warm_parts_copy_as_the_old_shift() {
    let input = shift_input(RATE, 3 * RATE as usize);
    let (first, second) = input.split_at(input.len() * 13 / 30);
    let (mut live, mut old) = (Live::new(RATE), OldShift::new(RATE));
    same_shifts(&mut live, &mut old, first, "before the copy");
    let mut copy = Live::new(RATE);
    assert!(copy.copy_from(&live));
    let mut old_copy = old.clone();
    same_shifts(&mut copy, &mut old_copy, second, "the copy");
}

/// A copy taken in Clean, while Shimmer's parts only run warm, plays on
/// exactly as the original once both switch to Shimmer: the warm parts'
/// state is copied, though nothing heard holds it yet (rule 30).
#[test]
fn a_copy_taken_in_clean_shimmers_as_the_original() {
    let input: Vec<f32> = (0..4_800).map(|n| (n as f32 * 0.03).sin() * 0.5).collect();
    let changes = [(Delay::FEEDBACK, 70.0), (Delay::TIME, 0.05)];
    let mut first = delay_with(&changes, 4_800);
    play(&mut first, &input);
    let mut copy = delay_with(&changes, 4_800);
    assert!(copy.copy_state_from(&first));
    for delay in [&mut first, &mut copy] {
        delay.set_param(Delay::MODE, SHIMMER as f32);
    }
    for _ in 0..4 {
        let (a, b) = (play(&mut first, &input), play(&mut copy, &input));
        assert!(a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()));
    }
}

/// A Delay reset 0.3 s into Shimmer, at each interval, then plays exactly
/// as a new one: the reset clears every warm part (rule 30).
#[test]
fn a_shimmer_reset_mid_run_plays_as_a_new_delay() {
    let input: Vec<f32> = (0..4_800).map(|n| (n as f32 * 0.03).sin() * 0.5).collect();
    for interval in 0..3 {
        let changes = [
            (Delay::MODE, SHIMMER as f32),
            (Delay::FEEDBACK, 70.0),
            (Delay::TIME, 0.05),
            (Delay::INTERVAL, interval as f32),
        ];
        let mut used = delay_with(&changes, 4_800);
        for _ in 0..3 {
            play(&mut used, &input);
        }
        used.reset();
        let mut new = delay_with(&changes, 4_800);
        for _ in 0..4 {
            let (a, b) = (play(&mut used, &input), play(&mut new, &input));
            assert!(
                a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()),
                "interval {interval}"
            );
        }
    }
}
