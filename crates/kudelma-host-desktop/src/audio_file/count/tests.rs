use super::*;
use crate::audio_file::{CONVERTED, ORIGINALS};
use crate::audio_folder::encode;
use kudelma_patch::Patch;
use kudelma_patch::data::PatchData;
use std::sync::Arc;

/// Limits of a slot.
fn slot(channels: usize, seconds: f32, frame_length: Option<u32>) -> BufferSpec {
    BufferSpec {
        channels,
        max_seconds: seconds,
        frame_length,
        wavetable: false,
        files: true,
    }
}

/// A file of 1,000 bytes with these facts.
fn file(rate: u32, channels: u8, frames: u64) -> Seen {
    Seen::Audio(FileFacts {
        size: 1_000,
        rate,
        channels,
        bits: 16,
        frames,
    })
}

/// What a file takes in a slot, in an engine at 48 kHz: file, original, and converted.
fn takes(seen: Seen, limits: BufferSpec) -> [u64; 3] {
    let audio = PlaceAudio::of_file(&seen, None, Some(&limits), 48_000.0);
    [audio.file, audio.original, audio.converted]
}

/// A place counts what its slot keeps, and the whole file.
#[test]
fn a_place_counts_what_its_slot_keeps() {
    let stereo = slot(2, 600.0, None);
    assert_eq!(takes(file(48_000, 2, 48_000), stereo), [1_000, 384_000, 0]);
    // Mixed to mono as it is read.
    let mono = slot(1, 600.0, None);
    assert_eq!(takes(file(48_000, 2, 48_000), mono), [1_000, 192_000, 0]);
    // Mono stays mono in a stereo slot.
    assert_eq!(takes(file(48_000, 1, 48_000), stereo), [1_000, 192_000, 0]);
    // 25 minutes in a slot of 10 seconds.
    let short = slot(1, 10.0, None);
    let long = file(48_000, 1, 25 * 60 * 48_000);
    assert_eq!(takes(long, short), [1_000, 480_000 * 4, 0]);
    // A slot with a frame length plays whole frames at their own rate.
    let table = slot(1, 10.0, Some(64));
    let frames = file(44_100, 1, 64 * 300);
    assert_eq!(takes(frames, table)[1..3], [256 * 64 * 4, 0]);
    // It cannot read less than one frame.
    assert_eq!(takes(file(44_100, 1, 63), table), [1_000, 0, 0]);
}

/// A file that needs more memory than one file may take as it is read counts only the
/// start that is read, as the load keeps only that start.
#[test]
fn one_file_counts_only_what_is_read_of_it() {
    let stereo = slot(2, 1_800.0, None);
    let long = file(48_000, 2, 1_800 * 48_000);
    assert_eq!(takes(long, stereo)[1], crate::audio_file::MAX_LOAD_BYTES as u64);
    let mono = slot(1, 1_800.0, None);
    let long = file(48_000, 1, 1_800 * 48_000);
    assert_eq!(takes(long, mono)[1], 1_800 * 48_000 * 4);
}

/// Converted audio counts as many frames as the converter makes.
#[test]
fn converted_audio_counts_what_is_made() {
    let limits = slot(1, 600.0, None);
    for rate in [8_000, 11_025, 44_100, 48_001, 96_000, 192_000] {
        for frames in [1_usize, 7, 1_000, 44_101] {
            let buffer = Buffer::new(vec![vec![0.25; frames]], rate as f32);
            let made = Buffer::convert(Arc::clone(buffer.source()), &limits, 48_000.0, &|| false).unwrap();
            let held = made.bytes() - buffer.source().bytes();
            let [_, original, converted] = takes(file(rate, 1, frames as u64), limits);
            assert_eq!(original as usize, frames * 4);
            let wanted = if rate == 48_000 { 0 } else { held };
            assert_eq!(converted as usize, wanted, "{frames} frames at {rate}");
        }
    }
}

/// What cannot be read counts its size. So does a file that only an unknown slot
/// names. A missing one counts its place.
#[test]
fn what_cannot_be_read_counts_its_size() {
    let limits = slot(1, 600.0, None);
    let bad = Seen::Not {
        size: 70,
        why: LoadError::Incomplete,
    };
    assert_eq!(takes(bad, limits), [70, 0, 0]);
    assert_eq!(takes(Seen::MISSING, limits), [0, 0, 0]);
    let unknown = PlaceAudio::of_file(&file(48_000, 1, 48_000), None, None, 48_000.0);
    assert_eq!(
        unknown.amounts(),
        Amounts {
            files: 1_000,
            places: 1,
            ..Amounts::default()
        }
    );
}

/// A patch with `test.data` modules of these numbers, and the place of each.
fn places(ids: &[u32]) -> Vec<DataPlace> {
    let modules: Vec<String> = ids
        .iter()
        .map(|id| format!("(id: {id}, kind: \"test.data@1\", data: {{\"audio\": Buffer(file: \"S.audio/a.flac\")}})"))
        .collect();
    let mut patch = Patch::from_ron(&format!("Patch(version: 1, modules: [{}])", modules.join(", "))).unwrap();
    let mut places = Vec::new();
    patch.each_data(|place, _, entry| {
        assert!(matches!(entry, PatchData::Buffer(_)));
        places.push(place.clone());
    });
    places
}

