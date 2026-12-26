//! Tests for the taps faces of the Simple Delay and the Diffuser: each
//! module's time is the time its `process` reads at.

use super::*;
use kudelma_core::testing::run;
use kudelma_core::{ModuleConfig, ModuleRole};

/// The tempo the faces are drawn at; the lines have none, so any will do.
const TEMPO: Tempo = Tempo {
    bpm: 120.0,
    quarters_per_bar: 4.0,
};

/// The Simple Delay's parameters, at their defaults but for `values`.
fn line_params(values: &[(usize, f32)]) -> Vec<f32> {
    let mut params: Vec<f32> = DELAY.params.iter().map(|p| p.default).collect();
    for &(index, value) in values {
        params[index] = value;
    }
    params
}

/// The `time_now` a line, `d`, at `rate` publishes after a block with its
/// Time knob, parameter `time`, at `seconds` and nothing on its Time input.
fn time_now(d: &kudelma_core::ModuleDescriptor, time: usize, rate: f32, seconds: f32) -> f32 {
    let ModuleRole::Dsp(create) = d.role else {
        unreachable!()
    };
    let mut module = create(&ModuleConfig {
        sample_rate: rate,
        max_block: 64,
    });
    module.set_param(time, seconds);
    module.reset();
    let silence = [0.0; 64];
    let mut out = [0.0; 64];
    run(
        module.as_mut(),
        rate,
        &[&silence, &silence],
        &[true, false],
        &mut [&mut out],
        &[],
    );
    let mut values = [0.0; 1];
    module.displays(&mut values);
    values[0]
}

/// The Simple Delay's face takes its time from the code its `process` runs:
/// its `TapsTime` equals the `time_now` it publishes, at 48 kHz and at
/// 8 kHz, where its shortest knob is under its 1-sample floor and held
/// there (module-faces.md, The stems).
#[test]
fn the_delay_lines_time_is_its_time_now() {
    for (rate, seconds) in [(48_000.0, 0.2), (48_000.0, 0.0001), (48_000.0, 2.0), (8_000.0, 0.0001)] {
        let (time, held) = line_time(&line_params(&[(LINE_TIME, seconds)]), TEMPO, f64::from(rate));
        let now = time_now(&DELAY, LINE_TIME, rate, seconds);
        assert!(
            (time as f32 - now).abs() < 1e-7,
            "{rate} Hz, {seconds} s: {time} for {now}"
        );
        assert_eq!(held, rate == 8_000.0, "{rate} Hz, {seconds} s");
    }
    assert_eq!(
        line_time(&line_params(&[(LINE_TIME, 0.0001)]), TEMPO, 8_000.0),
        (1.0 / 8_000.0, true)
    );
}

/// The Simple Delay's picture is one stem at its time, at full level, and the
/// Time handle at the knob's value, at height 1; its words are its name and
/// its time (module-faces.md, The taps face, by module).
#[test]
fn the_delay_line_draws_one_stem_and_says_its_time() {
    let picture = line_stems(&line_params(&[]), TEMPO, 48_000.0);
    assert_eq!(picture.time, f64::from(0.2f32));
    assert!(!picture.held);
    assert_eq!(
        picture.stems,
        [Stem {
            time: 0.2,
            level: 1.0,
            faded: false,
            kind: kudelma_core::StemKind::Echo
        }]
    );
    assert_eq!(picture.handles, [[0.2, 1.0], [0.375, 1.0]], "Time, and 1/8 dotted");
    let read = PanelRead {
        data: &[],
        displays: &[0.2],
        params: &line_params(&[]),
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    };
    assert_eq!(line_words(&read), "Simple Delay. 200 ms.");
    let FaceDraw::Taps {
        axis,
        beats,
        follows_tempo,
        ..
    } = LINE_FACE.draws
    else {
        unreachable!()
    };
    assert_eq!(axis, [0.0001, 2.0], "the Time knob's own range");
    assert!(follows_tempo && !beats, "a note follows the tempo, with no ticks");
}

