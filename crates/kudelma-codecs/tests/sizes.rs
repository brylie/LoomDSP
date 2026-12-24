//! How small the streams are, beside the `flac` tool, and that they are the same
//! on every system. CI runs this on Linux, macOS, and Windows.

use crate::support::signals::{Random, largest, noise, note, square};
use crate::support::write;

/// A sound with a name, its bits, and its channels.
type Sound = (&'static str, u8, Vec<Vec<i32>>);

/// Two seconds of each sound that is compared, at 48 kHz.
fn sounds() -> Vec<Sound> {
    let frames = 96_000;
    // A soft noise floor alone: what a room sounds like.
    let room = |seed| {
        let mut random = Random::new(seed);
        let mut last = 0;
        (0..frames).map(move |_| {
            last = (last * 7 + random.around(largest(24) / 1000)) / 8;
            last as i32
        })
    };
    // A saw that falls slowly, filtered a little.
    let saw = |bits: u8, period: usize| -> Vec<i32> {
        let top = largest(bits);
        let mut low = 0;
        (0..frames)
            .map(|frame| {
                let phase = (frame % period) as i64 * 2 * top / period as i64 - top;
                low += (phase / 2 - low) / 4;
                low as i32
            })
            .collect()
    };
    vec![
        ("a note, 16 bits, mono", 16, vec![note(frames, 16, 1, 1.0)]),
        ("a note, 24 bits, mono", 24, vec![note(frames, 24, 1, 1.0)]),
        (
            "a note, 16 bits, stereo",
            16,
            vec![note(frames, 16, 1, 1.0), note(frames, 16, 2, 1.002)],
        ),
        (
            "a note, 24 bits, stereo",
            24,
            vec![note(frames, 24, 1, 1.0), note(frames, 24, 2, 1.002)],
        ),
        (
            "one note on both sides, 24 bits",
            24,
            vec![note(frames, 24, 1, 1.0), note(frames, 24, 2, 1.0)],
        ),
        ("a saw, 16 bits, mono", 16, vec![saw(16, 109)]),
        ("a saw, 24 bits, stereo", 24, vec![saw(24, 109), saw(24, 110)]),
        (
            "a room, 24 bits, stereo",
            24,
            vec![room(1).collect(), room(2).collect()],
        ),
        ("a square, 16 bits, mono", 16, vec![square(frames, 16, 100)]),
        ("noise, 24 bits, mono", 24, vec![noise(frames, 24, 1)]),
    ]
}

/// Writes a WAV file, for the `flac` tool.
fn wav(bits: u8, channels: &[Vec<i32>]) -> Vec<u8> {
    let width = u32::from(bits) / 8;
    let frame = width * channels.len() as u32;
    let data = frame * channels[0].len() as u32;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend((channels.len() as u16).to_le_bytes());
    bytes.extend(48_000_u32.to_le_bytes());
    bytes.extend((48_000 * frame).to_le_bytes());
    bytes.extend((frame as u16).to_le_bytes());
    bytes.extend(u16::from(bits).to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    for n in 0..channels[0].len() {
        for channel in channels {
            bytes.extend(&channel[n].to_le_bytes()[..width as usize]);
        }
    }
    bytes
}

/// What the `flac` tool 1.5.0 makes of each sound at level 5, in bytes, and a
/// checksum of our stream. The tool's own test (`flac -t`) passed on each of
/// these ten streams.
const EXPECTED: [(usize, u64); 10] = [
    (84978, 0x89f2_0b0e_18b7_133a),
    (181035, 0x02da_7b9b_9305_aa45),
    (168970, 0x119b_c98c_7c82_17df),
    (361065, 0x2fa2_3854_df9c_dace),
    (354548, 0x803c_39fc_0c3c_e189),
    (120885, 0x93c0_d81c_3af9_9385),
    (432733, 0x7c6a_8aed_ec3e_3996),
    (274354, 0xfd3d_25ce_79c2_d6fa),
    (159470, 0xa98d_2829_d83f_7568),
    (288304, 0xa3d7_f620_c03d_edd1),
];

/// A checksum of bytes (FNV-1a, 64 bits).
fn checksum(bytes: &[u8]) -> u64 {
    let step = |hash: u64, byte: &u8| (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, step)
}

/// Each stream is at most 5% larger than the tool's. The tool writes a vendor
/// text of 32 bytes, and ours has 7.
#[test]
fn streams_are_as_small_as_level_5() {
    for ((name, bits, channels), (size, _)) in sounds().into_iter().zip(EXPECTED) {
        let own = write(48_000, bits, &channels).len();
        assert!(own * 100 <= size * 105, "{name}: {own} bytes, and {size} from the tool");
    }
}

/// The bytes are the same on every system. A change to how the writer chooses
/// changes these numbers: run `write_the_sounds` and the tool's test on each
/// stream, then write the new numbers here.
#[test]
fn streams_are_the_same_everywhere() {
    for ((name, bits, channels), (_, expected)) in sounds().into_iter().zip(EXPECTED) {
        let own = checksum(&write(48_000, bits, &channels));
        assert_eq!(own, expected, "{name}: {own:#018x}");
    }
}

/// Writes the sounds and their streams to the folder in `KUDELMA_CODECS_SIZES`,
/// for the numbers below: run `flac -5 --no-padding --no-seektable` on each WAV
/// file.
#[test]
#[ignore = "writes files for the numbers of the size test"]
#[expect(clippy::disallowed_methods, reason = "writing files is its job")]
fn write_the_sounds() {
    let folder = std::path::PathBuf::from(std::env::var_os("KUDELMA_CODECS_SIZES").unwrap());
    for (number, (name, bits, channels)) in sounds().into_iter().enumerate() {
        let stream = write(48_000, bits, &channels);
        println!("{number} {name}: {}, {:#018x}", stream.len(), checksum(&stream));
        std::fs::write(folder.join(format!("{number}.wav")), wav(bits, &channels)).unwrap();
        std::fs::write(folder.join(format!("{number}.flac")), stream).unwrap();
    }
}
