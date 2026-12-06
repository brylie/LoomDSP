//! Tests for the taps faces of the Delay Line and the All-Pass: each
//! module's time is the time its `process` reads at.

use super::*;
use loom_core::testing::run;
use loom_core::{ModuleConfig, ModuleRole};

/// The tempo the faces are drawn at; the lines have none, so any will do.
const TEMPO: Tempo = Tempo {
    bpm: 120.0,
    quarters_per_bar: 4.0,
};

/// The `time_now` a Delay Line at `rate` publishes after a block with its
/// knob at `seconds` and nothing on its Time input.
fn line_time_now(rate: f32, seconds: f32) -> f32 {
    let ModuleRole::Dsp(create) = DELAY.role else {
        unreachable!()
    };
    let mut module = create(&ModuleConfig {
        sample_rate: rate,
        max_block: 64,
    });
    module.set_param(LINE_TIME, seconds);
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

/// The Delay Line's face takes its time from the code its `process` runs:
/// its `TapsTime` equals the `time_now` it publishes, at 48 kHz and at
/// 8 kHz, where its shortest knob is under its 1-sample floor and held
/// there (module-faces.md, The stems).
#[test]
fn the_delay_lines_time_is_its_time_now() {
    for (rate, seconds) in [(48_000.0, 0.2), (48_000.0, 0.0001), (48_000.0, 2.0), (8_000.0, 0.0001)] {
        let (time, held) = line_time(&[seconds], TEMPO, f64::from(rate));
        let now = line_time_now(rate, seconds);
        assert!(
            (time as f32 - now).abs() < 1e-7,
            "{rate} Hz, {seconds} s: {time} for {now}"
        );
        assert_eq!(held, rate == 8_000.0, "{rate} Hz, {seconds} s");
    }
    assert_eq!(line_time(&[0.0001], TEMPO, 8_000.0), (1.0 / 8_000.0, true));
}

/// The Delay Line's picture is one stem at its time, at full level, and the
/// Time handle at the knob's value, at height 1; its words are its name and
/// its time (module-faces.md, The taps face, by module).
#[test]
fn the_delay_line_draws_one_stem_and_says_its_time() {
    let picture = line_stems(&[0.2], TEMPO, 48_000.0);
    assert_eq!(picture.time, f64::from(0.2f32));
    assert!(!picture.held);
    assert_eq!(
        picture.stems,
        [Stem {
            time: 0.2,
            level: 1.0,
            faded: false
        }]
    );
    assert_eq!(picture.handles, [[0.2, 1.0]]);
    let read = PanelRead {
        displays: &[0.2],
        params: &[0.2],
        tempo: 120.0,
        beats_per_bar: 4.0,
    };
    assert_eq!(line_words(&read), "Delay Line. 200 ms.");
    let FaceDraw::Taps { axis, beats, .. } = LINE_FACE.draws else {
        unreachable!()
    };
    assert_eq!(axis, [0.0001, 2.0], "the Time knob's own range");
    assert!(!beats, "a line has no tempo");
}
