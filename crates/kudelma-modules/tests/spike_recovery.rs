//! How long Dynamics and the All-Pass stay affected after a huge spike (#587).
//!
//! A steady sine plays, and a spike is held on one input, for 960 frames as
//! `extreme.rs` holds one, or for a second as a runaway feedback loop may. The recovery time is how long after the spike ends
//! the output's level, in windows of 10 ms, stays more than 1 dB away from a
//! clean render. Findings: `docs/research/2026-12-12-spike-recovery-and-bell.md`.
//!
//! The tests in the suite assert bounds. The ignored ones print the table of the
//! research snapshot, and some render minutes of audio, so they run by hand:
//! `cargo test --release -p kudelma-modules --test integration spike_recovery -- --ignored --nocapture`.

use kudelma_core::{InputKey, OutputKey, ParamKey, input, output, param};
use kudelma_modules::dynamics::DYNAMICS;
use kudelma_modules::eq::EQ;
use kudelma_modules::time::ALLPASS;
use kudelma_test::{Harness, Signal};

/// The sample rate of every render here.
const RATE: f32 = 48_000.0;

/// Where the spike starts: 0.1 s in, after the sine has settled the detector.
const SPIKE_START: usize = 4_800;

/// How long the spike is held, as in `extreme.rs`.
const SPIKE_FRAMES: usize = 960;

/// A long hold: one second, as a runaway feedback loop holds its value for as
/// long as it runs (ADR-0037).
const LONG_HOLD: usize = 48_000;

/// The window the level is read over: 10 ms.
const WINDOW: usize = 480;

/// How far from the clean level still counts as recovered, in dB.
const WITHIN_DB: f32 = 1.0;

/// The size of the steady sine: -12 dBFS, about 382 Hz.
const SINE: f32 = 0.25;

/// A steady sine with `spike` held for `hold` frames, or no spike.
fn signal(spike: Option<f32>, hold: usize) -> Signal {
    Signal::from_fn(move |frame| match spike {
        Some(value) if (SPIKE_START..SPIKE_START + hold).contains(&frame) => value,
        _ => SINE * (frame as f32 * 0.05).sin(),
    })
}

/// The RMS level of `samples` in dB, with silence read as -200 dB.
fn level_db(samples: &[f32]) -> f32 {
    let power = samples.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / samples.len() as f64;
    if power > 0.0 {
        (10.0 * power.log10()) as f32
    } else {
        -200.0
    }
}

/// Seconds from the end of the spike until `spiked` stays within
/// [`WITHIN_DB`] of `clean`, window by window, for a spike held `hold`
/// frames. `None` if it never does inside the render.
fn recovery_seconds(clean: &[f32], spiked: &[f32], hold: usize) -> Option<f32> {
    let end = SPIKE_START + hold;
    let windows = (clean.len() - end) / WINDOW;
    let last_bad = (0..windows).rev().find(|w| {
        let range = end + w * WINDOW..end + (w + 1) * WINDOW;
        (level_db(&spiked[range.clone()]) - level_db(&clean[range])).abs() > WITHIN_DB
    });
    match last_bad {
        None => Some(0.0),
        Some(w) if w + 1 == windows => None,
        Some(w) => Some(((w + 1) * WINDOW) as f32 / RATE),
    }
}

/// One measured setting: a module's main input and output, its parameters,
/// the input the spike goes to, how long it is held, and how long to render.
struct Case {
    main: InputKey,
    out: OutputKey,
    params: &'static [(ParamKey, f32)],
    input: InputKey,
    hold: usize,
    seconds: f64,
}

impl Case {
    /// A render of this case with `spike` on its input, and the sine on `in`.
    fn render(&self, spike: Option<f32>) -> Vec<f32> {
        let harness = Harness::new(self.main.descriptor())
            .sample_rate(RATE)
            .seconds(self.seconds);
        let harness = if self.input == self.main {
            harness.input(self.main, signal(spike, self.hold))
        } else {
            harness
                .input(self.main, signal(None, 0))
                .input(self.input, signal(spike, self.hold))
        };
        let harness = self
            .params
            .iter()
            .fold(harness, |h, (key, value)| h.param(*key, *value));
        harness.render().output(self.out).to_vec()
    }

    /// Seconds to recover after `spike`.
    fn recovery(&self, spike: f32) -> Option<f32> {
        recovery_seconds(&self.render(None), &self.render(Some(spike)), self.hold)
    }
}

