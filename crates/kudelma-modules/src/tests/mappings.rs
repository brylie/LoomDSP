//! Checks over every built-in module's parameter ranges, mappings, and units.

use super::*;
use crate::{acoustic, distort, env, filter, fx, io, level, mix, osc};
use kudelma_core::{param, param_index};

/// Amplifier gain and Audio In gain are level trims, so a player reads
/// them in decibels: unity gain is 0 dB and silence is minus infinity
/// (#646, modulation.md, Parameter mapping).
#[test]
fn level_trims_read_in_decibels() {
    for key in [param!(level::AMP, "gain"), param!(io::AUDIO_IN, "gain")] {
        let (descriptor, name, param) = (key.descriptor(), key.name(), key.spec());
        assert_eq!(param.value_text(1.0), "0.0 dB", "{}.{name}", descriptor.id);
        assert_eq!(param.value_text(0.0), "−∞ dB", "{}.{name}", descriptor.id);
        assert_eq!(param.default_text(), "0.0 dB", "{}.{name}", descriptor.id);
    }
}

/// Every time that reaches 0 is on the time mapping, and the short times a
/// player wants get the travel: 10 ms sits at 20% or more of each knob, and
/// Fade's and Smoothing's defaults sit between 10% and 50% (module audit
/// A-28; modulation.md, Parameter mapping). Reverb's pre-delay is left out
/// of the default check: its 20 ms default is a room's gap, not a short
/// smoothing time.
#[test]
fn times_that_reach_0_use_the_time_mapping() {
    use kudelma_core::ParamMapping;
    for &key in TIMES_FROM_0 {
        let (id, name, param) = (key.descriptor().id, key.name(), key.spec());
        assert_eq!(
            param.options.mapping,
            ParamMapping::Time {
                floor: kudelma_core::TIME_FLOOR
            },
            "{id}.{name}"
        );
        let ten_ms = param.normalize(0.01);
        assert!(ten_ms >= 0.2, "{id}.{name}: 10 ms at {ten_ms}");
        if matches!(name, "fade" | "smoothing") {
            let default = param.normalize(param.default);
            assert!((0.1..=0.5).contains(&default), "{id}.{name}: default at {default}");
        }
    }
}

#[test]
fn parameters_in_hz_and_seconds_are_logarithmic() {
    use kudelma_core::ParamMapping;
    for descriptor in crate::ALL {
        for param in descriptor.params {
            // The times that reach 0 are on the time mapping, checked by
            // `times_that_reach_0_use_the_time_mapping`.
            if listed(TIMES_FROM_0, descriptor, param.name) {
                continue;
            }
            // The Envelope's delay and hold start at 0 (instant): linear with
            // a range switch (envelope.md, Ports and parameters), so the short range
            // gives short times the travel.
            if listed(
                &[param!(env::ENVELOPE, "delay"), param!(env::ENVELOPE, "hold")],
                descriptor,
                param.name,
            ) {
                assert_eq!(param.options.mapping, ParamMapping::Linear);
                continue;
            }
            // Bars and Bells' beats reach 0, where a pair stands still, and
            // are counted by the second like a tempo, not heard as a pitch
            // (bars-and-bells.md, Controls).
            if listed(&[param!(acoustic::BARS_AND_BELLS, "beats")], descriptor, param.name) {
                assert_eq!(param.options.mapping, ParamMapping::Linear);
                continue;
            }
            // The two Mixers' levels are faders, on the mixing-fader taper
            // (module-faces.md, The Levels face). The Matrix's crossings,
            // Amplifier gain, Audio In gain, the Envelope follower's gain, and
            // every effect's Output read in decibels (modulation.md,
            // Parameter mapping; ADR-0076, rule 2).
            let trim = listed(TRIMS_IN_DB, descriptor, param.name) || param.name == "output";
            let mixer = [&mix::MIXER, &mix::STEREO_MIXER]
                .iter()
                .any(|m| std::ptr::eq(*m, *descriptor));
            let crossing = std::ptr::eq(&crate::route::MATRIX, *descriptor) && param.name.starts_with("in");
            if mixer && param.name.starts_with("level") {
                assert_eq!(param.options.mapping, ParamMapping::Fader);
                continue;
            }
            if trim || crossing {
                assert_eq!(param.options.mapping, ParamMapping::Decibels { floor: -60.0 });
                continue;
            }
            // Tape's hiss is a noise's level, from far below a trim's floor
            // (tape.md, Parameters).
            if listed(&[param!(fx::tape::TAPE, "hiss")], descriptor, param.name) {
                assert_eq!(param.options.mapping, ParamMapping::Decibels { floor: -84.0 });
                continue;
            }
            // A ratio and a Q are heard as multiples, as a frequency is, and
            // so is Wandering Particle's speed: it sets how far the particle moves per
            // second, a rate over three decades like a frequency.
            let multiple = MULTIPLES;
            let expected = if matches!(param.unit, "Hz" | "s") || listed(multiple, descriptor, param.name) {
                ParamMapping::Logarithmic
            } else {
                ParamMapping::Linear
            };
            assert_eq!(param.options.mapping, expected, "{}.{}", descriptor.id, param.name);
        }
    }
}

/// Every built-in logarithmic parameter maps within 1e-6 of the formula in
/// modulation.md, worked out in double precision (#387).
#[test]
fn logarithmic_parameters_map_to_a_millionth() {
    use kudelma_core::ParamMapping;
    let mut checked = 0;
    for descriptor in crate::ALL {
        for param in descriptor.params {
            if param.options.mapping != ParamMapping::Logarithmic {
                continue;
            }
            checked += 1;
            let mapper = param.mapper();
            let (min, max) = (f64::from(param.min), f64::from(param.max));
            for step in 0..=10_000 {
                let t = step as f32 / 10_000.0;
                let exact = min * (max / min).powf(f64::from(t));
                let error = (f64::from(mapper.denormalize(t)) / exact - 1.0).abs();
                assert!(
                    error <= 1e-6,
                    "{}.{} at {t}: off by {error:e}",
                    descriptor.id,
                    param.name
                );
            }
        }
    }
    assert!(checked > 20, "{checked} logarithmic parameters");
}

