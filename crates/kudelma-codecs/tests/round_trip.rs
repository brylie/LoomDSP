//! What we write is read again, by us and by another reader, bit for bit.

use crate::support::mutate::Pieces;
use crate::support::signals::{Random, largest, noise, note, ramp, square};
use crate::support::{read, write};
use kudelma_codecs::flac::{Format, Header, Reader, WriteError, Writer};

/// Writes the channels, and reads them with our reader and with claxon. Gives
/// the stream.
fn check(name: &str, sample_rate: u32, bits: u8, channels: &[Vec<i32>]) -> Vec<u8> {
    let stream = write(sample_rate, bits, channels);
    let whole = read(&stream).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!((whole.sample_rate, whole.bits), (sample_rate, bits), "{name}");
    assert!(whole.channels == channels, "{name}: samples differ");
    let mut other = claxon::FlacReader::new(stream.as_slice()).unwrap_or_else(|error| panic!("{name}: {error}"));
    let info = other.streaminfo();
    assert_eq!(info.sample_rate, sample_rate, "{name}");
    assert_eq!(info.bits_per_sample, u32::from(bits), "{name}");
    assert_eq!(info.channels, channels.len() as u32, "{name}");
    assert_eq!(info.samples, Some(channels[0].len() as u64), "{name}");
    let samples: Result<Vec<i32>, _> = other.samples().collect();
    let samples = samples.unwrap_or_else(|error| panic!("{name}: {error}"));
    for (number, channel) in channels.iter().enumerate() {
        let own: Vec<i32> = samples.iter().skip(number).step_by(channels.len()).copied().collect();
        assert!(own == *channel, "{name}: claxon's samples differ");
    }
    stream
}

/// Every kind of signal, in mono and stereo, with 16 and 24 bits.
#[test]
fn every_signal_comes_back() {
    for bits in [16, 24] {
        let top = largest(bits) as i32;
        let signals = [
            ("silence", vec![0; 5000]),
            ("the highest sample", vec![top; 5000]),
            ("the lowest sample", vec![-top - 1; 5000]),
            ("a square", square(5000, bits, 100)),
            ("a square of one sample each", square(5000, bits, 2)),
            ("noise", noise(5000, bits, 1)),
            ("a note", note(9000, bits, 2, 1.0)),
            ("a ramp", ramp(5000, 3)),
            (
                "a parabola",
                (0..5000).map(|n: i32| (n - 2500) * (n - 2500) / 200).collect(),
            ),
            (
                "one click",
                (0..5000).map(|n| if n == 2222 { top } else { 0 }).collect(),
            ),
            (
                "wasted bits",
                noise(5000, bits - 5, 3).iter().map(|sample| sample * 32).collect(),
            ),
            (
                "bits wasted in one block only",
                noise(8192, bits, 4)
                    .iter()
                    .enumerate()
                    .map(|(n, sample)| if n < 4096 { sample & !7 } else { *sample })
                    .collect(),
            ),
        ];
        for (name, signal) in &signals {
            check(name, 48_000, bits, std::slice::from_ref(signal));
            for (other_name, other) in &signals {
                let frames = signal.len().min(other.len());
                let pair = [signal[..frames].to_vec(), other[..frames].to_vec()];
                check(&format!("{name} and {other_name}, {bits} bits"), 48_000, bits, &pair);
            }
        }
    }
}

/// How the first frame's channels are stored.
fn layout(stream: &[u8]) -> u8 {
    let start = stream.windows(2).position(|pair| pair == [0xff, 0xf8]).unwrap();
    stream[start + 3] >> 4
}

/// Each of the four ways to store two channels is used where it is best.
#[test]
fn every_stereo_layout_is_used() {
    let left = note(4096, 24, 1, 1.0);
    let add = |one: &[i32], other: &[i32]| -> Vec<i32> { one.iter().zip(other).map(|(a, b)| a + b).collect() };
    let with_noise = add(&left, &noise(4096, 17, 8));
    let mid = noise(4096, 20, 5);
    let half_side = noise(4096, 19, 6);
    let minus: Vec<i32> = half_side.iter().map(|sample| -sample).collect();
    let pairs = [
        (0b0001, left.clone(), noise(4096, 24, 7)),
        // One channel is the other with noise added, so the plain one and the
        // difference are the smallest pair.
        (0b1000, left.clone(), with_noise.clone()),
        (0b1001, with_noise, left),
        // Both are made of two noises, and each noise alone is smaller.
        (0b1010, add(&mid, &half_side), add(&mid, &minus)),
    ];
    for (expected, left, right) in pairs {
        let stream = check("layouts", 48_000, 24, &[left, right]);
        assert_eq!(layout(&stream), expected, "{expected:04b}");
    }
}

