use super::*;
use crate::fft::{Complex, Fft};
use crate::testing::RATE;

/// `seconds` of a sine at `hz` with amplitude `amplitude`.
fn sine(hz: f64, amplitude: f64, seconds: f64) -> Vec<f32> {
    let frames = (seconds * f64::from(RATE)) as usize;
    (0..frames)
        .map(|n| (amplitude * (TAU * hz * n as f64 / f64::from(RATE)).sin()) as f32)
        .collect()
}

/// `seconds` of a band-limited saw at `hz`: every harmonic below half the
/// sample rate, at `1 / n`, scaled to a peak near 0.5.
fn saw(hz: f64, seconds: f64) -> Vec<f32> {
    let frames = (seconds * f64::from(RATE)) as usize;
    let top = (f64::from(RATE) / 2.0 / hz) as usize;
    (0..frames)
        .map(|n| {
            let t = TAU * hz * n as f64 / f64::from(RATE);
            let sum: f64 = (1..=top).map(|h| (h as f64 * t).sin() / h as f64).sum();
            (0.3 * sum) as f32
        })
        .collect()
}

/// The sub tone for `input` at `division`.
fn render(input: &[f32], division: u32) -> Vec<f32> {
    let mut sub = Subharmonic::new(RATE);
    input.iter().map(|&x| sub.tick(x, division)).collect()
}

/// The magnitude spectrum of the last 65,536 frames of `signal`, under a
/// four-term Blackman-Harris window, whose side lobes are 92 dB down, and
/// the width of a bin in Hz.
fn spectrum(signal: &[f32]) -> (Vec<f64>, f64) {
    let n = 1 << 16;
    let tail = &signal[signal.len() - n..];
    let (a0, a1, a2, a3) = (0.358_75, 0.488_29, 0.141_28, 0.011_68);
    let mut points: Vec<Complex> = tail
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let t = TAU * i as f64 / n as f64;
            let w = a0 - a1 * t.cos() + a2 * (2.0 * t).cos() - a3 * (3.0 * t).cos();
            Complex::new(f64::from(x) * w, 0.0)
        })
        .collect();
    Fft::new(n).forward(&mut points);
    let magnitudes = points[..n / 2].iter().map(|c| c.re.hypot(c.im)).collect();
    (magnitudes, f64::from(RATE) / n as f64)
}

/// Checks the spectrum of `signal` peaks at `hz` within a bin, and every
/// component more than 6 bins away is at least 40 dB under the peak.
fn pure_at(signal: &[f32], hz: f64) {
    let (magnitudes, bin) = spectrum(signal);
    let (peak_bin, peak) = magnitudes
        .iter()
        .enumerate()
        .fold((0, 0.0), |best, (i, &m)| if m > best.1 { (i, m) } else { best });
    let found = peak_bin as f64 * bin;
    assert!((found - hz).abs() <= bin, "peak at {found} Hz, wanted {hz}");
    let worst = magnitudes
        .iter()
        .enumerate()
        .filter(|(i, _)| i.abs_diff(peak_bin) > 6)
        .map(|(_, &m)| m)
        .fold(0.0, f64::max);
    let db = 20.0 * (worst / peak).log10();
    assert!(db <= -40.0, "{hz} Hz: the next component is {db} dB under");
}

/// Criterion 1: a 110 Hz sine, Division 2, peaks at 55 Hz with everything
/// else 40 dB under; Division 3 at 36.7 Hz.
#[test]
fn a_sine_gives_a_pure_sub_tone() {
    let input = sine(110.0, 0.5, 2.0);
    pure_at(&render(&input, 2), 55.0);
    pure_at(&render(&input, 3), 110.0 / 3.0);
}

/// Criterion 2: a 110 Hz saw gives the same, within 1 cent of `f /
/// division`.
#[test]
fn a_saw_gives_the_same_sub_tone() {
    let input = saw(110.0, 2.0);
    for division in [2, 3] {
        let mut sub = Subharmonic::new(RATE);
        let out: Vec<f32> = input.iter().map(|&x| sub.tick(x, division)).collect();
        let wanted = 110.0 / f64::from(division);
        let cents = 1_200.0 * (f64::from(sub.frequency().unwrap()) / wanted).log2();
        assert!(cents.abs() < 1.0, "division {division}: {cents} cents");
        pure_at(&out, wanted);
    }
}

