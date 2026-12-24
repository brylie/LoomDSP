use super::*;

/// Limits of one second of audio.
fn limits(channels: usize, frame_length: Option<u32>) -> BufferSpec {
    BufferSpec {
        channels,
        max_seconds: 1.0,
        frame_length,
        wavetable: false,
        files: true,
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
    assert_eq!(back, lower, "another rate is no other sound");
    assert!(lower.is_converted() && !back.is_converted());
    let bare = lower.unconverted();
    assert_eq!((bare.bytes(), bare.sample_rate()), (4_800 * 4, 48_000.0));
    assert!(!bare.is_converted() && bare.same_source(&lower));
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

/// The length of what is made is known before it is made, and so is what a slot keeps.
#[test]
fn the_length_is_known_before() {
    for frames in [1, 255, 256, 4_801, 48_000, 48_001] {
        let long = source(vec![0.5; frames]);
        for limits in [limits(1, None), limits(1, Some(256))] {
            let kept = limits.kept_frames(frames, 48_000.0);
            for rate in [8_000.0, 22_050.5, 44_100.0, 48_000.0, 96_000.0] {
                let made = Buffer::converted_frames(kept, 48_000.0, &limits, rate);
                if kept == 0 {
                    continue;
                }
                let buffer = Buffer::convert(Arc::clone(&long), &limits, rate, &|| false).unwrap();
                assert_eq!(buffer.source().frames(), kept, "{frames} at {rate}");
                assert_eq!(buffer.frames(), made.unwrap_or(kept), "{frames} at {rate}");
                let extra = made.map_or(0, |made| made * 4);
                assert_eq!(buffer.bytes(), kept * 4 + extra, "{frames} at {rate}");
            }
        }
    }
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

/// Audio that 24 bits hold at full scale 1 stays as it is, at scale 1.
#[test]
fn audio_of_24_bits_is_not_changed() {
    let steps = [0, 1, -1, 4_194_304, 8_388_607, -8_388_608];
    let audio: Vec<f32> = steps.iter().map(|&n| n as f32 / 8_388_608.0).collect();
    let (samples, _) = Samples::new(vec![audio.clone()], 48_000.0);
    assert_eq!(samples.channel(0), audio);
    assert_eq!(samples.scale(), Scale::ONE);
    let (silence, _) = Samples::new(vec![vec![0.0, f32::NAN]], 48_000.0);
    assert_eq!(silence.scale(), Scale::ONE);
}

/// Other audio is rounded to 24 bits of the smallest power of two that holds
/// its peak, so the error is at most half of one of those steps.
#[test]
fn other_audio_is_rounded_at_its_peak() {
    for (peak, scale) in [
        (1e-7, 2.0_f32.powi(-23)),
        (0.1, 0.125),
        (1.0, 1.0),
        (3.0, 4.0),
        (900.0, 1024.0),
    ] {
        let audio: Vec<f32> = (0..1_000).map(|n| (n as f32 * 0.7).sin() * peak).collect();
        let (samples, _) = Samples::new(vec![audio.clone(), vec![0.0; 1_000]], 48_000.0);
        assert_eq!(samples.scale().value(), scale);
        let half = f64::from(scale) / 8_388_608.0 / 2.0;
        for (&kept, &was) in samples.channel(0).iter().zip(&audio) {
            assert!((f64::from(kept) - f64::from(was)).abs() <= half);
        }
    }
}

/// Nothing is lost in a second round: at every scale, audio that was rounded is
/// the same after it is made again at that scale, its peak, its smallest step,
/// and all between. A peak too small for any scale keeps fewer bits, and those
/// stay too.
#[test]
fn a_second_round_loses_nothing() {
    let shape: Vec<f32> = (0..500).map(|n| (n as f32 * 0.37).sin()).collect();
    for scale in Scale::all() {
        for level in [1.0, 0.999, 0.51, 1e-5] {
            let audio: Vec<f32> = shape.iter().map(|x| x * scale.value() * level).collect();
            let (first, _) = Samples::with_scale(vec![audio], 48_000.0, scale);
            assert_eq!(first.scale(), scale);
            let (second, cleaned) = Samples::with_scale(vec![first.channel(0).to_vec()], 48_000.0, scale);
            assert_eq!(first.channel(0), second.channel(0));
            assert_eq!(cleaned, Cleaned::default());
        }
    }
    let (tiny, _) = Samples::new(vec![vec![3e-13, -1e-13]], 48_000.0);
    assert_eq!(tiny.scale(), Scale::LEAST);
    assert!(tiny.channel(0)[0] > 0.0);
    let (again, _) = Samples::with_scale(vec![tiny.channel(0).to_vec()], 48_000.0, tiny.scale());
    assert_eq!(again.channel(0), tiny.channel(0));
}

/// A huge value and what is no number are dealt with before the peak is taken,
/// so they cannot hide the rest.
#[test]
fn a_huge_sample_hides_nothing() {
    let (samples, cleaned) = Samples::new(vec![vec![0.1, f32::INFINITY, f32::NAN]], 48_000.0);
    assert_eq!(samples.scale().value(), 0.125);
    assert_eq!(cleaned.silenced, 2);
    let (samples, cleaned) = Samples::new(vec![vec![0.1, f32::MAX]], 48_000.0);
    assert_eq!(samples.scale(), Scale::MOST);
    assert_eq!((samples.channel(0)[1], cleaned.limited), (1_000.0, 1));
    assert!((samples.channel(0)[0] - 0.1).abs() < 1e-4);
}

/// Whole numbers of 32 bits are rounded once, to the nearest of 24 bits. Made
/// into floats first, the one here would be rounded up twice, past the half.
#[test]
fn whole_numbers_are_rounded_once() {
    // Two 24-bit steps and a little less than a half, then a full scale.
    let sample = 0x4000_027f;
    let samples = Samples::from_32_bits(vec![vec![sample, i32::MIN]], 48_000.0, None).0;
    assert_eq!(samples.scale(), Scale::ONE);
    assert_eq!(samples.channel(0), [0x40_0002 as f32 / 8_388_608.0, -1.0]);
    let twice = (f64::from(sample) / 2_147_483_648.0) as f32;
    assert_eq!(Scale::ONE.to_steps(twice), 0x40_0003, "as it would have been");

    let quiet = Samples::from_32_bits(vec![vec![1 << 20, -(1 << 20) + 3]], 48_000.0, None).0;
    assert_eq!(quiet.scale().value(), 2.0_f32.powi(-11));
    assert_eq!(quiet.channel(0)[0], 0.000_488_281_2, "the last step below the scale");
    let exact = Samples::from_32_bits(vec![vec![0x1234_5600, 0]], 48_000.0, None).0;
    assert_eq!(exact.scale(), Scale::ONE);
    let silence = Samples::from_32_bits(vec![vec![0; 4]], 48_000.0, None).0;
    assert_eq!((silence.scale(), silence.frames()), (Scale::ONE, 4));
}

/// Whole numbers of 32 bits at a stated scale are rounded once, to the nearest
/// step of 24 bits, where a float between would give the next one. They are made
/// safe too.
#[test]
fn whole_numbers_at_a_scale_are_rounded_once() {
    let scale = Scale::from_value(0.5).unwrap();
    // Just under half a step over a large number of steps: a float first would
    // round it up to the half, and then to the next step.
    let sample = (0x40_0001 << 8) + 127;
    let (samples, cleaned) = Samples::from_32_bits(vec![vec![sample, i32::MIN]], 48_000.0, Some(scale));
    assert_eq!(samples.scale(), scale);
    assert_eq!(samples.channel(0), [scale.from_steps(0x40_0001), -0.5]);
    assert_eq!(cleaned, Cleaned::default());
    let twice = scale.to_steps((f64::from(sample) / 2_147_483_648.0 * 0.5) as f32);
    assert_eq!(twice, 0x40_0002, "two roundings give another step");
    let (loud, cleaned) = Samples::from_32_bits(vec![vec![i32::MIN]], 48_000.0, Some(Scale::MOST));
    assert_eq!((loud.channel(0)[0], cleaned.limited), (-Samples::LIMIT, 1));
}

/// A part of some audio keeps the scale of all of it, and audio converted to
/// another rate is not rounded.
#[test]
fn a_part_keeps_its_scale() {
    let mut audio = vec![0.001; 96_000];
    audio[90_000] = 0.9;
    let long = source(audio);
    let buffer = Buffer::convert(Arc::clone(&long), &limits(1, None), 44_100.0, &|| false).unwrap();
    assert_eq!(buffer.source().frames(), 48_000);
    assert_eq!(buffer.source().scale(), long.scale());
    let off = |&x: &f32| Scale::ONE.from_steps(Scale::ONE.to_steps(x)) != x;
    assert!(buffer.channel(0).iter().any(off));
}

/// A wavetable slot of frames of `frame_length`.
fn wavetable(frame_length: u32) -> BufferSpec {
    BufferSpec {
        frame_length: Some(frame_length),
        wavetable: true,
        files: true,
        ..limits(1, None)
    }
}

/// Criterion "`misfit` in a wavetable slot" (wavetables.md): it takes 3,000
/// samples at 256 and refuses empty audio, stereo audio, 1,048,577 samples,
/// and 200 samples at 256. A slot in frames without the option still refuses
/// 3,000 samples at 256.
#[test]
fn misfit_in_a_wavetable_slot() {
    let misfit = |buffer: Buffer, limits: BufferSpec| buffer.misfit(&limits);
    assert_eq!(misfit(audio(1, 3_000), wavetable(256)), None);
    assert_eq!(misfit(audio(1, 1_048_576), wavetable(256)), None);
    assert_eq!(misfit(audio(1, 0), wavetable(256)), Some("the audio is empty"));
    assert_eq!(
        misfit(audio(2, 3_000), wavetable(256)),
        Some("the audio has more channels than the slot holds")
    );
    assert_eq!(
        misfit(audio(1, 1_048_577), wavetable(256)),
        Some("the audio is longer than the slot holds")
    );
    assert_eq!(
        misfit(audio(1, 200), wavetable(256)),
        Some("the audio is shorter than one frame")
    );
    let frames = BufferSpec {
        max_seconds: 60.0,
        ..limits(1, Some(256))
    };
    assert_eq!(
        misfit(audio(1, 3_000), frames),
        Some("the audio does not hold whole frames")
    );
}

/// In a wavetable slot, the audio's own frame length wins over the slot's, and
/// a slot in frames without the option keeps its own.
#[test]
fn the_frame_length_is_the_audios() {
    let table = audio(1, 3_000);
    assert_eq!(table.frame_length(), None);
    assert_eq!(
        table.misfit(&wavetable(4_096)),
        Some("the audio is shorter than one frame")
    );
    let one_cycle = table.with_frame_length(Some(3_000));
    assert_eq!(one_cycle.frame_length(), Some(3_000));
    assert_eq!(one_cycle.misfit(&wavetable(4_096)), None);
    assert_eq!(
        table.with_frame_length(Some(4_096)).misfit(&wavetable(256)),
        Some("the audio is shorter than one frame")
    );
    assert!(one_cycle.same_source(&table), "a new frame length shares the audio");
    assert_ne!(one_cycle, table, "a new frame length is another value");
    assert_eq!(one_cycle.unconverted(), one_cycle, "unconverted keeps the frame length");
    assert_eq!(one_cycle.with_slices(vec![10]).frame_length(), Some(3_000));
    let frames = limits(1, Some(4));
    assert_eq!(
        audio(1, 10).with_frame_length(Some(5)).misfit(&frames),
        Some("the audio does not hold whole frames"),
        "a slot without the option keeps its own frame length"
    );
}

/// A wavetable's frame length is 256, 512, 1,024, 2,048, or 4,096, or the
/// audio's whole length from 2 to 65,536 samples (One cycle). Any other is
/// refused, on every path into a slot (wavetables.md, In the patch file).
#[test]
fn a_frame_length_must_be_one_a_wavetable_reads() {
    let not_read = Some("its frame length is not one that this version reads");
    let stated = |frames: usize, length: u32| audio(1, frames).with_frame_length(Some(length)).misfit(&wavetable(256));
    for length in [0, 1, 3, 300, 8_192] {
        assert_eq!(stated(10_000, length), not_read, "{length}");
    }
    for length in [256, 512, 1_024, 2_048, 4_096] {
        assert_eq!(stated(10_000, length), None, "{length}");
    }
    assert_eq!(stated(3_000, 3_000), None, "One cycle");
    assert_eq!(stated(2, 2), None, "the shortest cycle");
    assert_eq!(stated(65_536, 65_536), None, "the longest cycle");
    assert_eq!(stated(65_537, 65_537), not_read, "longer than a cycle can be");
    assert_eq!(stated(1, 1), not_read, "shorter than a cycle can be");
    assert_eq!(stated(3_000, 2_999), not_read, "not the whole length");
}

/// Audio cut into frames elsewhere plays at its own rate in a slot without
/// frames, so it is converted there. A slot with frames plays at any rate.
#[test]
fn the_slot_says_whether_frames_play_at_any_rate() {
    let framed = Buffer::new(vec![vec![0.5; 512]], 44_100.0).with_frame_length(Some(256));
    assert!(!framed.plays_at(&limits(1, None), 48_000.0));
    assert!(framed.plays_at(&limits(1, None), 44_100.0));
    assert!(framed.plays_at(&limits(1, Some(256)), 48_000.0));
}

/// A wavetable is never sent to conversion: it plays at any rate, and is
/// kept whole with the slot's frame length.
#[test]
fn a_wavetable_is_never_converted() {
    let limits = wavetable(256);
    assert_eq!(Buffer::converted_frames(3_000, 44_100.0, &limits, 48_000.0), None);
    let made = Buffer::convert(
        Arc::new(Samples::new(vec![vec![0.5; 3_000]], 44_100.0).0),
        &limits,
        48_000.0,
        &|| false,
    )
    .unwrap();
    assert!(!made.is_converted());
    assert_eq!(made.frames(), 3_000, "kept whole, not cut to 11 frames");
    assert_eq!(made.frame_length(), Some(256));
    assert!(made.plays_at(&limits, 48_000.0));
    assert!(audio(1, 3_000).with_frame_length(Some(256)).plays_at(&limits, 96_000.0));
    assert_eq!(made.misfit(&limits), None);
}

/// `audio_id` names the samples the engine plays: a clone and a rebuild that
/// shares them (other slices, another frame length) keep it, and a new load
/// of the same samples has its own.
#[test]
fn the_audio_id_follows_the_played_samples() {
    let buffer = audio(1, 100);
    assert_eq!(buffer.clone().audio_id(), buffer.audio_id());
    assert_eq!(buffer.with_slices(vec![10, 20]).audio_id(), buffer.audio_id());
    assert_eq!(buffer.with_frame_length(Some(10)).audio_id(), buffer.audio_id());
    let again = audio(1, 100);
    assert_ne!(again.audio_id(), buffer.audio_id());
}

/// A new load never has the `audio_id` of audio that was freed before it,
/// even when it is the same length and the allocator gives it the same
/// memory, where an id made from the address would repeat.
#[test]
fn a_new_load_never_repeats_a_freed_audio_id() {
    let mut ids = std::collections::HashSet::new();
    for _ in 0..64 {
        let buffer = audio(1, 100);
        assert!(ids.insert(buffer.audio_id()), "an id repeats");
    }
}