/// Dynamics in Compress at its defaults.
const COMPRESS: Case = Case {
    main: input!(DYNAMICS, "in"),
    out: output!(DYNAMICS, "out"),
    params: &[],
    input: input!(DYNAMICS, "in"),
    hold: SPIKE_FRAMES,
    seconds: 3.0,
};

/// Dynamics in Limit at its defaults.
const LIMIT: Case = Case {
    main: input!(DYNAMICS, "in"),
    out: output!(DYNAMICS, "out"),
    params: &[(param!(DYNAMICS, "mode"), 1.0)],
    input: input!(DYNAMICS, "in"),
    hold: SPIKE_FRAMES,
    seconds: 3.0,
};

/// The All-Pass at its defaults.
const ALL_PASS: Case = Case {
    main: input!(ALLPASS, "in"),
    out: output!(ALLPASS, "out"),
    params: &[],
    input: input!(ALLPASS, "in"),
    hold: SPIKE_FRAMES,
    seconds: 3.0,
};

/// Prints the recovery for each setting, for the research snapshot. A full
/// scale hit (1.0) is the yardstick: a real signal can do that much.
#[test]
#[ignore = "measurement for the research snapshot; renders minutes of audio"]
fn print_recovery_table() {
    let cases: &[(&str, Case)] = &[
        ("Dynamics Compress, defaults", COMPRESS),
        (
            "Dynamics Compress, release 2 s",
            Case {
                params: &[(param!(DYNAMICS, "release"), 2.0)],
                seconds: 20.0,
                ..COMPRESS
            },
        ),
        (
            "Dynamics Compress, RMS",
            Case {
                params: &[(param!(DYNAMICS, "detect"), 1.0)],
                ..COMPRESS
            },
        ),
        (
            "Dynamics Compress, sidechain",
            Case {
                input: input!(DYNAMICS, "sidechain"),
                ..COMPRESS
            },
        ),
        ("Dynamics Limit, defaults", LIMIT),
        (
            "Dynamics Limit, release 2 s",
            Case {
                params: &[(param!(DYNAMICS, "mode"), 1.0), (param!(DYNAMICS, "release"), 2.0)],
                seconds: 20.0,
                ..LIMIT
            },
        ),
        (
            "Dynamics Expand, defaults",
            Case {
                params: &[(param!(DYNAMICS, "mode"), 2.0)],
                ..COMPRESS
            },
        ),
        (
            "Dynamics Gate, defaults",
            Case {
                params: &[(param!(DYNAMICS, "mode"), 3.0)],
                ..COMPRESS
            },
        ),
        (
            "Dynamics Duck, defaults",
            Case {
                params: &[(param!(DYNAMICS, "mode"), 4.0)],
                ..COMPRESS
            },
        ),
        (
            "Dynamics Compress, release 2 s, held 1 s",
            Case {
                params: &[(param!(DYNAMICS, "release"), 2.0)],
                hold: LONG_HOLD,
                seconds: 20.0,
                ..COMPRESS
            },
        ),
        (
            "Dynamics Gate, RMS, sine under the threshold",
            Case {
                params: &[
                    (param!(DYNAMICS, "mode"), 3.0),
                    (param!(DYNAMICS, "detect"), 1.0),
                    (param!(DYNAMICS, "threshold"), -9.0),
                ],
                ..COMPRESS
            },
        ),
        (
            "Dynamics Expand, RMS, sine under the threshold",
            Case {
                params: &[
                    (param!(DYNAMICS, "mode"), 2.0),
                    (param!(DYNAMICS, "detect"), 1.0),
                    (param!(DYNAMICS, "threshold"), -9.0),
                ],
                ..COMPRESS
            },
        ),
        (
            "EQ, 24 dB low cut at 40 Hz",
            Case {
                main: input!(EQ, "in"),
                out: output!(EQ, "out"),
                input: input!(EQ, "in"),
                params: &[(param!(EQ, "low_slope"), 2.0)],
                ..COMPRESS
            },
        ),
        (
            "EQ, 24 dB low cut at 10 Hz",
            Case {
                main: input!(EQ, "in"),
                out: output!(EQ, "out"),
                input: input!(EQ, "in"),
                params: &[(param!(EQ, "low_slope"), 2.0), (param!(EQ, "low_cut"), 10.0)],
                ..COMPRESS
            },
        ),
        ("All-Pass, defaults (10 ms, 50%)", ALL_PASS),
        (
            "All-Pass, 10 ms, 95%",
            Case {
                params: &[(param!(ALLPASS, "feedback"), 0.95)],
                seconds: 10.0,
                ..ALL_PASS
            },
        ),
        (
            "All-Pass, 200 ms, 50%",
            Case {
                params: &[(param!(ALLPASS, "time"), 0.2)],
                seconds: 10.0,
                ..ALL_PASS
            },
        ),
        (
            "All-Pass, 200 ms, 95%",
            Case {
                params: &[(param!(ALLPASS, "time"), 0.2), (param!(ALLPASS, "feedback"), 0.95)],
                seconds: 200.0,
                ..ALL_PASS
            },
        ),
        (
            "All-Pass, 200 ms, 95%, held 1 s",
            Case {
                params: &[(param!(ALLPASS, "time"), 0.2), (param!(ALLPASS, "feedback"), 0.95)],
                hold: LONG_HOLD,
                seconds: 200.0,
                ..ALL_PASS
            },
        ),
    ];
    println!("| Setting | After a full-scale hit | After f32::MAX (held at 1e15) |");
    println!("|---|---|---|");
    let show = |t: Option<f32>| t.map_or("not within the render".to_string(), |t| format!("{t:.2} s"));
    for (name, case) in cases {
        println!(
            "| {name} | {} | {} |",
            show(case.recovery(1.0)),
            show(case.recovery(f32::MAX))
        );
    }
}

