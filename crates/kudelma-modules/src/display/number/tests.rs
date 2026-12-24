use super::*;
use kudelma_core::testing::run;

/// The sample rate of these tests.
const RATE: f32 = 48_000.0;

/// The readout's text for `value`, with or without a cable, shown as
/// choice `show`. The choice is the module's `shown_as` display, as the app
/// passes it, and the knob is left at Value.
fn shown(value: f32, connected: bool, show: usize) -> String {
    text(&PanelRead {
        data: &[],
        displays: &[value, if connected { 1.0 } else { 0.0 }, show as f32],
        params: &[VALUE as f32],
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    })
}

/// Show as starts at Value, in the descriptor and in a reading with no
/// parameter, so a new Number on an LFO reads a number, not a note name.
#[test]
fn show_as_starts_at_value() {
    assert_eq!(NUMBER.params[Number::SHOW].default, VALUE as f32);
    let read = PanelRead {
        data: &[],
        displays: &[0.25, 1.0],
        params: &[],
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    };
    assert_eq!(text(&read), "0.250");
}

/// Each choice writes its unit, from known values: middle C and an octave
/// up as notes, 440 Hz from A4's pitch, a plain value to 3 decimals, a peak
/// of 1.0 as 0 dB and of 0.5 as about -6 dB, and a percent.
#[test]
fn each_choice_writes_its_unit() {
    assert_eq!(shown(0.0, true, NOTE), "C4");
    assert_eq!(shown(0.1, true, NOTE), "C5");
    // A4 is 9 semitones above middle C.
    let a4 = 0.9 / 12.0;
    assert_eq!(shown(a4, true, NOTE), "A4");
    assert_eq!(shown(a4 + 0.1 / 12.0 * 0.12, true, NOTE), "A4 +12¢");
    assert_eq!(shown(a4, true, HZ), "440.0 Hz");
    // An LFO rate keeps two decimals below 10 Hz.
    let quarter_hz = 0.1 * (0.25 / pitch::REFERENCE_HZ).log2();
    assert_eq!(shown(quarter_hz, true, HZ), "0.25 Hz");
    // Each side of 10 Hz: two decimals below it, one from it up. The switch
    // is on the rounded value, so 9.996 Hz rounds to 10.0 and reads with one
    // decimal, not "10.00 Hz".
    let pitch_of = |hz: f32| 0.1 * (hz / pitch::REFERENCE_HZ).log2();
    assert_eq!(shown(pitch_of(9.99), true, HZ), "9.99 Hz");
    assert_eq!(shown(pitch_of(9.996), true, HZ), "10.0 Hz");
    assert_eq!(shown(pitch_of(10.5), true, HZ), "10.5 Hz");
    assert_eq!(shown(pitch_of(5.0), true, HZ), "5.00 Hz");
    assert_eq!(shown(pitch_of(20.0), true, HZ), "20.0 Hz");
    assert_eq!(shown(0.25, true, VALUE), "0.250");
    // A true minus sign (U+2212), as Peak dB writes, not a hyphen.
    assert_eq!(shown(-1.5, true, VALUE), "\u{2212}1.500");
    assert_eq!(shown(-0.25, true, PERCENT), "\u{2212}25.0 %");
    assert_eq!(shown(1.0, true, DB), "0.0 dB");
    assert_eq!(shown(0.5, true, DB), "−6.0 dB");
    assert_eq!(shown(2.0, true, DB), "+6.0 dB");
    assert_eq!(shown(0.25, true, PERCENT), "25.0 %");
}