/// Lengths around the size of a block, and very short ones.
#[test]
fn every_length_comes_back() {
    for frames in (1..40).chain([191, 4095, 4096, 4097, 4098, 8191, 8192, 8193]) {
        let left = note(frames, 16, 1, 1.0);
        let right = noise(frames, 16, 2);
        check(&format!("{frames} frames"), 44_100, 16, std::slice::from_ref(&left));
        check(&format!("{frames} frames of stereo"), 44_100, 16, &[left, right]);
    }
}

/// Rates with a code of their own, rates that follow in kHz, Hz, and tens of
/// Hz, and one that only streaminfo can state. A wrong rate gives right samples
/// at the wrong pitch, so the rate of each frame is looked at too.
#[test]
fn every_rate_comes_back() {
    let rates: [(u32, u8, &[u8]); 24] = [
        (88_200, 0b0001, &[]),
        (176_400, 0b0010, &[]),
        (192_000, 0b0011, &[]),
        (8_000, 0b0100, &[]),
        (16_000, 0b0101, &[]),
        (22_050, 0b0110, &[]),
        (24_000, 0b0111, &[]),
        (32_000, 0b1000, &[]),
        (44_100, 0b1001, &[]),
        (48_000, 0b1010, &[]),
        (96_000, 0b1011, &[]),
        (1_000, 0b1100, &[1]),
        (11_000, 0b1100, &[11]),
        (255_000, 0b1100, &[255]),
        (1, 0b1101, &[0, 1]),
        (11_025, 0b1101, &[0x2b, 0x11]),
        (47_999, 0b1101, &[0xbb, 0x7f]),
        (65_535, 0b1101, &[0xff, 0xff]),
        (65_540, 0b1110, &[0x19, 0x9a]),
        (352_800, 0b1110, &[0x89, 0xd0]),
        (384_000, 0b1110, &[0x96, 0x00]),
        (655_350, 0b1110, &[0xff, 0xff]),
        (65_537, 0b0000, &[]),
        (655_349, 0b0000, &[]),
    ];
    for (rate, code, follows) in rates {
        for channels in [
            vec![note(4096, 16, 1, 1.0)],
            vec![note(4096, 16, 1, 1.0), noise(4096, 16, 2)],
        ] {
            let stream = check(&format!("{rate} Hz"), rate, 16, &channels);
            let start = stream.windows(2).position(|pair| pair == [0xff, 0xf8]).unwrap();
            assert_eq!(stream[start + 2], 0b1100 << 4 | code, "{rate} Hz");
            // After the sync code, the codes, and the frame number 0.
            assert_eq!(&stream[start + 5..start + 5 + follows.len()], follows, "{rate} Hz");
        }
    }
}

/// The highest rate that streaminfo can state. claxon takes none above 655,350,
/// so only our reader reads it.
#[test]
fn the_highest_rate_comes_back() {
    let channel = note(100, 16, 1, 1.0);
    let whole = read(&write(1_048_575, 16, std::slice::from_ref(&channel))).unwrap();
    assert_eq!((whole.sample_rate, whole.channels), (1_048_575, vec![channel]));
}

/// Frame numbers of two and three bytes.
#[test]
fn long_streams_come_back() {
    let frames = 4096 * 2100 + 7;
    let signal: Vec<i32> = (0..frames).map(|n| n / 4096).collect();
    check("a long stream", 48_000, 16, &[signal]);
}

/// Samples of random loudness, length, and rate. A test that fails says its
/// seed.
#[test]
fn random_streams_come_back() {
    for seed in 0..200 {
        let mut random = Random::new(seed);
        let bits = [16, 24][random.below(2)];
        let frames = 1 + random.below(9000);
        let channels: Vec<Vec<i32>> = (0..1 + random.below(2))
            .map(|_| {
                let loudness = 1 + random.below(usize::from(bits) - 1) as u8;
                let shift = random.below(usize::from(bits - loudness) + 1);
                let inner = random.next();
                noise(frames, loudness + 1, inner)
                    .iter()
                    .map(|sample| (sample << shift).clamp(-(1 << (bits - 1)), (1 << (bits - 1)) - 1))
                    .collect()
            })
            .collect();
        check(&format!("seed {seed}"), 48_000, bits, &channels);
    }
}

