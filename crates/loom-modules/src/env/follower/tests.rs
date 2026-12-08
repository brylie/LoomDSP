use super::*;
use loom_core::testing::{BundleLayout, run_bundles};
use loom_core::{ProcessContext, Width};

const RATE: f32 = 48_000.0;

/// A follower at [`RATE`] with its defaults and then `changes` set by name.
fn make(changes: &[(&str, f32)]) -> EnvelopeFollower {
    let mut follower = EnvelopeFollower::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for (index, param) in ENVELOPE_FOLLOWER.params.iter().enumerate() {
        follower.set_param(index, param.default);
    }
    for &(name, value) in changes {
        let index = ENVELOPE_FOLLOWER.param_index(name).unwrap();
        follower.set_param(index, value);
    }
    follower.reset();
    follower
}

/// Plays a stereo pair through `follower` in blocks of 512, and returns
/// `out` and `gate`.
fn play(follower: &mut EnvelopeFollower, left: &[f32], right: &[f32]) -> [Vec<f32>; 2] {
    let inputs = BundleLayout::new(vec![Width::STEREO]);
    let outputs = BundleLayout::new(vec![Width::MONO, Width::MONO]);
    let mut out = [vec![0.0; left.len()], vec![0.0; left.len()]];
    let mut start = 0;
    while start < left.len() {
        let end = (start + 512).min(left.len());
        let [level, gate] = &mut out;
        run_bundles(
            follower,
            &ProcessContext::new(RATE, end - start, &[]),
            &inputs,
            &[&left[start..end], &right[start..end]],
            &[true],
            &outputs,
            &mut [&mut level[start..end], &mut gate[start..end]],
        );
        start = end;
    }
    out
}

/// A sine of `hz` at `amplitude`, `seconds` long.
fn sine(hz: f32, amplitude: f32, seconds: f32) -> Vec<f32> {
    (0..(seconds * RATE) as usize)
        .map(|n| amplitude * (std::f32::consts::TAU * hz * n as f32 / RATE).sin())
        .collect()
}

/// Peak reads a full-scale sine at 1 and RMS at 1/√2 (rules 3 and 6).
#[test]
fn a_sine_reads_one_in_peak_and_its_rms_in_rms() {
    let x = sine(200.0, 1.0, 2.0);
    let [peak, _] = play(&mut make(&[("attack", 0.0001), ("release", 2.0)]), &x, &x);
    let [rms, _] = play(&mut make(&[("detect", 1.0), ("attack", 0.2), ("release", 0.2)]), &x, &x);
    // Peak ripples between the sine's peaks; its top in the last cycle is 1.
    let top = peak[peak.len() - 240..].iter().copied().fold(0.0f32, f32::max);
    assert!((top - 1.0).abs() < 0.01, "{top}");
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!((rms.last().unwrap() - half).abs() < 0.01, "{}", rms.last().unwrap());
}

/// An out-of-phase pair reads as loud as one side, where a downmix would
/// be silent (rule 5).
#[test]
fn an_out_of_phase_pair_reads_as_loud_as_one_side() {
    let left = sine(200.0, 0.5, 1.0);
    let right: Vec<f32> = left.iter().map(|x| -x).collect();
    let [pair, _] = play(&mut make(&[("release", 1.0)]), &left, &right);
    let [one, _] = play(&mut make(&[("release", 1.0)]), &left, &vec![0.0; left.len()]);
    assert_eq!(pair.last(), one.last());
    assert!(*pair.last().unwrap() > 0.45);
}

/// The gate opens above the threshold and closes only 6 dB below it
/// (rule 7).
#[test]
fn the_gate_closes_six_db_below_the_threshold() {
    // Threshold -20 dB: a level of -18 dB opens it, -23 dB keeps it open,
    // -27 dB closes it.
    let db = |d: f32| 10f32.powf(d / 20.0);
    let mut x = vec![db(-18.0); 4_800];
    x.extend(vec![db(-23.0); 4_800]);
    x.extend(vec![db(-27.0); 4_800]);
    let [_, gate] = play(
        &mut make(&[("threshold", -20.0), ("attack", 0.0001), ("release", 0.001)]),
        &x,
        &x,
    );
    assert_eq!(gate[4_799], 1.0, "open above the threshold");
    assert_eq!(gate[9_599], 1.0, "still open 3 dB below it");
    assert_eq!(gate[14_399], 0.0, "closed 7 dB below it");
}

/// The high-pass filter at 1 kHz takes a 100 Hz tone at least 30 dB down
/// (rule 2).
#[test]
fn the_high_pass_filter_hides_a_low_tone() {
    let x = sine(100.0, 1.0, 1.0);
    let [plain, _] = play(&mut make(&[("release", 1.0)]), &x, &x);
    let [filtered, _] = play(&mut make(&[("release", 1.0), ("filter", 3.0)]), &x, &x);
    let ratio = filtered.last().unwrap() / plain.last().unwrap();
    assert!(20.0 * ratio.log10() < -30.0, "{} dB", 20.0 * ratio.log10());
}

/// Gain turns the followed level up before detection (rule 1).
#[test]
fn gain_scales_the_level() {
    let x = vec![0.25; 4_800];
    let [level, _] = play(&mut make(&[("attack", 0.0001), ("gain", 2.0)]), &x, &x);
    assert!((level.last().unwrap() - 0.5).abs() < 1e-3, "{}", level.last().unwrap());
}

/// The `gate` display lights with the gate, and the spoken line says so.
#[test]
fn the_display_and_spoken_line_follow_the_gate() {
    let mut follower = make(&[("attack", 0.0001)]);
    play(&mut follower, &[0.5; 4_800], &[0.5; 4_800]);
    let mut values = [0.0];
    follower.displays(&mut values);
    assert_eq!(values[0], 1.0);
    let params: Vec<f32> = ENVELOPE_FOLLOWER.params.iter().map(|p| p.default).collect();
    let line = spoken_line(&PanelRead {
        displays: &values,
        params: &params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
    });
    assert!(line.starts_with("Envelope follower. Peak, attack "), "{line}");
    assert!(line.ends_with(". Gate open."), "{line}");
}