/// The readout writes the choice the module played, from its `shown_as`
/// display, never the knob's choice: Value on the knob, moved to Percent by
/// an assignment, reads as a percent, and Percent on the knob, played as
/// Value, reads as a value.
#[test]
fn the_readout_follows_the_choice_the_module_played() {
    let read = |knob: usize, played: usize| {
        text(&PanelRead {
            data: &[],
            displays: &[0.25, 1.0, played as f32],
            params: &[knob as f32],
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    assert_eq!(read(VALUE, PERCENT), "25.0 %");
    assert_eq!(read(PERCENT, VALUE), "0.250");
}

/// No cable reads "Not connected" in every choice, and a value that is not
/// a number reads "--". Silence reads as no level in dB.
#[test]
fn absence_and_silence() {
    for show in 0..SHOW_AS.len() {
        assert_eq!(shown(0.5, false, show), NOT_CONNECTED, "choice {show}");
    }
    assert_eq!(shown(f32::NAN, true, VALUE), "--");
    for show in [HZ, DB] {
        assert_eq!(shown(f32::NEG_INFINITY, true, show), "--", "choice {show}");
    }
    assert_eq!(shown(0.0, true, DB), "−∞ dB");
    assert_eq!(shown(SILENCE * 0.5, true, DB), "−∞ dB");
}

/// Runs a Number shown as `show` over `input`, with a cable in `in`, in
/// blocks of `block` frames, and reads its display values after each frame
/// of the block's end. Returns the output and the value display after each
/// block, by the frame it was read on.
fn play(show: usize, input: &[f32], block: usize) -> (Vec<f32>, Vec<(usize, f32)>) {
    let mut m = Number::new(RATE);
    m.set_param(Number::SHOW, show as f32);
    let mut out = vec![0.0; input.len()];
    let mut reads = Vec::new();
    let mut values = [0.0; 3];
    for start in (0..input.len()).step_by(block) {
        let end = (start + block).min(input.len());
        run(
            &mut m,
            RATE,
            &[&input[start..end]],
            &[true],
            &mut [&mut out[start..end]],
            &[],
        );
        m.displays(&mut values);
        reads.push((end, values[0]));
        assert_eq!(values[1], 1.0, "connected");
    }
    (out, reads)
}

/// The input passes through unchanged, and the value display is the last
/// sample of each call.
#[test]
fn passes_through_and_shows_the_latest_sample() {
    let input: Vec<f32> = (0..300).map(|i| (i as f32 * 0.01).sin()).collect();
    let (out, reads) = play(VALUE, &input, 77);
    assert_eq!(out, input);
    for (end, value) in reads {
        assert_eq!(value, input[end - 1]);
    }
}

/// The dB peak rises at once and falls 60 dB a second: half a second after
/// a full-scale sample it reads -30 dB, and a second after -60 dB. It is the
/// same on the same frame at block sizes 1, 77, and 512.
#[test]
fn the_db_peak_rises_at_once_and_falls_60_db_a_second() {
    let frames = 48_000 + 1;
    let mut input = vec![0.0; frames];
    input[0] = 1.0;
    let peak_at = |block: usize, frame: usize| {
        let (_, reads) = play(DB, &input[..=frame], block);
        reads.last().unwrap().1
    };
    assert_eq!(peak_at(512, 0), 1.0);
    let db = |peak: f32| 20.0 * peak.log10();
    assert!((db(peak_at(512, 24_000)) + 30.0).abs() < 0.01);
    assert!((db(peak_at(512, 48_000)) + 60.0).abs() < 0.01);
    let whole = play(DB, &input, 512).1.last().unwrap().1;
    for block in [1, 77] {
        assert_eq!(play(DB, &input, block).1.last().unwrap().1, whole, "block {block}");
    }
}

/// The peak flushes to silence at -120 dB, 2 s after a full-scale sample:
/// above 0 at 1.9 s and exactly 0 at 2.01 s, at block sizes 1, 77, and 512.
/// A flush at a higher level, such as -100 dB, would read 0 at 1.9 s.
#[test]
fn the_peak_flushes_to_silence_at_minus_120_db() {
    let mut input = vec![0.0; 96_481];
    input[0] = 1.0;
    for block in [1, 77, 512] {
        let at = |frame: usize| {
            let (_, reads) = play(DB, &input[..=frame], block);
            reads.last().unwrap().1
        };
        assert!(at(91_200) > 0.0, "block {block}: silent at 1.9 s");
        assert_eq!(at(96_480), 0.0, "block {block}: not silent at 2.01 s");
    }
}

/// The peak reaches silence 2 s after a full-scale sample (-120 dB), and a
/// value that is not finite does not enter it, so it recovers.
#[test]
fn the_peak_reaches_silence_and_ignores_values_that_are_not_finite() {
    let mut input = vec![0.0; 2 * 48_000 + 100];
    input[0] = 1.0;
    input[10] = f32::INFINITY;
    input[11] = f32::NAN;
    let (_, reads) = play(DB, &input, 512);
    assert_eq!(reads.last().unwrap().1, 0.0);
}

/// With no cable, the connected display reads 0, so the readout says "Not
/// connected".
#[test]
fn no_cable_reads_as_not_connected() {
    let mut m = Number::new(RATE);
    let mut out = [0.0; 8];
    run(&mut m, RATE, &[&[0.5; 8]], &[false], &mut [&mut out], &[]);
    let mut values = [0.0; 3];
    m.displays(&mut values);
    assert_eq!(values[1], 0.0);
}
