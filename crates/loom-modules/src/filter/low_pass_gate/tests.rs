use super::*;
use crate::filter::test_support::{CONFIG, RATE, amplitude_at, params_with, process, sine, spoken, with_params};

/// A Low-Pass Gate with `params` set over the defaults.
fn gate(params: &[(usize, f32)]) -> LowPassGate {
    with_params(LowPassGate::new(&CONFIG), params)
}

/// Frames in `seconds`.
fn frames(seconds: f64) -> usize {
    (seconds * f64::from(RATE)).round() as usize
}

/// Runs `module` over `input` with the `open` and `trigger` jacks, in
/// blocks of 512.
fn run_gate(module: &mut LowPassGate, input: &[f32], open: &[f32], trigger: &[f32]) -> Vec<f32> {
    process(module, &[input, open, trigger], 1, 512).remove(0)
}

/// Open 0 settles to exact zeros in Both and Amplifier only, after the gate
/// has been open (rule 24).
#[test]
fn a_closed_gate_settles_to_exact_zeros() {
    for mode in [0.0, 2.0] {
        let mut module = gate(&[(LowPassGate::MODE, mode)]);
        let input = sine(220.0, 0.5, 3.0);
        let open: Vec<f32> = (0..input.len())
            .map(|n| if n < frames(0.1) { 1.0 } else { 0.0 })
            .collect();
        let out = run_gate(&mut module, &input, &open, &vec![0.0; input.len()]);
        let tail = &out[out.len() - frames(0.5)..];
        assert!(tail.iter().all(|&y| y == 0.0), "mode {mode}");
    }
}

/// Zeros in give exact zeros out, from new and after reset (rule 6).
#[test]
fn silence_in_gives_silence_out() {
    let mut module = gate(&[(LowPassGate::OPEN, 1.0)]);
    let zeros = vec![0.0; frames(0.5)];
    assert!(run_gate(&mut module, &zeros, &zeros, &zeros).iter().all(|&y| y == 0.0));
    module.reset();
    assert!(run_gate(&mut module, &zeros, &zeros, &zeros).iter().all(|&y| y == 0.0));
}

/// At Open 50% settled, Amplifier only passes the input at `0.5²`: -12 dB
/// within 0.1 dB (rule 21).
#[test]
fn half_open_is_twelve_db_down_in_amplifier_only() {
    let mut module = gate(&[(LowPassGate::MODE, 2.0), (LowPassGate::OPEN, 0.5)]);
    let input = sine(1_000.0, 0.5, 1.0);
    let out = run_gate(&mut module, &input, &vec![0.0; input.len()], &vec![0.0; input.len()]);
    let db = 20.0 * (amplitude_at(&out, 1_000.0) / 0.5).log10();
    assert!((db - 20.0 * 0.25f64.log10()).abs() < 0.1, "{db}");
}

/// The control `r` after each frame of a strike with Decay `decay`, in
/// Amplifier only with a DC input of 1, so the output is `r²`.
fn strike_response(decay: f32, seconds: f64) -> Vec<f32> {
    let mut module = gate(&[(LowPassGate::MODE, 2.0), (LowPassGate::DECAY, decay)]);
    let n = frames(seconds);
    let mut trigger = vec![0.0; n];
    trigger[frames(0.01)..frames(0.02)].fill(1.0);
    let out = run_gate(&mut module, &vec![1.0; n], &vec![0.0; n], &trigger);
    out.iter().map(|y| y.sqrt()).collect()
}

/// A strike rises within 5 ms: from the rising edge, `r` reaches 95% of
/// its peak within 5 ms, for short and long decays (rule 22). The peak is
/// below 1 because the strike starts falling at once.
#[test]
fn a_strike_rises_within_five_ms() {
    for decay in [0.05_f32, 0.4, 5.0] {
        let r = strike_response(decay, 0.1);
        let start = frames(0.01);
        let peak = r[start..].iter().copied().fold(0.0, f32::max);
        let risen = r[start..]
            .iter()
            .position(|&v| v >= 0.95 * peak)
            .expect("the strike rises");
        assert!(risen <= frames(0.005), "decay {decay}: {risen} frames");
    }
}

/// A strike's output falls to -60 dB at Decay within 10%, for Decay 0.4 s
/// and 2 s: in Amplifier only with a DC input of 1, from the rising edge to
/// the last frame above 0.001 (rule 23). Below about 0.1 s the gate's fixed
/// 30 ms close sets the length instead.
#[test]
fn a_strike_fades_to_minus_sixty_db_at_decay() {
    for decay in [0.4_f32, 2.0] {
        let r = strike_response(decay, f64::from(decay) * 2.0);
        let start = frames(0.01);
        let last_loud = r[start..]
            .iter()
            .rposition(|&v| v * v > 0.001)
            .expect("the strike sounds");
        let seconds = (last_loud + 1) as f32 / RATE;
        assert!((seconds / decay - 1.0).abs() < 0.1, "decay {decay}: {seconds} s");
    }
}