/// A parameter in octaves is a whole number, since the modules round it
/// (module audit A-22, oscillators.md). Distances are the exceptions, since
/// they are not transpositions and so are continuous: the Filter Bank's
/// Spacing between bands (filters.md, Filter Bank), Formant's Spacing
/// between peaks (filters.md, Formant), and the Phaser's Depth, the width
/// of its sweep (phaser.md).
#[test]
fn octaves_are_whole_numbers() {
    let distances = [
        param!(filter::bank::BANK, "spacing"),
        param!(filter::formant::FORMANT, "spacing"),
        param!(fx::phaser::PHASER, "depth"),
    ];
    for descriptor in crate::ALL {
        for param in descriptor.params.iter().filter(|p| p.unit == "oct") {
            if listed(&distances, descriptor, param.name) {
                continue;
            }
            assert!(param.options.integer, "{} {}", descriptor.id, param.name);
        }
    }
}

/// A whole octave reads as a whole number, with no decimals: a Sine one
/// octave down reads "-1 oct" (module audit A-22).
#[test]
fn a_whole_octave_reads_whole() {
    let octave = &osc::OSCILLATOR.params[param_index!(osc::OSCILLATOR, "octave")];
    assert_eq!(octave.value_text(-1.0), "-1 oct");
    assert_eq!(octave.value_text(0.0), "0 oct");
}

/// No frequency knob goes past 20 kHz, where the modules hold every
/// frequency below half the sample rate (module audit A-20). The Bit
/// Reducer's rate is a sample rate, not a frequency in the sound: at or
/// above the engine's sample rate it takes every sample, so it reaches
/// 96 kHz (shapers.md, Bit Reducer parameters).
#[test]
fn frequencies_stop_at_20_khz() {
    let exceptions = [param!(distort::reducer::REDUCER, "rate")];
    for descriptor in crate::ALL {
        for param in descriptor.params.iter().filter(|p| p.unit == "Hz") {
            if listed(&exceptions, descriptor, param.name) {
                continue;
            }
            assert!(param.max <= 20_000.0, "{} {}: {}", descriptor.id, param.name, param.max);
        }
    }
}

/// A test that sets a share or a level trim by a number writes it in the
/// saved unit: a share from 0 to 1, never a percent, and a trim as a gain,
/// never in dB. The harness and the controller clamp what they are given,
/// so 55.0 for a share would quietly play as 100%. This reads every Rust
/// source in the workspace for a key or its index constant followed by a
/// number, and fails on one out of the key's range (Audit PR B,
/// condition 2).
#[test]
fn literal_shares_and_trims_are_in_their_saved_unit() {
    let shares = keys_of_one_kind(|p| p.reads_as_percent() && p.min >= -1.0 && p.max <= 1.0);
    let trims = keys_of_one_kind(|p| p.options.mapping.reads_in_decibels());
    let keys: std::collections::HashMap<&str, (f32, f32)> = shares
        .iter()
        .chain(&trims)
        .map(|&(key, min, max)| (key, (min, max)))
        .collect();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // kudelma-core and kudelma-test build their own descriptors for their tests,
    // with keys that mean other things there.
    let mut stack: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|crate_dir| !crate_dir.ends_with("kudelma-core") && !crate_dir.ends_with("kudelma-test"))
        .flat_map(|crate_dir| {
            [
                crate_dir.join("src"),
                crate_dir.join("tests"),
                crate_dir.join("benches"),
            ]
        })
        .filter(|dir| dir.is_dir())
        .collect();
    let mut wrong = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                for (key, after) in keys_in(line) {
                    let Some(&(min, max)) = keys.get(key.as_str()) else {
                        continue;
                    };
                    let value = number_after(line, after);
                    if value.is_some_and(|v| v < min || v > max) {
                        let place = path.strip_prefix(&root).unwrap_or(&path).display();
                        wrong.push(format!("{place}:{}: {key} {value:?}", n + 1));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "values outside the saved range:\n{}",
        wrong.join("\n")
    );
}

/// Saved values follow their unit (ADR-0076, rules 1 to 3): no parameter
/// has the unit "%"; a percent parameter is a share within -1 to 1, or a
/// factor on the short list whose convention reads past 100%; and a
/// parameter labelled Gain, Level, or Output reads in dB, with the decibel
/// mapping or as a number of dB. A number of dB is allowed only where the
/// value is itself a boost or a level of a made signal: an EQ band's gain
/// and Level Constant's level.
#[test]
fn saved_values_follow_their_unit() {
    let mut problems = Vec::new();
    for d in crate::registry().iter() {
        for p in d.params {
            if p.unit == "%" {
                problems.push(format!("{}.{}: the unit \"%\"", d.id, p.name));
            }
            if p.options.percent && (p.min < -1.0 || p.max > 1.0) && !listed(PERCENT_PAST_ONE, d, p.name) {
                problems.push(format!("{}.{}: a percent from {} to {}", d.id, p.name, p.min, p.max));
            }
            if names_a_level(p.label) {
                let mapped = p.options.mapping.reads_in_decibels();
                let in_db = p.unit == "dB" && listed(NUMBERS_OF_DB, d, p.name);
                if !(mapped || in_db) {
                    problems.push(format!("{}.{} \"{}\": does not read in dB", d.id, p.name, p.label));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
