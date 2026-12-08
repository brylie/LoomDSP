use super::super::{Absorber, INPUT_GAIN};
use super::*;
use crate::random::Rng;

/// Prime line lengths, as the network uses, with no modulation.
const LENGTHS: [usize; LINES] = [401, 449, 503, 557, 613, 673, 739, 811];

/// Settings for `LENGTHS` at absorption `absorption` on every line.
fn settings(absorption: &Absorption) -> Settings {
    let mut settings = Settings::new();
    for line in 0..LINES {
        settings.lengths[line] = LENGTHS[line] as f64;
        settings.set_absorption(line, absorption);
    }
    settings
}

/// A network sized for `LENGTHS`, with room for modulation.
fn network() -> Fdn {
    Fdn::new(LENGTHS.map(|n| n + 64), [64; LINES])
}

/// The energy every line holds: the samples at ages 1 to its length, which
/// are the ones it reads next.
fn energy(fdn: &Fdn) -> f64 {
    fdn.lines
        .iter()
        .zip(LENGTHS)
        .map(|(line, length)| {
            let newest = f64::from(line.newest()).powi(2);
            newest
                + (2..=length)
                    .map(|age| f64::from(line.read(age as f64)).powi(2))
                    .sum::<f64>()
        })
        .sum()
}

/// With a gain of 1 and no low-pass, the network is lossless: an impulse's
/// energy stays in the lines, to `f32` rounding, because the matrix is
/// orthogonal (rule 5).
#[test]
fn a_lossless_network_keeps_its_energy() {
    let mut fdn = network();
    let settings = settings(&Absorption {
        gain: 1.0,
        integrator_gain: None,
    });
    fdn.tick([0.01, 0.0], &settings, 0.0);
    let first = energy(&fdn);
    assert!((first / (4.0 * 0.01f64.powi(2)) - 1.0).abs() < 1e-6, "{first}");
    for _ in 0..20_000 {
        fdn.tick([0.0, 0.0], &settings, 0.0);
    }
    let last = energy(&fdn);
    assert!((last / first - 1.0).abs() < 1e-4, "{first} became {last}");
}

/// With the absorption for a decay, the energy in the lines falls 60 dB in
/// that decay, within 2%.
#[test]
fn the_energy_falls_60_db_in_the_decay() {
    let rate = 48_000.0;
    let decay = 0.5;
    let mut fdn = network();
    let absorber = Absorber::new(rate);
    let mut settings = Settings::new();
    for line in 0..LINES {
        settings.lengths[line] = LENGTHS[line] as f64;
        settings.set_absorption(line, &absorber.absorption(LENGTHS[line] as f64, decay, 0.0));
    }
    let mut noise = Rng::new(1);
    for _ in 0..2000 {
        let input = [noise.draw() - 0.5, noise.draw() - 0.5].map(|x| x * INPUT_GAIN);
        fdn.tick(input, &settings, 0.0);
    }
    let start = energy(&fdn);
    let frames = (decay * rate) as usize;
    for _ in 0..frames {
        fdn.tick([0.0, 0.0], &settings, 0.0);
    }
    let fallen = 10.0 * (energy(&fdn) / start).log10();
    assert!((fallen + 60.0).abs() < 60.0 * 0.02, "fell {fallen} dB in {decay} s");
}

/// A huge or non-finite input never puts more than 2 into a line, and the
/// network plays on normally once the input is normal again (rules 15, 16).
#[test]
fn lines_stay_within_the_ceiling_and_recover() {
    let mut fdn = network();
    let settings = settings(&Absorption {
        gain: 0.9,
        integrator_gain: Some(0.5),
    });
    let mut noise = Rng::new(9);
    for n in 0..20_000 {
        let input = match n % 1000 {
            0 => [f32::NAN, f32::INFINITY],
            1 => [f32::MAX, -f32::MAX],
            _ => [(noise.draw() - 0.5) * 1e6, (noise.draw() - 0.5) * 1e6],
        };
        let late = fdn.tick(input, &settings, 0.0);
        assert!(late.iter().all(|x| x.is_finite()), "frame {n}: {late:?}");
        for line in 0..LINES {
            assert!(
                fdn.newest(line).abs() <= 2.0,
                "frame {n}, line {line}: {}",
                fdn.newest(line)
            );
        }
    }
    let mut quiet = 0.0f32;
    for _ in 0..200_000 {
        let late = fdn.tick([0.0, 0.0], &settings, 0.0);
        quiet = late[0].abs().max(late[1].abs());
    }
    assert!(quiet < 1e-3, "the tail falls once the input stops: {quiet}");
}

