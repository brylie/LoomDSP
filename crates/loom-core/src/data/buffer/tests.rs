use super::*;

/// Limits of one second of audio.
fn limits(channels: usize, frame_length: Option<u32>) -> BufferSpec {
    BufferSpec {
        channels,
        max_seconds: 1.0,
        frame_length,
    }
}

/// `channels` channels of `frames` samples at 48 kHz.
fn audio(channels: usize, frames: usize) -> Buffer {
    Buffer::new(vec![vec![0.5; frames]; channels], 48_000.0)
}

/// One channel of `values` at 48 kHz, ready to convert.
fn source(values: Vec<f32>) -> Arc<Samples> {
    Arc::new(Samples::new(vec![values], 48_000.0).0)
}

/// A buffer must be of the slot's size and shape. Nothing else is taken in, so
/// the audio thread never checks.
#[test]
fn a_buffer_must_fit_its_slot() {
    let fits = |buffer: Buffer, limits: BufferSpec| buffer.misfit(&limits).is_none();
    assert!(fits(audio(1, 48_000), limits(1, None)));
    assert!(fits(audio(1, 10), limits(2, None)), "mono audio fits a stereo slot");
    assert!(!fits(audio(1, 48_001), limits(1, None)));
    assert!(!fits(audio(2, 10), limits(1, None)));
    assert!(!fits(audio(1, 0), limits(1, None)));
    assert!(fits(audio(1, 512), limits(1, Some(256))));
    assert!(!fits(audio(1, 500), limits(1, Some(256))));
}

/// What is not a number or is infinite becomes silence, and what is too loud
/// is limited, when the samples are made: one such sample can silence a filter
/// for good.
#[test]
fn bad_samples_become_silence() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let (samples, cleaned) = Samples::new(vec![vec![0.5, bad, 0.25]], 48_000.0);
        assert_eq!(samples.channel(0), [0.5, 0.0, 0.25]);
        assert_eq!((cleaned.silenced, cleaned.limited), (1, 0));
    }
    let (samples, cleaned) = Samples::new(vec![vec![2_000.0, -f32::MAX, 1e-31, 1_000.0]], 48_000.0);
    assert_eq!(samples.channel(0), [1_000.0, -1_000.0, 0.0, 1_000.0]);
    assert_eq!((cleaned.silenced, cleaned.limited), (0, 2));
}

/// The filter overshoots a square wave at the limit, and the result is held
/// at the limit again, so what the engine reads is always safe.
#[test]
fn a_converted_buffer_is_safe_too() {
    let square: Vec<f32> = (0..9_600)
        .map(|n| if (n / 100) % 2 == 0 { f32::MAX } else { f32::MIN })
        .collect();
    let buffer = Buffer::convert(source(square), &limits(1, None), 44_100.0, &|| false).unwrap();
    assert!(buffer.channel(0).iter().all(|x| x.is_finite() && x.abs() <= 1_000.0));
    assert!(buffer.channel(0).iter().any(|x| x.abs() > 990.0));
}

/// The original is kept beside the converted audio, so going to another rate
/// and back is exact, and nothing is kept twice at one rate.
#[test]
fn converting_keeps_the_original() {
    let original = source((0..4_800).map(|n| (n as f32 * 0.1).sin()).collect());
    let lower = Buffer::convert(Arc::clone(&original), &limits(1, None), 44_100.0, &|| false).unwrap();
    assert_eq!((lower.frames(), lower.sample_rate()), (4_410, 44_100.0));
    assert_eq!(lower.bytes(), (4_800 + 4_410) * 4);
    assert!(!lower.plays_at(&limits(1, None), 48_000.0));
    let back = Buffer::convert(Arc::clone(lower.source()), &limits(1, None), 48_000.0, &|| false).unwrap();
    assert_eq!(back.channel(0), original.channel(0));
    assert_eq!(back.bytes(), 4_800 * 4);
    assert!(back.same_source(&lower));
    assert_ne!(back, lower, "one is played at another rate");
}

