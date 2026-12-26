use super::*;
use kudelma_core::ModuleConfig;
use kudelma_core::testing::run;

/// 12 semitones output 0.1, one octave in the pitch signal.
#[test]
fn twelve_semitones_is_one_octave() {
    let ModuleRole::Dsp(create) = PITCH_CONSTANT.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 4,
    });
    m.set_param(0, 12.0);
    m.reset();
    let mut out = [0.0; 4];
    run(m.as_mut(), 48_000.0, &[], &[], &mut [&mut out], &[]);
    assert!(out.iter().all(|v| (v - 0.1).abs() < 1e-7), "{out:?}");
}

/// Its tile reads the pitch as a note name, with the distance in cents.
#[test]
fn it_reads_as_a_note() {
    let ModuleRole::Dsp(create) = PITCH_CONSTANT.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 4,
    });
    let mut note = |semitones: f32| {
        m.set_param(PitchConstant::SEMITONES, semitones);
        m.reset();
        run(m.as_mut(), 48_000.0, &[], &[], &mut [&mut [0.0; 4]], &[]);
        let mut shown = [f32::NAN];
        m.displays(&mut shown);
        PITCH_CONSTANT.displays[PitchConstant::NOTE_DISPLAY]
            .range
            .text(shown[0])
    };
    assert_eq!(note(4.0), "E4");
    assert_eq!(note(4.2), "E4 +20¢");
    assert_eq!(note(-48.0), "C0");
}