/// Room for converted audio goes in the order of the places. What has no room takes
/// none, so a smaller one after it still fits, and it counts for its original. A file
/// in several places counts as silent once.
#[test]
fn room_goes_in_the_order_of_the_places() {
    let places = places(&[1, 2, 3, 4, 5]);
    let sounds = ["a", "b", "b", "c", "d"];
    let converted = [60, 50, 50, 40, 1];
    let all = places.iter().zip(sounds).zip(converted);
    let mut found: Vec<Place> = all
        .map(|((place, sound), converted)| Place {
            place: place.clone(),
            sound: Sound::File(sound.into()),
            audio: PlaceAudio {
                original: 10,
                converted,
                ..PlaceAudio::default()
            },
            plays: false,
        })
        .collect();
    // The order they are found in does not matter.
    found.reverse();
    let limits = Limits {
        converted: 100,
        ..Limits::PATCH
    };
    let count = Count::of(found, &limits);
    let silent: Vec<DataPlace> = count.silent.iter().cloned().collect();
    assert_eq!(silent, [places[1].clone(), places[2].clone(), places[4].clone()]);
    assert_eq!(count.silent_sounds, 2);
    assert_eq!((count.amounts.converted, count.amounts.originals), (100, 50));
    assert_eq!(count.amounts.places, 5);
}

/// The number that stands for audio with no file is never smaller than the file
/// that a save writes: noise, which FLAC cannot make smaller.
#[test]
fn the_estimate_is_never_too_small() {
    let mut state = 1_u32;
    let mut noise = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((state >> 8) as i32 - (1 << 23)) as f32 / (1 << 23) as f32
    };
    for channels in [1, 2] {
        for frames in [1, 2, 15, 16, 17, 4_095, 4_096, 4_097, 1_000_000] {
            let samples = (0..channels).map(|_| (0..frames).map(|_| noise()).collect());
            let buffer = Buffer::new(samples.collect(), 48_000.0);
            let file = encode(buffer.source(), &|| false).unwrap();
            let most = most_encoded(&buffer);
            assert!(file.len() as u64 <= most, "{frames} frames: {} > {most}", file.len());
        }
    }
}

/// What plays keeps its room, wherever it is. The rest goes in the order of the places.
#[test]
fn what_plays_keeps_its_room() {
    let places = places(&[1, 2, 3, 4]);
    let place = |at: usize, converted, plays| Place {
        place: places[at].clone(),
        sound: Sound::Memory(at),
        audio: PlaceAudio {
            converted,
            ..PlaceAudio::default()
        },
        plays,
    };
    let limits = Limits {
        converted: 100,
        ..Limits::PATCH
    };
    let found = vec![
        place(0, 60, false),
        place(1, 30, false),
        place(2, 20, false),
        place(3, 60, true),
    ];
    let count = Count::of(found, &limits);
    let silent: Vec<DataPlace> = count.silent.iter().cloned().collect();
    assert_eq!(silent, [places[0].clone(), places[2].clone()]);
    assert_eq!(count.amounts.converted, 90);
}

/// The promise of the limits, through the count itself. Two sounds in stereo fill the
/// memory for originals between them, since one file is cut at 512 MB as it is read.
/// With the engine at their own rate or lower, both play whole. With the engine at
/// twice their rate, their converted audio passes its own memory, and one is silent.
#[test]
fn audio_within_the_limits_plays_whole_up_to_its_own_rate() {
    let at = places(&[1, 2]);
    let count = |file_rate: u32, engine_rate: u32| {
        let frames = ORIGINALS / 2 / (2 * SAMPLE);
        let seen = file(file_rate, 2, frames);
        let limits = slot(2, (frames / u64::from(file_rate) + 1) as f32, None);
        let place = |index: usize| Place {
            place: at[index].clone(),
            sound: Sound::File(format!("{index}").into()),
            audio: PlaceAudio::of_file(&seen, None, Some(&limits), engine_rate as f32),
            plays: true,
        };
        Count::of(vec![place(0), place(1)], &Limits::PATCH)
    };
    for (file_rate, engine_rate) in [(48_000, 48_000), (48_000, 44_100), (96_000, 48_000)] {
        let count = count(file_rate, engine_rate);
        assert!(count.silent.is_empty(), "{file_rate} Hz on {engine_rate} Hz");
        assert_eq!(count.amounts.originals, ORIGINALS);
        assert!(count.amounts.converted <= CONVERTED);
        assert_eq!(count.amounts.past(&Limits::PATCH), None);
    }
    assert_eq!(count(48_000, 96_000).silent.len(), 1);
}

/// A built-in table counts its levels once, however many places play it, and
/// is no place and no file: Harmonics takes 6.3 MB for two places, and Basic
/// 0.4 MB (`docs/design/wavetables.md`, rule 27).
#[test]
fn a_builtin_table_counts_once() {
    let at = |module| Place {
        place: DataPlace {
            definition: None,
            module,
            held: None,
            slot: "table".to_string(),
        },
        sound: Sound::Builtin(Builtin::Harmonics),
        audio: PlaceAudio::of_builtin(Builtin::Harmonics),
        plays: true,
    };
    let count = Count::of(vec![at(1), at(2)], &Limits::PATCH);
    let mb = |bytes: u64| bytes as f64 / 1e6;
    assert!(
        (mb(count.amounts.originals) - 6.3).abs() < 0.05,
        "{}",
        mb(count.amounts.originals)
    );
    assert_eq!((count.amounts.files, count.amounts.places), (0, 0));
    let basic = mb(PlaceAudio::of_builtin(Builtin::Basic).original);
    assert!((basic - 0.4).abs() < 0.05, "{basic}");
}