/// The in-line all-passes are left out at share 0, so the network plays
/// exactly as one without them. At full share in a lossless network they keep
/// every frequency's level, so the tail neither dies nor grows.
#[test]
fn the_inline_stage_is_left_out_at_0_and_lossless_at_1() {
    let mut settings = settings(&Absorption {
        gain: 1.0,
        integrator_gain: None,
    });
    settings.inline_lengths = [31.0, 37.0, 41.0, 43.0, 47.0, 53.0, 59.0, 61.0];
    settings.inline_gain = 0.5;
    let mut plain = network();
    let mut with_stage = network();
    for n in 0..5000 {
        let input = [(n as f32 * 0.01).sin() * 0.01, 0.0];
        assert_eq!(
            plain.tick(input, &settings, 0.0),
            with_stage.tick(input, &settings, 0.0)
        );
    }
    let mut fdn = network();
    fdn.tick([0.01, 0.01], &settings, 1.0);
    let window = |fdn: &mut Fdn| {
        (0..48_000)
            .map(|_| f64::from(fdn.tick([0.0, 0.0], &settings, 1.0)[0]).powi(2))
            .sum::<f64>()
    };
    let early = window(&mut fdn);
    for _ in 0..10 {
        window(&mut fdn);
    }
    let late = window(&mut fdn);
    let change = 10.0 * (late / early).log10();
    assert!(change.abs() < 3.0, "the power moved {change} dB");
}

/// The modulation's sines keep their radius over a long run and start a
/// line's cycle at i/8.
#[test]
fn the_sines_keep_their_radius() {
    let mut fdn = network();
    let mut settings = settings(&Absorption {
        gain: 0.5,
        integrator_gain: None,
    });
    for line in 0..LINES {
        settings.set_rate(line, 0.3 + line as f64 * 0.1, 48_000.0);
    }
    settings.depth = 24.0;
    let (cos, sin) = fdn.sines[2];
    assert!(
        cos.abs() < 1e-12 && (sin - 1.0).abs() < 1e-12,
        "a quarter cycle: {cos}, {sin}"
    );
    for _ in 0..1_000_000 {
        fdn.tick([0.0, 0.0], &settings, 0.0);
    }
    for (cos, sin) in fdn.sines {
        assert!((cos.hypot(sin) - 1.0).abs() < 1e-9, "radius {}", cos.hypot(sin));
    }
}

/// A copy plays on bit for bit as the original, with the in-line all-passes
/// out (share 0) and in (share 1), a reset is a new network, and a network
/// of other lengths refuses a copy.
#[test]
fn copy_and_reset() {
    let mut settings = settings(&Absorption {
        gain: 0.9,
        integrator_gain: Some(0.3),
    });
    for line in 0..LINES {
        settings.set_rate(line, 0.5, 48_000.0);
    }
    settings.depth = 8.0;
    settings.inline_lengths = [31.0, 37.0, 41.0, 43.0, 47.0, 53.0, 59.0, 61.0];
    settings.inline_gain = 0.5;
    for share in [0.0, 1.0] {
        let mut a = network();
        for n in 0..3000 {
            a.tick([(n as f32 * 0.05).sin() * 0.03, 0.01], &settings, share);
        }
        let mut b = network();
        assert!(b.copy_from(&a));
        for _ in 0..3000 {
            let (x, y) = (
                a.tick([0.0, 0.0], &settings, share),
                b.tick([0.0, 0.0], &settings, share),
            );
            assert_eq!(x.map(f32::to_bits), y.map(f32::to_bits), "share {share}");
        }
        a.reset();
        assert_eq!(a, network());
    }
    let mut a = network();
    assert!(!a.copy_from(&Fdn::new(LENGTHS, [64; LINES])));
    assert!(!a.copy_from(&Fdn::new(LENGTHS.map(|n| n + 64), [65; LINES])));
    let bytes: usize = LENGTHS.iter().map(|n| (n + 64 + 4) * 4).sum::<usize>() + LINES * (64 + 4) * 4;
    assert_eq!(a.heap_bytes(), bytes);
}

