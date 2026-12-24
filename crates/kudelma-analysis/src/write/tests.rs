use super::*;
use crate::read_wav;
use std::io::Cursor;

/// An empty folder for one test.
fn folder() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("kudelma-analysis-write-")
        .tempdir()
        .unwrap()
}

/// What is written reads back bit for bit: the rate, each channel in order, and
/// samples past full scale or too small to be normal numbers.
#[test]
fn written_audio_reads_back_bit_for_bit() {
    let dir = folder();
    let path = dir.path().join("out.wav");
    let audio = Audio {
        sample_rate: 44_100,
        channels: vec![
            vec![0.1, -0.0, 4.5],
            vec![f32::MIN_POSITIVE / 2.0, -1.0, 1.0 / 3.0],
            vec![0.0, f32::MAX, f32::EPSILON],
        ],
    };
    write_wav(&path, &audio).unwrap();
    let read = read_wav(&path).unwrap();
    let bits = |audio: &Audio| -> Vec<Vec<u32>> {
        let bits = |channel: &Vec<f32>| channel.iter().map(|s| s.to_bits()).collect();
        audio.channels.iter().map(bits).collect()
    };
    assert_eq!(read.sample_rate, 44_100);
    assert_eq!(bits(&read), bits(&audio));
}

/// The file is 32-bit float, so nothing is rounded or cut at full scale.
#[test]
fn the_file_is_32_bit_float() {
    let mut out = Cursor::new(Vec::new());
    let mut file = WavFile::new(&mut out, 48_000, 2).unwrap();
    file.write([0.25, -0.25]).unwrap();
    file.finalize().unwrap();
    out.set_position(0);
    let spec = hound::WavReader::new(out).unwrap().spec();
    assert_eq!((spec.channels, spec.sample_rate), (2, 48_000));
    assert_eq!(
        (spec.bits_per_sample, spec.sample_format),
        (32, hound::SampleFormat::Float)
    );
}

/// A file written in pieces, with a flush between them, is the same bytes as one
/// written whole, and a flush leaves a file that can be read.
#[test]
fn pieces_and_flushes_write_the_same_file() {
    let dir = folder();
    let (whole, pieces) = (dir.path().join("whole.wav"), dir.path().join("pieces.wav"));
    let audio = Audio {
        sample_rate: 48_000,
        channels: vec![vec![0.1, 0.3, 0.5], vec![0.2, 0.4, 0.6]],
    };
    write_wav(&whole, &audio).unwrap();
    let mut file = WavFile::create(&pieces, 48_000, 2).unwrap();
    file.write([0.1]).unwrap();
    file.write([0.2, 0.3, 0.4]).unwrap();
    file.flush().unwrap();
    assert_eq!(read_wav(&pieces).unwrap().channels, [[0.1, 0.3], [0.2, 0.4]]);
    file.write([0.5, 0.6]).unwrap();
    file.finalize().unwrap();
    assert_eq!(std::fs::read(&whole).unwrap(), std::fs::read(&pieces).unwrap());
}

/// A file that ends inside a frame is refused, as is a path that cannot be
/// written.
#[test]
fn half_a_frame_and_a_missing_folder_are_errors() {
    let mut file = WavFile::new(Cursor::new(Vec::new()), 48_000, 2).unwrap();
    file.write([0.5]).unwrap();
    assert!(file.finalize().is_err());
    let dir = folder();
    let audio = Audio {
        sample_rate: 48_000,
        channels: vec![vec![0.0]],
    };
    assert!(write_wav(&dir.path().join("missing/out.wav"), &audio).is_err());
}

/// No channels and a rate of 0 are errors, not panics in the encoder. They leave
/// nothing in the file. A mono file with no samples is a valid file.
#[test]
fn no_channels_and_no_rate_are_errors() {
    for (sample_rate, channels) in [(48_000, 0), (0, 1), (0, 0)] {
        let mut out = Cursor::new(Vec::new());
        assert!(WavFile::new(&mut out, sample_rate, channels).is_err());
        assert!(out.into_inner().is_empty());
    }
    let dir = folder();
    let path = dir.path().join("out.wav");
    let none = Audio {
        sample_rate: 48_000,
        channels: Vec::new(),
    };
    // A file that is already there keeps its audio.
    let kept = Audio {
        sample_rate: 48_000,
        channels: vec![vec![0.5, -0.5]],
    };
    write_wav(&path, &kept).unwrap();
    assert!(write_wav(&path, &none).is_err());
    assert!(WavFile::create(&path, 0, 1).is_err());
    assert_eq!(read_wav(&path).unwrap(), kept);
    let empty = Audio {
        sample_rate: 48_000,
        channels: vec![Vec::new()],
    };
    write_wav(&path, &empty).unwrap();
    assert_eq!(read_wav(&path).unwrap().channels, [[0.0f32; 0]]);
}