/// Seconds `case` takes to recover after `f32::MAX`, which must be found.
fn recovers(case: Case) -> f32 {
    case.recovery(f32::MAX).expect("recovers inside the render")
}

/// Compress at its defaults recovers as after a +24 dB key, about 2.3 release
/// times, not 4.3 as from a 300 dB one (dynamics rule 6).
#[test]
fn dynamics_recovers_from_a_huge_spike_as_from_the_key_ceiling() {
    let seconds = recovers(COMPRESS);
    assert!(seconds < 0.45, "{seconds} s");
    let seconds = recovers(Case {
        params: &[(param!(DYNAMICS, "detect"), 1.0)],
        ..COMPRESS
    });
    assert!(seconds < 0.7, "RMS: {seconds} s");
}

/// Limit releases from the gain a +24 dB key leaves, not from 318 dB down.
#[test]
fn limit_releases_from_the_key_ceiling_after_a_huge_spike() {
    let seconds = recovers(LIMIT);
    assert!(seconds < 0.45, "{seconds} s");
}

/// The All-Pass holds its input at +60 dB, so at its defaults a spike rings
/// down in well under the 0.25 s `extreme.rs` allows, and at 95% feedback in
/// under 2 s, not 7 (delay rule 12).
#[test]
fn all_pass_rings_down_from_the_input_hold() {
    let seconds = recovers(ALL_PASS);
    assert!(seconds < 0.25, "{seconds} s");
    let seconds = recovers(Case {
        params: &[(param!(ALLPASS, "feedback"), 0.95)],
        seconds: 4.0,
        ..ALL_PASS
    });
    assert!(seconds < 2.0, "95%: {seconds} s");
}

/// Below the hold, the All-Pass is the same linear filter: a signal 512 times
/// louder (+54 dB) gives 512 times the output, bit for bit. A power of two
/// scales every sum exactly, so only a held input could differ.
#[test]
fn all_pass_is_unchanged_below_the_input_hold() {
    let quiet = |frame: usize| (frame as f32 * 0.05).sin();
    let render = |scale: f32| {
        Harness::new(&ALLPASS)
            .sample_rate(RATE)
            .seconds(0.5)
            .param(param!(ALLPASS, "feedback"), 0.9)
            .input(
                input!(ALLPASS, "in"),
                Signal::from_fn(move |frame| scale * quiet(frame)),
            )
            .render()
            .output(output!(ALLPASS, "out"))
            .to_vec()
    };
    let (loud, clean) = (render(512.0), render(1.0));
    for (i, (a, b)) in loud.iter().zip(&clean).enumerate() {
        assert_eq!(a.to_bits(), (b * 512.0).to_bits(), "frame {i}: {a} against {b}");
    }
}