/// The late output reads each line before its in-line all-pass (rule 10).
/// On the first pass the lines read silence, so what they write is the
/// same at share 0 and 1, and on the second pass each read is the same too:
/// a network that read after the all-pass would differ there. Only on the
/// third pass, once the all-pass has changed what was written, do the two
/// part.
#[test]
fn the_late_output_is_read_before_the_inline_stage() {
    let mut settings = settings(&Absorption {
        gain: 0.9,
        integrator_gain: None,
    });
    settings.inline_lengths = [31.0, 37.0, 41.0, 43.0, 47.0, 53.0, 59.0, 61.0];
    settings.inline_gain = 0.5;
    let (mut plain, mut with_stage) = (network(), network());
    let first_pass = LENGTHS[0];
    let mut rng = Rng::new(3);
    let mut differs = false;
    for n in 0..3 * first_pass {
        let input = [rng.draw() - 0.5, rng.draw() - 0.5];
        let (x, y) = (
            plain.tick(input, &settings, 0.0),
            with_stage.tick(input, &settings, 1.0),
        );
        if n < 2 * first_pass {
            assert_eq!(x.map(f32::to_bits), y.map(f32::to_bits), "frame {n}");
        } else {
            differs |= x != y;
        }
    }
    assert!(differs, "the stage changes what the lines hold on the third pass");
}

/// The gain read back is the one set, the matrix's 1/√2 taken out.
#[test]
fn the_gain_reads_back() {
    let mut settings = Settings::default();
    settings.set_absorption(
        3,
        &Absorption {
            gain: 0.75,
            integrator_gain: None,
        },
    );
    assert!((settings.gain(3) - 0.75).abs() < 1e-7);
}

/// Each line and its in-line all-pass hold the longest delay `new` was
/// given, so a caller can check a length fits before it sets it.
#[test]
fn each_line_and_all_pass_hold_what_new_was_given() {
    let inline: [usize; LINES] = core::array::from_fn(|line| 100 + 7 * line);
    let fdn = Fdn::new(LENGTHS, inline);
    for line in 0..LINES {
        assert_eq!(fdn.longest(line), LENGTHS[line]);
        assert_eq!(fdn.longest_inline(line), inline[line]);
    }
}

/// After an impulse and silence, at damping 0 and 0.5, with the in-line
/// all-passes in and out, the network holds no subnormal: every line holds
/// exactly 0, since writes below 1e-20 are flushed, and every absorption
/// filter is cleared, since it is reset once its input is 0 and its outputs
/// are below 1e-20. Without that reset the filters ring on in subnormals,
/// as they would in WebAssembly, which has no flush-to-zero (rule 16).
#[test]
fn a_silent_network_holds_no_subnormal() {
    let rate = 48_000.0;
    let absorber = Absorber::new(rate);
    for damping in [0.0, 0.5] {
        for inline_share in [0.0, 1.0] {
            let mut fdn = network();
            let mut settings = Settings::new();
            for line in 0..LINES {
                settings.lengths[line] = LENGTHS[line] as f64;
                settings.inline_lengths[line] = 32.0;
                settings.set_absorption(line, &absorber.absorption(LENGTHS[line] as f64, 0.3, damping));
            }
            settings.inline_gain = 0.5;
            fdn.tick([INPUT_GAIN, INPUT_GAIN], &settings, inline_share);
            for _ in 0..(20.0 * rate) as usize {
                fdn.tick([0.0, 0.0], &settings, inline_share);
            }
            let name = format!("damping {damping}, inline {inline_share}");
            for (line, length) in fdn.lines.iter().zip(LENGTHS) {
                assert!(
                    (1..=length + 64).all(|age| line.read(age as f64) == 0.0),
                    "{name}: a line holds something"
                );
            }
            assert!(
                fdn.filters.iter().all(|filter| *filter == Svf::new()),
                "{name}: an absorption filter holds {:?}",
                fdn.filters
            );
        }
    }
}