/// A slot with a frame length takes the samples as they are.
#[test]
fn frames_are_never_resampled() {
    let table = Buffer::convert(source(vec![0.5; 512]), &limits(1, Some(256)), 44_100.0, &|| false).unwrap();
    assert_eq!((table.frames(), table.sample_rate()), (512, 48_000.0));
    assert!(table.plays_at(&limits(1, Some(256)), 44_100.0));
}

/// A conversion that rounds up never passes what the slot holds.
#[test]
fn a_converted_buffer_fits_the_slot() {
    let buffer = Buffer::convert(source(vec![0.5; 48_000]), &limits(1, None), 22_050.5, &|| false).unwrap();
    assert_eq!(buffer.misfit(&limits(1, None)), None);
}

/// Audio longer than its slot is cut at its own rate, so it fits whatever the
/// engine's rate is, also when nothing is converted.
#[test]
fn audio_longer_than_its_slot_is_cut() {
    let long = source((0..50_000).map(|n| n as f32 / 50_000.0).collect());
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let buffer = Buffer::convert(Arc::clone(&long), &limits(1, None), rate, &|| false).unwrap();
        assert_eq!(buffer.misfit(&limits(1, None)), None, "{rate}");
        assert_eq!(buffer.source().channel(0), &long.channel(0)[..48_000], "{rate}");
    }
    let frames = limits(1, Some(256));
    let buffer = Buffer::convert(source(vec![0.5; 700]), &frames, 44_100.0, &|| false).unwrap();
    assert_eq!((buffer.frames(), buffer.misfit(&frames)), (512, None));
}

/// Even one sample at a high rate stays a sample at a low one, so the slot
/// takes it.
#[test]
fn a_very_short_sound_stays_a_sound() {
    for from in [96_000.0, 192_000.0, 384_000.0] {
        let click = Arc::new(Samples::new(vec![vec![1.0]; 2], from).0);
        let buffer = Buffer::convert(click, &limits(2, None), 44_100.0, &|| false).unwrap();
        assert_eq!((buffer.frames(), buffer.misfit(&limits(2, None))), (1, None), "{from}");
    }
}

/// A conversion can be stopped part way through.
#[test]
fn a_conversion_stops_when_asked() {
    let calls = std::cell::Cell::new(0);
    let stop = || {
        calls.set(calls.get() + 1);
        calls.get() > 1
    };
    let stopped = Buffer::convert(source(vec![0.5; 48_000]), &limits(1, None), 44_100.0, &stop);
    assert_eq!(stopped.unwrap_err(), ConvertError::Stopped);
    assert_eq!(calls.get(), 2);
}

/// Changing slice points shares the samples, so it costs no audio memory.
#[test]
fn slices_do_not_copy_the_audio() {
    let buffer = audio(1, 100);
    let sliced = buffer.with_slices(vec![50, 10, 10, 100, 7]);
    assert_eq!(sliced.slices(), [7, 10, 50], "in order, once each, inside the audio");
    assert!(sliced.same_source(&buffer));
    assert_ne!(sliced, buffer);
    assert!(buffer.slices().is_empty());
    let many = buffer.with_slices((0..100).collect());
    assert_eq!(many.slices().len(), Buffer::MAX_SLICES);
}

/// Slice points belong to the original, and follow the audio to another rate.
#[test]
fn slices_follow_the_rate() {
    let buffer = Buffer::convert(source(vec![0.5; 4_800]), &limits(1, None), 24_000.0, &|| false).unwrap();
    let sliced = buffer.with_slices(vec![1_000, 4_799]);
    assert_eq!(sliced.source_slices(), [1_000, 4_799]);
    assert_eq!(sliced.slices(), [500, 2_399]);
}

/// A mono buffer plays on both sides of a stereo reader.
#[test]
fn a_mono_buffer_fills_both_sides() {
    let buffer = Buffer::new(vec![vec![0.1, 0.2]], 44_100.0);
    assert_eq!(buffer.channel(1), buffer.channel(0));
    assert_eq!(buffer.bytes(), 8);
}