/// In Notes the picture's stem stands at the note's time and the Note
/// handle on it, and the words say the time and the note; a note over 2 s
/// is drawn and said held there, with its handle at its own length
/// (module-faces.md, The taps face, by module).
#[test]
fn the_delay_line_draws_and_says_its_note() {
    let said = |params: &[f32], time: f64, tempo: Tempo| {
        line_words(&PanelRead {
            data: &[],
            displays: &[time as f32],
            params,
            tempo: tempo.bpm,
            quarters_per_bar: tempo.quarters_per_bar,
            inputs_cabled: 0,
            link: None,
        })
    };
    let params = line_params(&[(LINE_MODE, 1.0)]);
    let picture = line_stems(&params, TEMPO, 48_000.0);
    assert_eq!((picture.time, picture.held), (0.375, false));
    assert_eq!(picture.handles[1], [0.375, 1.0]);
    assert_eq!(picture.handle_stems, [None, Some(0)]);
    assert_eq!(
        said(&params, picture.time, TEMPO),
        "Simple Delay. 375 ms, a dotted eighth."
    );
    let slow = Tempo { bpm: 40.0, ..TEMPO };
    let bar = NOTE_LENGTHS.iter().position(|n| *n == "1 bar").unwrap() as f32;
    let params = line_params(&[(LINE_MODE, 1.0), (LINE_NOTE, bar)]);
    let picture = line_stems(&params, slow, 48_000.0);
    assert_eq!((picture.time, picture.held), (2.0, true));
    assert_eq!(picture.handles[1], [6.0, 1.0], "at the note's own length");
    assert_eq!(picture.handle_stems, [None, None]);
    assert_eq!(said(&params, picture.time, slow), "Simple Delay. Held at 2.0 s, 1 bar.");
}

/// The Diffuser's face takes its time from the code its `process` runs:
/// its `TapsTime` equals the `time_now` it publishes, at 48 kHz and at
/// 8 kHz, where its shortest knob is under its 2-sample floor and held
/// there (module-faces.md, The stems).
#[test]
fn the_all_pass_time_is_its_time_now() {
    for (rate, seconds) in [(48_000.0, 0.01), (48_000.0, 0.0001), (48_000.0, 0.2), (8_000.0, 0.0001)] {
        let (time, held) = pass_time(&[seconds, 0.5], TEMPO, f64::from(rate));
        let now = time_now(&ALLPASS, PASS_TIME, rate, seconds);
        assert!(
            (time as f32 - now).abs() < 1e-7,
            "{rate} Hz, {seconds} s: {time} for {now}"
        );
        assert_eq!(held, rate == 8_000.0, "{rate} Hz, {seconds} s");
    }
    assert_eq!(pass_time(&[0.0001, 0.5], TEMPO, 8_000.0), (2.0 / 8_000.0, true));
}

/// The Diffuser's impulse response from its own `process`, at `gain` and
/// 10 ms at 48 kHz, a whole 480 samples, run in blocks of `block` frames.
fn pass_response(gain: f32, block: usize, length: usize) -> Vec<f32> {
    let ModuleRole::Dsp(create) = ALLPASS.role else {
        unreachable!()
    };
    let mut module = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: block,
    });
    module.set_param(PASS_TIME, 0.01);
    module.set_param(PASS_FEEDBACK, gain);
    module.reset();
    let impulse: Vec<f32> = (0..length).map(|i| if i == 0 { 1.0 } else { 0.0 }).collect();
    let silence = vec![0.0; block];
    let mut response = vec![0.0; length];
    for (input, out) in impulse.chunks(block).zip(response.chunks_mut(block)) {
        run(
            module.as_mut(),
            48_000.0,
            &[input, &silence[..input.len()]],
            &[true, false],
            &mut [out],
            &[],
        );
    }
    response
}

/// The Diffuser's stems are its impulse response, rendered by its own
/// `process` at a time of a whole number of samples, at block sizes 1, 77,
/// and 512: each stem comes out at its time at its level, signed, and the
/// stems after the first are every echo above -60 dB, so one function's
/// count is what is heard (module-faces.md, Counting echoes).
#[test]
fn the_all_pass_stems_are_its_impulse_response() {
    let period = 480;
    for gain in [-0.95, 0.0, 0.5, 0.95] {
        let picture = pass_stems(&[0.01, gain], TEMPO, 48_000.0);
        let length = period * (picture.stems.len() + 2);
        for block in [1, 77, 512] {
            let response = pass_response(gain, block, length);
            for stem in &picture.stems {
                let at = (f64::from(stem.time) * 48_000.0).round() as usize;
                assert!(
                    (response[at] - stem.level).abs() < 1e-5,
                    "gain {gain}, block {block}: {stem:?} for {}",
                    response[at]
                );
                assert!(!stem.faded, "an all-pass has no later repeats");
            }
            let heard = (1..length / period)
                .filter(|k| response[k * period].abs() > FLOOR)
                .count();
            let counted = picture.stems.iter().filter(|stem| stem.time > 0.0).count();
            assert_eq!(counted, heard, "gain {gain}, block {block}");
            assert_eq!(counted, pass_echoes(gain).count());
        }
        assert_eq!(
            picture.handles,
            [[0.01, 1.0 - gain * gain], [0.0, -gain]],
            "the first echo's height, and the direct sound's"
        );
    }
}