/// Criterion 3: at every `division`-th upward crossing of a steady input,
/// the sub tone's phase is within 0.01 of 0.
#[test]
fn the_phase_locks_to_the_input() {
    for (hz, division) in [(110.0, 2), (110.0, 3), (55.0, 4), (440.0, 8), (1000.0, 2), (1000.0, 8)] {
        let input = sine(hz, 0.5, 1.0);
        let mut sub = Subharmonic::new(RATE);
        let mut phases = Vec::new();
        for (n, &x) in input.iter().enumerate() {
            let before = sub.phase();
            sub.tick(x, division);
            // An upward crossing of the input between frames n - 1 and n.
            if n > 0 && input[n - 1] < 0.0 && x >= 0.0 {
                let fraction = f64::from(-input[n - 1]) / f64::from(x - input[n - 1]);
                let step = (sub.phase() - before).rem_euclid(1.0);
                phases.push((sub.phase() - (1.0 - fraction) * step).rem_euclid(1.0));
            }
        }
        // Once locked, every `division`-th crossing is at phase 0.
        let settled = &phases[phases.len() / 2..];
        let at_zero = settled.iter().filter(|&&p| p.min(1.0 - p) < 0.01).count();
        assert!(
            at_zero >= settled.len() / division as usize,
            "{hz} Hz / {division}: {at_zero} of {} near 0: {:?}",
            settled.len(),
            &settled[..8]
        );
        for &p in settled {
            let nearest = (p * f64::from(division)).round() / f64::from(division);
            assert!((p - nearest).abs() < 0.01, "{hz} Hz / {division}: phase {p}");
        }
    }
}

/// Criterion 4 and rule 5: silence gives exact zeros from `new`, from
/// `reset`, and after the level falls.
#[test]
fn silence_gives_exact_zeros() {
    let mut sub = Subharmonic::new(RATE);
    assert!((0..48_000).all(|_| sub.tick(0.0, 2) == 0.0));
    let input = sine(110.0, 0.5, 0.5);
    for &x in &input {
        sub.tick(x, 2);
    }
    assert!(sub.frequency().is_some());
    // The level falls with a 50 ms time constant from 0.5 to the flush at
    // 1e-20, about 45 time constants: 2.3 s.
    let mut last = 1.0;
    for _ in 0..3 * 48_000 {
        last = sub.tick(0.0, 2);
    }
    assert_eq!(last, 0.0);
    assert_eq!(sub.frequency(), None);
    for &x in &input {
        sub.tick(x, 2);
    }
    sub.reset();
    assert_eq!(sub, Subharmonic::new(RATE));
}

/// Rule 4: the sub tone's level follows the input's.
#[test]
fn the_level_follows_the_input() {
    for amplitude in [0.1, 0.5] {
        let out = render(&sine(110.0, amplitude, 1.0), 2);
        let peak = out[24_000..].iter().fold(0.0_f32, |m, y| m.max(y.abs()));
        assert!(
            (f64::from(peak) - amplitude).abs() < 0.01 * amplitude,
            "{amplitude}: {peak}"
        );
    }
}

