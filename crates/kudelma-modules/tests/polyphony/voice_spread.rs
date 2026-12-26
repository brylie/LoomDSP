//! Voice spread in a running engine: both sides of a stereo voice, and a
//! voice count that changes while it plays (polyphony.md, Voice spread).

use super::*;

/// Voice spread in Random gives both sides of a voice one offset (ADR-0045).
/// One 8-voice source feeds both inputs of Join, so each voice is stereo with
/// equal sides, and Voice spread runs as one copy per side of each voice. The
/// test reads each voice's two sides through Voice split's `out1`, with
/// `first` set to that voice, into Audio Out's left and right. Per voice, `out - in` is not 0, differs from the
/// other voices', and is the same on both sides. It compares `out - in`
/// because the source already differs per voice.
#[test]
fn voice_spread_gives_both_sides_of_a_voice_one_random_offset() {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    let spread = c.add_module(&voice::SPREAD).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(spread, param!(voice::SPREAD, "mode"), 2.0).unwrap();
    // 0.05 is past the range a new Spread starts on, so widen it first.
    common::set_wide(c, spread, param!(voice::SPREAD, "amount"), 0.05);
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "left"),
    )
    .unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), spread, input!(voice::SPREAD, "in"))
        .unwrap();
    c.connect_ports(spread, output!(voice::SPREAD, "out"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(
        c.last_report()
            .width(c.output(spread, output!(voice::SPREAD, "out")).unwrap()),
        Width { voices: 8, sides: 2 }
    );
    let mut offsets = Vec::new();
    for voice in 0..8 {
        parts
            .controller
            .set(split, param!(voice::SPLIT, "first"), voice as f32 + 1.0)
            .unwrap();
        let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
        for _ in 0..3 {
            parts.engine.process(&mut left, &mut right);
        }
        let input = 0.01 + voice as f32 * 0.01;
        let (left, right) = (left[511] - input, right[511] - input);
        assert_eq!(
            left.to_bits(),
            right.to_bits(),
            "voice {}: {left} and {right}",
            voice + 1
        );
        assert_ne!(left, 0.0, "voice {}", voice + 1);
        assert!(!offsets.contains(&left), "voice {} repeats {left}", voice + 1);
        offsets.push(left);
    }
}

/// Voice spread places its voices again when a running patch changes its
/// voice count. A 4-voice source feeds Voice spread, and Voice split reads
/// voice 2. In Even, voice 2 sits at its share of 4 voices, then at its share
/// of 8 once the source has 8, on the same running engine. In Random, voice
/// 2 keeps its offset, since its draw does not depend on the count.
#[test]
fn voice_spread_places_its_voices_again_when_the_count_changes() {
    let play = |mode: f32| {
        let mut parts = engine();
        let c = &mut parts.controller;
        let source = c.add_module(&test_modules::VOICES).unwrap();
        let spread = c.add_module(&voice::SPREAD).unwrap();
        let split = c.add_module(&voice::SPLIT).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(source, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
        c.set(spread, param!(voice::SPREAD, "mode"), mode).unwrap();
        // 0.1 is past the range a new Spread starts on, so widen it first.
        common::set_wide(c, spread, param!(voice::SPREAD, "amount"), 0.1);
        // Drift 0, so each voice sits exactly on its place.
        c.set(spread, param!(voice::SPREAD, "drift"), 0.0).unwrap();
        c.set(split, param!(voice::SPLIT, "first"), 2.0).unwrap();
        c.connect_ports(
            source,
            output!(test_modules::VOICES, "out"),
            spread,
            input!(voice::SPREAD, "in"),
        )
        .unwrap();
        c.connect_ports(spread, output!(voice::SPREAD, "out"), split, input!(voice::SPLIT, "in"))
            .unwrap();
        c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        // `test.voices` gives voice 2 0.01 plus 0.01.
        let input = 0.01 + 0.01;
        let four = render(&mut parts)[511] - input;
        parts
            .controller
            .set(source, param!(test_modules::VOICES, "voices"), 8.0)
            .unwrap();
        let eight = render(&mut parts)[511] - input;
        (four, eight)
    };
    let (four, eight) = play(0.0);
    let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
    let expected = 0.1 * kudelma_dsp::blend::spread_offset(1, 4);
    assert!(close(four, expected), "Even, 4 voices: {four}, expected {expected}");
    let expected = 0.1 * kudelma_dsp::blend::spread_offset(1, 8);
    assert!(close(eight, expected), "Even, 8 voices: {eight}, expected {expected}");

    let (four, eight) = play(2.0);
    assert_ne!(four, 0.0, "Random gives voice 2 an offset");
    assert_eq!(four, eight, "Random keeps voice 2's offset");
}