/// An impulse in Filter only at Open 0 rings down to exact zeros: after 1 s
/// of silence the last 1000 outputs are 0 and the filter's state is a new
/// one's (rule 6).
#[test]
fn filter_only_rings_down_to_exact_zeros() {
    let mut module = gate(&[(LowPassGate::MODE, 1.0)]);
    let n = frames(1.0);
    let input: Vec<f32> = (0..n).map(|i| if i == 0 { 1.0 } else { 0.0 }).collect();
    let zeros = vec![0.0; n];
    let out = run_gate(&mut module, &input, &zeros, &zeros);
    assert!(out[n - 1_000..].iter().all(|&y| y == 0.0));
    assert_eq!(module.filter, Svf::new());
}

/// The follower closes more slowly than it opens, so a pluck's tail still
/// sounds after the strike has fallen: `r` lags the strike.
#[test]
fn the_follower_falls_slowly() {
    let r = strike_response(0.01, 0.2);
    let after = frames(0.01) + frames(0.05);
    assert!(r[after] > 0.01, "{}", r[after]);
}

/// In Both, a closed-down gate darkens the sound: at Open 30% a 5 kHz tone
/// is cut far more than the amplifier alone cuts it.
#[test]
fn both_darkens_as_it_closes() {
    let input = sine(5_000.0, 0.5, 0.5);
    let zeros = vec![0.0; input.len()];
    let level = |mode: f32| {
        let mut module = gate(&[(LowPassGate::MODE, mode), (LowPassGate::OPEN, 0.3)]);
        amplitude_at(&run_gate(&mut module, &input, &zeros, &zeros), 5_000.0)
    };
    assert!(level(0.0) < 0.1 * level(2.0), "{} against {}", level(0.0), level(2.0));
}

/// The open input adds a share to the knob: +0.5 with Open 0 is the same as
/// Open 50%.
#[test]
fn the_open_input_adds_a_share() {
    let input = sine(1_000.0, 0.5, 0.5);
    let zeros = vec![0.0; input.len()];
    let mut by_knob = gate(&[(LowPassGate::OPEN, 0.5)]);
    let mut by_jack = gate(&[]);
    let a = run_gate(&mut by_knob, &input, &zeros, &zeros);
    let b = run_gate(&mut by_jack, &input, &vec![0.5; input.len()], &zeros);
    let tail = frames(0.25);
    assert_eq!(a[tail..], b[tail..]);
}

/// The same output at block sizes 1, 77, and 512, with strikes and a change
/// of mode.
#[test]
fn block_size_does_not_change_the_output() {
    let input = sine(300.0, 0.5, 0.3);
    let n = input.len();
    let open: Vec<f32> = (0..n).map(|i| (i as f32 / n as f32) * 0.5).collect();
    let trigger: Vec<f32> = (0..n).map(|i| if i % 4_000 < 10 { 1.0 } else { 0.0 }).collect();
    let render = |block: usize| {
        let mut module = gate(&[]);
        let mut out = process(
            &mut module,
            &[&input[..n / 2], &open[..n / 2], &trigger[..n / 2]],
            1,
            block,
        )
        .remove(0);
        module.set_param(LowPassGate::MODE, 1.0);
        out.extend(
            process(
                &mut module,
                &[&input[n / 2..], &open[n / 2..], &trigger[n / 2..]],
                1,
                block,
            )
            .remove(0),
        );
        out
    };
    let reference = render(512);
    assert_eq!(render(1), reference);
    assert_eq!(render(77), reference);
}

/// A change of mode crossfades: from Amplifier only, held open by a jack
/// at 1, to Both as the jack drops to 0, no step between frames is larger
/// than the input's own.
#[test]
fn a_mode_change_crossfades() {
    let input = sine(200.0, 0.5, 0.2);
    let n = input.len();
    let zeros = vec![0.0; n];
    let mut module = gate(&[(LowPassGate::MODE, 2.0), (LowPassGate::OPEN, 0.0)]);
    let mut out = run_gate(&mut module, &input[..n / 2], &vec![1.0; n / 2], &zeros[..n / 2]);
    module.set_param(LowPassGate::MODE, 0.0);
    out.extend(run_gate(
        &mut module,
        &input[n / 2..],
        &vec![0.0; n / 2],
        &zeros[n / 2..],
    ));
    let largest_in = input.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    let largest_out = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(largest_out <= largest_in * 1.01, "{largest_out} against {largest_in}");
}

/// The spoken lines of rule 25.
#[test]
fn the_spoken_line_names_the_mode_and_how_open() {
    let defaults = LOW_PASS_GATE.params;
    assert_eq!(
        spoken(spoken_line, &params_with(defaults, &[])),
        "Low-Pass Gate, both, closed. Decay 0.4 s."
    );
    assert_eq!(
        spoken(spoken_line, &params_with(defaults, &[(LowPassGate::OPEN, 0.4)])),
        "Low-Pass Gate, both, 40% open."
    );
    assert_eq!(
        spoken(spoken_line, &params_with(defaults, &[(LowPassGate::MODE, 2.0)])),
        "Low-Pass Gate, amplifier only, closed. Decay 0.4 s."
    );
}