/// The bytes do not depend on how the samples are cut into pieces.
#[test]
fn pieces_give_the_same_bytes() {
    let channels = [note(10_000, 24, 1, 1.0), note(10_000, 24, 2, 1.001)];
    let whole = write(48_000, 24, &channels);
    for size in [1, 100, 4095, 4096, 4097, 9999] {
        let format = Format {
            sample_rate: 48_000,
            channels: 2,
            bits: 24,
        };
        let mut writer = Writer::new(format).unwrap();
        for (left, right) in channels[0].chunks(size).zip(channels[1].chunks(size)) {
            writer.write(&[left, right]).unwrap();
            writer.write(&[&[], &[]]).unwrap();
        }
        assert!(writer.finish().unwrap() == whole, "pieces of {size}");
    }
}

/// What the writer says about a stream, and its vendor text.
#[test]
fn the_stream_describes_itself() {
    let stream = write(96_000, 24, &[note(10_000, 24, 1, 1.0), noise(10_000, 24, 1)]);
    let header = Header::read(stream.as_slice()).unwrap();
    assert_eq!((header.sample_rate, header.channels, header.bits), (96_000, 2, 24));
    assert_eq!(header.frames, Some(10_000));
    assert!(header.md5.is_some());
    // One size of blocks, and the sizes of the frames.
    assert_eq!(stream[8..12], [0x10, 0x00, 0x10, 0x00]);
    let smallest = u32::from_be_bytes([0, stream[12], stream[13], stream[14]]);
    let largest = u32::from_be_bytes([0, stream[15], stream[16], stream[17]]);
    let lengths: Vec<u32> = Pieces::of(&stream)
        .frames
        .iter()
        .map(|frame| frame.len() as u32)
        .collect();
    assert_eq!(lengths.len(), 3);
    assert_eq!(lengths.iter().min(), Some(&smallest));
    assert_eq!(lengths.iter().max(), Some(&largest));
    assert!(smallest < largest);
    let vendor = stream.windows(7).position(|text| text == b"Kudelma").unwrap();
    assert_eq!(stream[vendor - 4..vendor], 7_u32.to_le_bytes());
    assert_eq!(stream[vendor + 7..vendor + 11], [0; 4]);
    assert!(Reader::new(stream.as_slice()).unwrap().tags().comments.is_empty());
}

/// Everything that the writer refuses, and that a refusal changes nothing.
#[test]
fn the_writer_refuses() {
    let good = Format {
        sample_rate: 48_000,
        channels: 2,
        bits: 16,
    };
    let start = |format| Writer::new(format).map(|_| ()).unwrap_err();
    for sample_rate in [0, 1_048_576, u32::MAX] {
        assert_eq!(start(Format { sample_rate, ..good }), WriteError::SampleRate);
    }
    for channels in [0, 3, 255] {
        assert_eq!(start(Format { channels, ..good }), WriteError::Channels);
    }
    for bits in [0, 8, 15, 17, 20, 25, 32] {
        assert_eq!(start(Format { bits, ..good }), WriteError::Bits);
    }
    let mut writer = Writer::new(good).unwrap();
    assert_eq!(writer.write(&[&[1]]), Err(WriteError::Channels));
    assert_eq!(writer.write(&[&[1], &[1], &[1]]), Err(WriteError::Channels));
    assert_eq!(writer.write(&[&[1, 2], &[1]]), Err(WriteError::Lengths));
    for sample in [32_768, -32_769, i32::MAX, i32::MIN] {
        assert_eq!(writer.write(&[&[0, 0], &[0, sample]]), Err(WriteError::SampleRange));
    }
    writer.write(&[&[32_767], &[-32_768]]).unwrap();
    let whole = read(&writer.finish().unwrap()).unwrap();
    assert_eq!(whole.channels, [[32_767], [-32_768]]);
    assert_eq!(Writer::new(good).unwrap().finish(), Err(WriteError::Empty));
    for error in [WriteError::Empty, WriteError::Bits, WriteError::TooLong] {
        assert!(!error.to_string().is_empty());
    }
}