/// The Diffuser's words: its name, its time, its gain with its sign in
/// words, and its echoes above -60 dB, or "a plain delay" at a gain of 0
/// (module-faces.md, The taps face, by module).
#[test]
fn the_all_pass_says_its_time_gain_and_echoes() {
    let words = |gain: f32| {
        pass_words(&PanelRead {
            data: &[],
            displays: &[0.01],
            params: &[0.01, gain],
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    assert_eq!(
        words(0.5),
        "Diffuser. 10.0 ms, feedback 50%, 10 echoes above minus 60 dB."
    );
    assert_eq!(
        words(-0.5),
        "Diffuser. 10.0 ms, feedback \u{2212}50%, 10 echoes above minus 60 dB."
    );
    assert_eq!(words(0.0), "Diffuser. 10.0 ms, feedback 0%, a plain delay.");
    assert_eq!(
        words(0.95),
        "Diffuser. 10.0 ms, feedback 95%, 90 echoes above minus 60 dB."
    );
    let FaceDraw::Taps {
        axis, beats, signed, ..
    } = PASS_FACE.draws
    else {
        unreachable!()
    };
    assert_eq!(axis, [0.0001, 0.2], "the Time knob's own range");
    assert!(!beats, "an all-pass has no tempo");
    assert!(signed, "its stems hang below the axis");
}

/// The Time handle names the stem it sits on, by index: the Simple Delay's
/// one stem at a knob that is no whole number of samples, the Diffuser's
/// first echo after its stem at 0, and none while the time is held at its
/// floor (module-faces.md, Close stems merge).
#[test]
fn the_time_handle_names_the_stem_it_sits_on() {
    let line = |seconds: f32| {
        let mut params: Vec<f32> = DELAY.params.iter().map(|p| p.default).collect();
        params[LINE_TIME] = seconds;
        line_stems(&params, TEMPO, 48_000.0).handle_stems
    };
    assert_eq!(line(0.0103), [Some(0), None]);
    let pass = |seconds: f32, gain: f32, rate: f64| {
        let mut params: Vec<f32> = ALLPASS.params.iter().map(|p| p.default).collect();
        params[PASS_TIME] = seconds;
        params[PASS_FEEDBACK] = gain;
        pass_stems(&params, TEMPO, rate).handle_stems
    };
    assert_eq!(pass(0.0103, 0.5, 48_000.0), [Some(1), Some(0)], "after the stem at 0");
    assert_eq!(pass(0.0103, 0.0, 48_000.0), [Some(0), None], "no stem at 0 at gain 0");
    // 0.1 ms at 8 kHz is under a sample, so the floor of 2 holds it.
    assert_eq!(pass(0.0001, 0.5, 8_000.0), [None, Some(0)], "held at its floor");
}

/// A line whose time a floor holds says so, as its readout does: the
/// knob's time, then "held at" and the time it plays, which the face gives
/// its words as `time_now` (module-faces.md, The taps face, by module).
#[test]
fn a_held_time_is_said_held_in_the_words() {
    let said = |words: fn(&PanelRead<'_>) -> String, played: f64, params: &[f32]| {
        words(&PanelRead {
            data: &[],
            displays: &[played as f32],
            params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    let mut line: Vec<f32> = DELAY.params.iter().map(|p| p.default).collect();
    line[LINE_TIME] = 0.0001;
    let (t, held) = line_time(&line, TEMPO, 8_000.0);
    assert!(held, "0.1 ms at 8 kHz is under the 1-sample floor");
    let floor = kudelma_core::seconds_text(t, None);
    assert_eq!(
        said(line_words, t, &line),
        format!("Simple Delay. 0.10 ms, held at {floor}.")
    );
    let mut pass: Vec<f32> = ALLPASS.params.iter().map(|p| p.default).collect();
    pass[PASS_TIME] = 0.0001;
    let (t, held) = pass_time(&pass, TEMPO, 8_000.0);
    assert!(held, "the floor of 2 samples holds it");
    let floor = kudelma_core::seconds_text(t, None);
    assert!(
        said(pass_words, t, &pass).starts_with(&format!("Diffuser. 0.10 ms, held at {floor}, feedback 50%")),
        "{}",
        said(pass_words, t, &pass)
    );
    // Not held: the knob's time alone.
    line[LINE_TIME] = 0.2;
    let (t, held) = line_time(&line, TEMPO, 48_000.0);
    assert!(!held);
    assert_eq!(said(line_words, t, &line), "Simple Delay. 200 ms.");
}
