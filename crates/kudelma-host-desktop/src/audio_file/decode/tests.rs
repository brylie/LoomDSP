use super::*;
use kudelma_codecs::flac::{Format, Writer};
use std::io::Cursor;

/// A WAV file of one kind (1 for whole numbers, 3 for floats).
fn wav(kind: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    let frame = channels * bits / 8;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((data.len() as u32 + 36).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(kind.to_le_bytes());
    bytes.extend(channels.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * u32::from(frame)).to_le_bytes());
    bytes.extend(frame.to_le_bytes());
    bytes.extend(bits.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend(data);
    bytes
}

/// The bytes of a 32-bit float file's audio.
fn floats(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// A FLAC file.
fn flac(sample_rate: u32, bits: u8, channels: &[&[i32]]) -> Vec<u8> {
    let format = Format {
        sample_rate,
        channels: channels.len() as u8,
        bits,
    };
    let mut writer = Writer::new(format).unwrap();
    writer.write(channels).unwrap();
    writer.finish().unwrap()
}

/// A FLAC file whose header does not say how many frames it has: the 36 bits
/// of the count are 0.
fn without_length(mut file: Vec<u8>) -> Vec<u8> {
    file[21] &= 0xf0;
    file[22..26].fill(0);
    file
}

/// One of the test files of `kudelma-codecs`, which the `flac` tool wrote.
fn foreign(name: &str) -> Vec<u8> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../kudelma-codecs/tests/files/");
    std::fs::read(format!("{folder}{name}")).unwrap()
}

/// Opens a file the player picked.
fn open(file: &[u8]) -> Result<Reader<Cursor<&[u8]>>, LoadError> {
    Reader::open(Cursor::new(file), Formats::All)
}

/// All frames of a file the player picked, in up to two channels.
fn read(file: &[u8]) -> (Samples, Cleaned) {
    let mut reader = open(file).unwrap();
    let frames = reader.facts().frames.unwrap() as usize;
    let audio = decode(&mut reader, frames, 2, None, &|| false).unwrap();
    reader.finish().unwrap();
    audio
}

/// Why a file the player picked is refused.
fn refused(file: &[u8]) -> LoadError {
    open(file).map(|_| ()).unwrap_err()
}

/// Each kind reads its lowest, middle, and highest value at the right level.
#[test]
fn every_kind_is_read_at_its_level() {
    let mono = |file: &[u8]| read(file).0.channel(0).to_vec();
    let of = |bits: u16, data: &[u8]| mono(&wav(1, 1, 48_000, bits, data));
    assert_eq!(of(8, &[0, 128, 255]), [-1.0, 0.0, 127.0 / 128.0]);
    assert_eq!(of(16, &[0, 0x80, 0, 0, 0, 0x40]), [-1.0, 0.0, 0.5]);
    assert_eq!(of(24, &[0, 0, 0x80, 0, 0, 0, 0, 0, 0x40]), [-1.0, 0.0, 0.5]);
    assert_eq!(of(32, &[0, 0, 0, 0x80, 0, 0, 0, 0x40]), [-1.0, 0.5]);
    assert_eq!(mono(&wav(3, 1, 48_000, 32, &floats(&[-1.5, 0.25]))), [-1.5, 0.25]);
    assert_eq!(mono(&flac(48_000, 16, &[&[-32_768, 0, 16_384]])), [-1.0, 0.0, 0.5]);
    assert_eq!(mono(&flac(48_000, 24, &[&[-8_388_608, 1]])), [-1.0, 1.0 / 8_388_608.0]);
}

/// The name says nothing: a file is what its first bytes say. A file a patch
/// names must be FLAC that says how long it is.
#[test]
fn the_first_bytes_say_what_a_file_is() {
    let in_patch = |file: &[u8]| Reader::open(Cursor::new(file), Formats::InPatch).map(|reader| reader.facts());
    let flac = flac(96_000, 24, &[&[1, 2, 3]]);
    let facts = Facts {
        channels: 1,
        sample_rate: 96_000,
        bits: 24,
        is_float: false,
        frames: Some(3),
        is_claim: true,
    };
    assert_eq!(in_patch(&flac), Ok(facts));
    assert_eq!(open(&flac).unwrap().facts(), facts);
    assert_eq!(in_patch(&wav(1, 1, 48_000, 16, &[0; 8])), Err(LoadError::NotAudio));
    let endless = without_length(flac);
    assert_eq!(in_patch(&endless), Err(LoadError::NoLength));
    assert_eq!(open(&endless).unwrap().facts().frames, None);
}

/// A file that is refused says why, as a player reads it: a limit is not called
/// damage.
#[test]
fn a_refused_file_says_why() {
    let data = [0; 24];
    let pcm = |channels, rate| wav(1, channels, rate, 16, &data);
    assert_eq!(refused(&pcm(6, 48_000)), LoadError::Channels(6));
    assert_eq!(refused(&pcm(0, 48_000)), LoadError::Channels(0));
    for rate in [0, 7_999, 384_001] {
        assert_eq!(refused(&pcm(1, rate)), LoadError::Rate);
    }
    for rate in [8_000, 384_000] {
        assert!(open(&pcm(1, rate)).is_ok());
        assert!(open(&flac(rate, 16, &[&[0]])).is_ok());
    }
    assert_eq!(
        refused(&wav(85, 1, 48_000, 16, &data)),
        LoadError::NotAudio,
        "MP3 in WAV"
    );
    assert_eq!(
        refused(&wav(3, 1, 48_000, 64, &data)),
        LoadError::NotAudio,
        "64-bit float"
    );
    assert_eq!(refused(&wav(1, 1, 48_000, 16, &[])), LoadError::Empty);
    for strange in [&b"not audio"[..], b"RIF", b""] {
        assert_eq!(refused(strange), LoadError::NotAudio);
    }
    let mut cut = pcm(1, 48_000);
    cut.pop();
    assert_eq!(refused(&cut), LoadError::Incomplete);
    let mut cut = pcm(1, 48_000);
    cut[40..44].fill(0xff);
    assert_eq!(refused(&cut), LoadError::Incomplete, "a length of 0xFFFFFFFF");

    assert_eq!(refused(&flac(7_999, 16, &[&[0]])), LoadError::Rate);
    assert_eq!(refused(&flac(384_001, 16, &[&[0]])), LoadError::Rate);
    let good = flac(48_000, 16, &[&[0; 9]]);
    let mut surround = good.clone();
    surround[20] |= 0b1010;
    assert_eq!(refused(&surround), LoadError::ManyChannels);
    let mut damaged = good.clone();
    damaged[4] |= 1;
    assert_eq!(refused(&damaged), LoadError::Damaged);
    assert_eq!(refused(&good[..20]), LoadError::Incomplete);
}

/// A FLAC file is kept only when all of it is right: the checksum over every
/// sample is at its end.
#[test]
fn a_damaged_flac_is_refused_at_its_end() {
    let good = flac(48_000, 16, &[&[7; 9_000]]);
    let mut wrong = good.clone();
    wrong[30] ^= 1;
    let all = |file: &[u8]| {
        let mut reader = open(file)?;
        decode(&mut reader, 9_000, 1, None, &|| false)?;
        reader.finish()
    };
    assert_eq!(all(&good), Ok(()));
    assert_eq!(all(&wrong), Err(LoadError::Damaged), "the checksum");
    assert_eq!(all(&good[..good.len() - 1]), Err(LoadError::Incomplete));
    let longer = [&good[..], &[0]].concat();
    assert!(all(&longer).is_err());
}

/// A FLAC file that states one frame fewer than it holds is refused as damaged
/// when the block that passes its count is read, so no more frames than it
/// states are ever kept (module-data.md, Sizes and opening).
#[test]
fn a_count_one_too_low_is_refused() {
    let mut file = flac(48_000, 16, &[&[7; 4_096]]);
    let stated = 4_095_u64.to_be_bytes();
    file[21] = (file[21] & 0xf0) | (stated[3] & 0x0f);
    file[22..26].copy_from_slice(&stated[4..]);
    let mut reader = open(&file).unwrap();
    assert_eq!(reader.facts().frames, Some(4_095));
    let read = decode(&mut reader, 4_095, 1, None, &|| false).map(|(audio, _)| audio.frames());
    assert_eq!(read, Err(LoadError::Damaged));
}

/// Reading stops where the caller says, and gives up when asked, also before
/// the audio starts.
#[test]
fn reading_is_bounded_and_can_stop() {
    let silence = vec![0; 100_000];
    for file in [wav(1, 1, 48_000, 8, &[128; 100_000]), flac(48_000, 16, &[&silence])] {
        let read = |frames, stop: &dyn Fn() -> bool| {
            let mut reader = open(&file).unwrap();
            decode(&mut reader, frames, 1, None, stop).map(|(audio, _)| audio.frames())
        };
        assert_eq!(read(10, &|| false), Ok(10));
        assert_eq!(read(50_001, &|| false), Ok(50_001));
        assert_eq!(read(100_000, &|| true).unwrap_err(), LoadError::Stopped);
        let count = |most, stop: &dyn Fn() -> bool| open(&file).unwrap().count(most, stop);
        assert_eq!(count(u64::MAX, &|| false), Ok(100_000));
        assert_eq!(count(70, &|| false), Ok(70));
        assert_eq!(count(70, &|| true), Err(LoadError::Stopped));
        let source = Stoppable {
            source: Cursor::new(&file),
            stop: &|| true,
        };
        assert_eq!(
            Reader::open(source, Formats::All).map(|_| ()).unwrap_err(),
            LoadError::Stopped
        );
    }
}

/// Stereo for a mono slot is averaged as it is read, each side made safe first.
/// What the average of 24 bits has between two steps is rounded at scale 1.
#[test]
fn stereo_is_averaged_as_it_is_read() {
    let mono = |file: &[u8]| {
        let mut reader = open(file).unwrap();
        let frames = reader.facts().frames.unwrap() as usize;
        decode(&mut reader, frames, 1, None, &|| false).unwrap()
    };
    let data = floats(&[0.5, 0.25, f32::NAN, 0.5, 4_000.0, 0.0]);
    let (audio, cleaned) = mono(&wav(3, 2, 48_000, 32, &data));
    assert_eq!((audio.channels(), audio.channel(0)), (1, &[0.375, 0.25, 500.0][..]));
    assert_eq!((cleaned.silenced, cleaned.limited), (1, 1));
    let (audio, _) = mono(&flac(48_000, 24, &[&[100, 3], &[200, 4]]));
    assert_eq!(audio.scale(), Scale::ONE);
    assert_eq!(audio.channel(0), [Scale::ONE.from_steps(150), Scale::ONE.from_steps(4)]);
    let (audio, _) = mono(&wav(1, 2, 48_000, 32, &[0, 0, 0, 0x40, 0, 0, 0, 0x20]));
    assert_eq!(audio.channel(0), [0.375]);
}

/// A file of up to 24 bits is kept bit for bit at scale 1. One with more is
/// rounded to 24 bits of its own peak, and the error is at most half a step.
#[test]
fn more_than_24_bits_are_rounded() {
    let quiet = [0.1, -0.03, 1.0 / 3.0 * 0.1];
    let (audio, _) = read(&wav(3, 1, 48_000, 32, &floats(&quiet)));
    assert_eq!(audio.scale().value(), 0.125);
    for (&kept, was) in audio.channel(0).iter().zip(quiet) {
        assert!((f64::from(kept) - f64::from(was)).abs() <= 0.125 / 16_777_216.0);
    }
    for (file, stereo) in [("mono-32.flac", false), ("stereo-32.flac", true)] {
        let file = foreign(file);
        let mut reader = open(&file).unwrap();
        assert!(reader.facts().is_wide());
        let Reader::Flac(flac) = &mut reader else {
            panic!("{file:?}")
        };
        let mut exact = Vec::new();
        while let Some(block) = flac.next_block().unwrap() {
            let left = block.channel(0).unwrap().iter();
            exact.extend(left.map(|&sample| f64::from(sample) / 2_147_483_648.0));
        }
        let (audio, _) = read(&file);
        assert_eq!(audio.channels(), 1 + usize::from(stereo));
        let half = f64::from(audio.scale().value()) / 16_777_216.0;
        for (&kept, was) in audio.channel(0).iter().zip(exact) {
            // Full scale itself is no step.
            assert!((f64::from(kept) - was).abs() <= half || was >= f64::from(audio.scale().value()) - half);
        }
    }
    for bits in [16, 24] {
        let mut reader = open(&flac(48_000, bits, &[&[1, -1]])).map(|r| r.facts()).unwrap();
        assert!(!reader.is_wide());
        reader.bits = 25;
        assert!(reader.is_wide());
    }
}

/// A file a patch names plays at the scale the patch states.
#[test]
fn a_named_file_has_the_scale_of_its_patch() {
    let file = flac(48_000, 24, &[&[8_388_607, -8_388_608, 1]]);
    for scale in Scale::all() {
        let mut reader = Reader::open(Cursor::new(&file), Formats::InPatch).unwrap();
        let (audio, cleaned) = decode(&mut reader, 3, 1, Some(scale), &|| false).unwrap();
        assert_eq!(audio.scale(), scale);
        let limit = |x: f32| x.clamp(-1_000.0, 1_000.0);
        let expected = [8_388_607, -8_388_608, 1].map(|n| limit(scale.from_steps(n)));
        assert_eq!(audio.channel(0), expected);
        assert_eq!(cleaned.limited, if scale == Scale::MOST { 2 } else { 0 });
    }
}

/// A FLAC file of 32 bits that a patch names is rounded once, at the scale the
/// patch states.
#[test]
fn a_named_file_of_32_bits_is_rounded_once() {
    let file = foreign("mono-32.flac");
    let mut reader = Reader::open(Cursor::new(&file), Formats::InPatch).unwrap();
    let facts = reader.facts();
    assert_eq!(facts.bits, 32);
    let frames = facts.frames.unwrap() as usize;
    let scale = Scale::from_value(0.25).unwrap();
    let (audio, _) = decode(&mut reader, frames, 1, Some(scale), &|| false).unwrap();
    assert_eq!(audio.scale(), scale);
    let mut reader = kudelma_codecs::flac::Reader::new(Cursor::new(&file)).unwrap();
    let mut samples: Vec<i32> = Vec::new();
    while let Some(block) = reader.next_block().unwrap() {
        samples.extend_from_slice(block.channel(0).unwrap());
    }
    let nearest = |&n: &i32| scale.from_steps(((i64::from(n) + 128) >> 8).min(8_388_607) as i32);
    let off = audio.channel(0).iter().zip(samples.iter().map(nearest));
    for (index, (got, expected)) in off.enumerate() {
        // Halves go away from 0 in one way and up in the other.
        let is_half = samples[index] & 0xff == 128;
        assert!(*got == expected || is_half, "sample {index}");
    }
}
