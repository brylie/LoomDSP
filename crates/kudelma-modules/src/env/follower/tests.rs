use super::*;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::{BundleLayout, run_bundles};
use kudelma_core::{ProcessContext, Width};

const RATE: f32 = 48_000.0;

/// A follower at [`RATE`] with its defaults and then `changes` set by name.
fn make(changes: &[(ParamKey, f32)]) -> EnvelopeFollower {
    let mut follower = EnvelopeFollower::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for (index, param) in ENVELOPE_FOLLOWER.params.iter().enumerate() {
        follower.set_param(index, param.default);
    }
    for &(key, value) in changes {
        follower.set_param(key.index(), value);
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
    let [peak, _] = play(
        &mut make(&[
            (param!(ENVELOPE_FOLLOWER, "attack"), 0.0001),
            (param!(ENVELOPE_FOLLOWER, "release"), 2.0),
        ]),
        &x,
        &x,
    );
    let [rms, _] = play(
        &mut make(&[
            (param!(ENVELOPE_FOLLOWER, "detect"), 1.0),
            (param!(ENVELOPE_FOLLOWER, "attack"), 0.2),
            (param!(ENVELOPE_FOLLOWER, "release"), 0.2),
        ]),
        &x,
        &x,
    );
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
    let [pair, _] = play(&mut make(&[(param!(ENVELOPE_FOLLOWER, "release"), 1.0)]), &left, &right);
    let [one, _] = play(
        &mut make(&[(param!(ENVELOPE_FOLLOWER, "release"), 1.0)]),
        &left,
        &vec![0.0; left.len()],
    );
    assert_eq!(pair.last(), one.last());
    assert!(*pair.last().unwrap() > 0.45);
}

/// A sine on the left and a cosine on the right read 1/√2 in RMS, the level
/// of each side: each side is followed on its own and the louder taken
/// (rule 5), not the larger sample of the two, which reads +2.1 dB high.
#[test]
fn rms_follows_each_side_on_its_own() {
    let left = sine(200.0, 1.0, 2.0);
    let right: Vec<f32> = (0..left.len())
        .map(|n| (std::f32::consts::TAU * 200.0 * n as f32 / RATE).cos())
        .collect();
    let settings = [
        (param!(ENVELOPE_FOLLOWER, "detect"), 1.0),
        (param!(ENVELOPE_FOLLOWER, "attack"), 0.2),
        (param!(ENVELOPE_FOLLOWER, "release"), 0.2),
    ];
    let [level, _] = play(&mut make(&settings), &left, &right);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!((level.last().unwrap() - half).abs() < 0.01, "{}", level.last().unwrap());
}

/// A sound on the right alone reads the same as on the left alone.
#[test]
fn the_right_side_reads_as_the_left() {
    let x = sine(200.0, 0.5, 1.0);
    let silence = vec![0.0; x.len()];
    for detect in [0.0, 1.0] {
        let settings = [
            (param!(ENVELOPE_FOLLOWER, "detect"), detect),
            (param!(ENVELOPE_FOLLOWER, "release"), 1.0),
        ];
        let [left, _] = play(&mut make(&settings), &x, &silence);
        let [right, _] = play(&mut make(&settings), &silence, &x);
        assert_eq!(left, right, "detect {detect}");
    }
}

/// Switching Detect at a steady level does not move the output: the state
/// is converted, so 0.25 in Peak reads 0.25 in RMS, not 0.5.
#[test]
fn switching_detect_keeps_the_level() {
    let x = vec![0.25; 9_600];
    let mut follower = make(&[]);
    let [mut before, _] = play(&mut follower, &x, &x);
    follower.set_param(EnvelopeFollower::DETECT, 1.0);
    let [after, _] = play(&mut follower, &x, &x);
    follower.set_param(EnvelopeFollower::DETECT, 0.0);
    let [back, _] = play(&mut follower, &x, &x);
    before.extend(after);
    before.extend(back);
    let step = before[4_800..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(step < 1e-3, "largest step {step}");
}

/// A filter turned on again after it was off starts at rest: low-pass on a
/// loud sound, then Off with silence, then low-pass on with silence reads
/// exactly 0, with nothing left from before (rule 8).
#[test]
fn the_filter_starts_at_rest_when_it_turns_on() {
    let mut follower = make(&[
        (param!(ENVELOPE_FOLLOWER, "release"), 0.001),
        (param!(ENVELOPE_FOLLOWER, "filter"), 1.0),
    ]);
    let tenth = (0.1 * RATE) as usize;
    play(&mut follower, &vec![0.8; tenth], &vec![0.8; tenth]);
    follower.set_param(EnvelopeFollower::FILTER, 0.0);
    play(&mut follower, &vec![0.0; tenth], &vec![0.0; tenth]);
    follower.set_param(EnvelopeFollower::FILTER, 1.0);
    let [level, _] = play(&mut follower, &vec![0.0; tenth], &vec![0.0; tenth]);
    assert!(
        level.iter().all(|&x| x == 0.0),
        "{:?}",
        level.iter().find(|&&x| x != 0.0)
    );
}

/// The gate opens above the threshold and closes only 6 dB below it
/// (rule 7).
#[test]
fn the_gate_closes_six_db_below_the_threshold() {
    // Threshold -20 dB: a level of -18 dB opens it, -25.5 dB (5.5 dB below)
    // keeps it open, -26.5 dB (6.5 dB below) closes it.
    let db = |d: f32| 10f32.powf(d / 20.0);
    let mut x = vec![db(-18.0); 4_800];
    x.extend(vec![db(-25.5); 4_800]);
    x.extend(vec![db(-26.5); 4_800]);
    let [_, gate] = play(
        &mut make(&[
            (param!(ENVELOPE_FOLLOWER, "threshold"), -20.0),
            (param!(ENVELOPE_FOLLOWER, "attack"), 0.0001),
            (param!(ENVELOPE_FOLLOWER, "release"), 0.001),
        ]),
        &x,
        &x,
    );
    assert_eq!(gate[4_799], 1.0, "open above the threshold");
    assert_eq!(gate[9_599], 1.0, "still open 5.5 dB below it");
    assert_eq!(gate[14_399], 0.0, "closed 6.5 dB below it");
}

/// The high-pass filter at 1 kHz takes a 100 Hz tone at least 30 dB down
/// (rule 2).
#[test]
fn the_high_pass_filter_hides_a_low_tone() {
    let x = sine(100.0, 1.0, 1.0);
    let [plain, _] = play(&mut make(&[(param!(ENVELOPE_FOLLOWER, "release"), 1.0)]), &x, &x);
    let [filtered, _] = play(
        &mut make(&[
            (param!(ENVELOPE_FOLLOWER, "release"), 1.0),
            (param!(ENVELOPE_FOLLOWER, "filter"), 3.0),
        ]),
        &x,
        &x,
    );
    let ratio = filtered.last().unwrap() / plain.last().unwrap();
    assert!(20.0 * ratio.log10() < -30.0, "{} dB", 20.0 * ratio.log10());
}

/// Gain turns the followed level up before detection (rule 1).
#[test]
fn gain_scales_the_level() {
    let x = vec![0.25; 4_800];
    let [level, _] = play(
        &mut make(&[
            (param!(ENVELOPE_FOLLOWER, "attack"), 0.0001),
            (param!(ENVELOPE_FOLLOWER, "gain"), 2.0),
        ]),
        &x,
        &x,
    );
    assert!((level.last().unwrap() - 0.5).abs() < 1e-3, "{}", level.last().unwrap());
}

/// The `gate` display lights with the gate, and the spoken line says so.
#[test]
fn the_display_and_spoken_line_follow_the_gate() {
    let mut follower = make(&[(param!(ENVELOPE_FOLLOWER, "attack"), 0.0001)]);
    play(&mut follower, &[0.5; 4_800], &[0.5; 4_800]);
    let mut values = [0.0];
    follower.displays(&mut values);
    assert_eq!(values[0], 1.0);
    let params: Vec<f32> = ENVELOPE_FOLLOWER.params.iter().map(|p| p.default).collect();
    let line = spoken_line(&PanelRead {
        data: &[],
        inputs_cabled: 0,
        displays: &values,
        params: &params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        link: None,
    });
    assert!(line.starts_with("Envelope follower. Peak, attack "), "{line}");
    assert!(line.ends_with(". Gate open."), "{line}");
}

/// Only Gain and Cutoff glide; another index, or one past the module's
/// own, reports none, and setting an unknown index changes nothing.
#[test]
fn only_gain_and_cutoff_glide() {
    let mut follower = make(&[]);
    follower.set_param(EnvelopeFollower::GAIN, 2.0);
    follower.set_param(EnvelopeFollower::CUTOFF, 200.0);
    follower.set_param(ENVELOPE_FOLLOWER.params.len(), 1.0);
    assert!(follower.param_glide(EnvelopeFollower::GAIN).is_some());
    assert!(follower.param_glide(EnvelopeFollower::CUTOFF).is_some());
    assert_eq!(follower.param_glide(EnvelopeFollower::ATTACK), None);
    assert_eq!(follower.param_glide(ENVELOPE_FOLLOWER.params.len()), None);
}