/// The largest step between two frames of `out` from frame `from` on.
fn largest_step(out: &[f32], from: usize) -> f32 {
    out[from..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// Rule 7: a division change fades linearly from the old sub tone to the
/// new over 10 ms, so no step is larger than the old tone's own slope plus the
/// fade's. At 440 Hz the new tone's lock lands a lag after the crossing, so
/// a switch without the fade jumped by up to 43% of the level.
#[test]
fn a_division_change_crossfades() {
    for hz in [110.0, 440.0] {
        for new in [3, 8] {
            let input = sine(hz, 0.5, 1.0);
            let mut sub = Subharmonic::new(RATE);
            let mut out = Vec::new();
            for (n, &x) in input.iter().enumerate() {
                out.push(sub.tick(x, if n < 24_000 { 2 } else { new }));
            }
            assert_eq!(sub.division(), new);
            let before = largest_step(&out[12_000..24_000], 0);
            let after = largest_step(&out, 24_000);
            // The fade's linear gains move by 1 over 10 ms, at a level of
            // 0.5, on each of two tones.
            let fade = 2.0 * 0.5 / (0.01 * RATE);
            assert!(
                after < before + fade,
                "{hz} Hz, 2 to {new}: {after} against {before} + {fade}"
            );
        }
    }
}

/// Rules 3 and 4: a stop never steps the sub tone. The stop sweeps 16
/// phases of the input at 55, 110, and 440 Hz, abrupt and with a 10 ms
/// linear release. A crossing during the stop, such as the detection
/// copy's ring, only trims the phase over a cycle, so every step stays
/// within twice the tone's own largest slope, `level × 2π f / division`
/// per frame. Two periods and 50 ms after the stop the level is at most
/// `e^-1` of what it was.
#[test]
fn a_stop_never_steps() {
    for hz in [55.0, 110.0, 440.0] {
        let slope = 0.5 * std::f32::consts::TAU * hz as f32 / 2.0 / RATE;
        for release in [0usize, 480] {
            for k in 0..16 {
                let period = f64::from(RATE) / hz;
                let stop = 12_000 + (k as f64 * period / 16.0) as usize;
                let input: Vec<f32> = sine(hz, 0.5, 0.75)
                    .into_iter()
                    .enumerate()
                    .map(|(n, x)| {
                        let gain = if n < stop {
                            1.0
                        } else if release == 0 {
                            0.0
                        } else {
                            (1.0 - (n - stop) as f32 / release as f32).max(0.0)
                        };
                        x * gain
                    })
                    .collect();
                let out = render(&input, 2);
                let after = largest_step(&out, stop);
                assert!(
                    after <= 2.0 * slope,
                    "{hz} Hz, release {release}, phase {k}/16: {after} against {slope}"
                );
                let late = stop + release + (2.0 * period) as usize + 2_400;
                let peak = out[late..late + 480].iter().fold(0.0_f32, |m, y| m.max(y.abs()));
                assert!(peak < 0.5 * (-1.0_f32).exp() * 1.05, "{hz} Hz: {peak}");
            }
        }
    }
}

/// Rule 5: a new note after 0.2 s of silence plays nothing of the old
/// pitch. The forget fades the old tone out and drops its period, so the
/// sub is silent until the new period is found, and then plays half of it.
#[test]
fn a_new_note_after_a_rest_starts_silent() {
    let mut input = sine(110.0, 0.5, 0.3);
    input.extend(std::iter::repeat_n(0.0, 9_600));
    let start = input.len();
    input.extend(sine(55.0, 0.5, 1.6));
    let mut sub = Subharmonic::new(RATE);
    let mut locked = None;
    let mut out = Vec::with_capacity(input.len());
    for (n, &x) in input.iter().enumerate() {
        let y = sub.tick(x, 2);
        out.push(y);
        if n >= start && locked.is_none() {
            match sub.frequency() {
                Some(hz) => locked = Some((n, hz)),
                None => assert!(y.abs() <= 0.05, "frame {}: {y} before the lock", n - start),
            }
        }
    }
    let (at, hz) = locked.expect("the new note locks");
    assert!((hz - 27.5).abs() < 0.3, "{hz} Hz");
    // Three cycles of the new note: one to start, two to confirm.
    assert!(
        at - start <= (3.2 * f64::from(RATE) / 55.0) as usize,
        "{} frames",
        at - start
    );
    // Then the sub that plays is half the new note.
    pure_at(&out[start + 9_600..], 27.5);
}

/// Rules 3 and 5: a note out of silence starts its sub tone with no step,
/// at every division. The first lock sets the phase, and the gate opens
/// over 10 ms, so each step stays within twice the tone's own slope plus
/// the gate's.
#[test]
fn a_note_out_of_silence_starts_without_a_step() {
    for division in [2, 3, 4, 8] {
        for hz in [110.0, 440.0, 1000.0] {
            let mut input = vec![0.0; 2_400];
            input.extend(sine(hz, 0.5, 0.25));
            let out = render(&input, division);
            let slope = 0.5 * std::f32::consts::TAU * hz as f32 / division as f32 / RATE;
            let gate = 0.5 / (0.01 * RATE);
            let step = largest_step(&out, 2_400);
            assert!(
                step <= 2.0 * slope + gate,
                "{hz} Hz / {division}: {step} against {slope} + {gate}"
            );
        }
    }
}

/// Rule 1: a period outside 20 Hz to 2 kHz is ignored.
#[test]
fn periods_outside_the_range_are_ignored() {
    let out = render(&sine(3_000.0, 0.5, 0.5), 2);
    assert!(out.iter().all(|&y| y == 0.0));
}

/// Rules 1 and 5: a burst too short to confirm a period leaves nothing for
/// the next note. After 0.2 s of rest the new note's first interval waits
/// for its own confirmation, so it locks at its third crossing, not at its
/// second against the burst's unconfirmed interval.
#[test]
fn a_rest_drops_an_unconfirmed_period() {
    let period = f64::from(RATE) / 110.0;
    for cycles in [1.6, 2.2, 2.6] {
        let mut input = sine(110.0, 0.5, cycles / 110.0);
        input.extend(std::iter::repeat_n(0.0, 9_600));
        let start = input.len();
        input.extend(sine(110.0, 0.5, 0.2));
        let mut sub = Subharmonic::new(RATE);
        let mut locked = None;
        for (n, &x) in input.iter().enumerate() {
            sub.tick(x, 2);
            if n >= start && locked.is_none() && sub.frequency().is_some() {
                locked = Some(n - start);
            }
        }
        let at = locked.expect("the note locks") as f64;
        assert!(
            at >= 1.8 * period,
            "burst of {cycles} cycles: locked {} periods in",
            at / period
        );
    }
}
