//! Tests of the review's file readers.

use super::*;
use std::f64::consts::TAU;

/// Writes a WAV file of whole numbers.
fn write_int(path: &Path, rate: u32, channels: u16, bits: u16, samples: &[i32]) {
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: bits,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for &sample in samples {
        writer.write_sample(sample).unwrap();
    }
    writer.finalize().unwrap();
}

/// An AIFF file in the audited format with one frame.
fn aiff(frame: [u8; 6]) -> Vec<u8> {
    let mut common = vec![0, 2, 0, 0, 0, 1, 0, 24];
    common.extend_from_slice(&[0x40, 0x0e, 0xac, 0x44, 0, 0, 0, 0, 0, 0]);
    let mut sound = vec![0; 8];
    sound.extend_from_slice(&frame);
    let mut data = b"AIFFCOMM".to_vec();
    data.extend_from_slice(&(common.len() as u32).to_be_bytes());
    data.extend_from_slice(&common);
    data.extend_from_slice(b"SSND");
    data.extend_from_slice(&(sound.len() as u32).to_be_bytes());
    data.extend_from_slice(&sound);
    let mut file = b"FORM".to_vec();
    file.extend_from_slice(&(data.len() as u32).to_be_bytes());
    file.extend_from_slice(&data);
    file
}

/// The hash is SHA-256: the standard's own example.
#[test]
fn the_digest_is_sha_256() {
    assert_eq!(
        digest_bytes(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

/// 24-bit samples keep their sign: the lowest is -1 and a quarter of the
/// range above zero is 0.5.
#[test]
fn the_audited_recordings_keep_their_sign() {
    let (rate, [left, right]) = read_iowa(&aiff([0x80, 0, 0, 0x40, 0, 0])).unwrap();
    assert_eq!(rate, 44_100);
    assert_eq!((left, right), (vec![-1.0], vec![0.5]));
}

/// Anything but the audited format is refused, not guessed at.
#[test]
fn another_recording_format_is_refused() {
    assert!(read_iowa(b"random data").is_err());
    assert!(read_iowa(b"FORM\0\0\0\0AIFF").is_err());
    let mut mono = aiff([0; 6]);
    mono[21] = 1;
    assert!(read_iowa(&mono).is_err());
    let mut short = aiff([0; 6]);
    short.truncate(short.len() - 2);
    assert!(read_iowa(&short).is_err());
}

/// A sine keeps its size and its frequency when the rate changes, and the
/// sound keeps its length in seconds.
#[test]
fn a_change_of_rate_keeps_the_tone() {
    let x: Vec<f64> = (0..44_100)
        .map(|i| (TAU * 1000.0 * f64::from(i) / 44_100.0).sin())
        .collect();
    let y = resample(&x, 44_100, 48_000);
    assert_eq!(y.len(), 48_000);
    for (i, v) in y.iter().enumerate().take(40_000).skip(4000) {
        let expected = (TAU * 1000.0 * i as f64 / 48_000.0).sin();
        assert!((v - expected).abs() < 0.003, "sample {i}: {v} against {expected}");
    }
    assert_eq!(resample(&x, 48_000, 48_000), x);
    assert!(resample(&[], 44_100, 48_000).is_empty());
}

/// A tone above half the new rate is removed when the rate falls.
#[test]
fn a_lower_rate_removes_what_it_cannot_hold() {
    let x: Vec<f64> = (0..96_000)
        .map(|i| (TAU * 30_000.0 * f64::from(i) / 96_000.0).sin())
        .collect();
    let y = resample(&x, 96_000, 48_000);
    assert_eq!(y.len(), 48_000);
    assert!(y[2000..46_000].iter().all(|v| v.abs() < 0.003));
}

/// A 16-bit stereo file is scaled to -1 to 1, and the right channel is kept
/// only when asked for.
#[test]
fn a_wav_file_is_read_with_what_it_held() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("two.wav");
    let samples: Vec<i32> = (0..960).flat_map(|_| [16_384, -32_768]).collect();
    write_int(&path, 48_000, 2, 16, &samples);
    let (sound, source) = read_audio(&path, false, true).unwrap();
    assert_eq!((sound.left[0], sound.right.as_ref().unwrap()[0]), (0.5, -1.0));
    assert_eq!(
        (source.channels, source.frames, source.sample_rate, source.peak),
        (2, 960, 48_000, 1.0)
    );
    assert_eq!(source.filename, "two.wav");
    assert_eq!(source.sha256, digest(&path).unwrap());
    let (left_only, _) = read_audio(&path, false, false).unwrap();
    assert_eq!(left_only.count(), 1);
}

/// 8-bit files, which hold no sign, are centred on zero.
#[test]
fn an_8_bit_file_is_centred() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("eight.wav");
    write_int(&path, 48_000, 1, 8, &[64, -128, 0]);
    let (sound, _) = read_audio(&path, false, false).unwrap();
    assert_eq!(sound.left, vec![0.5, -1.0, 0.0]);
}

/// A file at another rate comes back at 48 kHz, and says its own rate.
#[test]
fn a_file_at_another_rate_is_brought_to_48_khz() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("slow.wav");
    write_int(&path, 8000, 1, 16, &vec![1000; 800]);
    let (sound, source) = read_audio(&path, false, false).unwrap();
    assert_eq!((sound.left.len(), source.sample_rate, source.frames), (4800, 8000, 800));
}

/// A file over 60 seconds, with three channels, at a rate out of range, or
/// with no samples is refused.
#[test]
fn a_file_outside_the_limits_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("bad.wav");
    write_int(&path, 8000, 1, 8, &vec![0; 8000 * 60 + 1]);
    assert!(read_audio(&path, false, false).unwrap_err().0.contains("60 seconds"));
    write_int(&path, 48_000, 3, 16, &[0; 300]);
    assert!(read_audio(&path, false, false).is_err());
    write_int(&path, 4000, 1, 16, &[0; 300]);
    assert!(read_audio(&path, false, false).is_err());
    write_int(&path, 48_000, 1, 16, &[]);
    assert!(read_audio(&path, false, false).is_err());
    assert!(read_audio(&folder.path().join("none.wav"), false, false).is_err());
}

/// A sample that is not a number stops the read.
#[test]
fn a_sample_that_is_not_a_number_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("nan.wav");
    let audio = crate::Audio {
        sample_rate: 48_000,
        channels: vec![vec![0.0, f32::NAN]],
    };
    crate::write_wav(&path, &audio).unwrap();
    assert!(read_audio(&path, false, false).unwrap_err().0.contains("non-finite"));
}

/// A written float file reads back as the same samples, and its hash is the
/// hash of the samples' own bytes plus the header.
#[test]
fn a_float_file_reads_back_the_same() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("float.wav");
    write_float(&path, &[0.25, -0.5]).unwrap();
    let (sound, _) = read_audio(&path, false, false).unwrap();
    assert_eq!(sound.left, vec![0.25, -0.5]);
    assert_eq!(
        digest_samples(&[0.25, -0.5]),
        digest_bytes(&[0, 0, 0x80, 0x3e, 0, 0, 0, 0xbf])
    );
}

/// The change of rate gives the values of SciPy's `resample_poly`, to
/// 1e-12, up and down. The reference was worked once with SciPy 1.18.1, as
/// `resample_poly(x, 160, 147)` and `resample_poly(x, 1, 2)`, on the 441
/// samples `x[i] = ((7919 i) mod 1009) / 1009 - 0.5`, which are the same
/// numbers in any language. A slip in the filter's values or in its place
/// in time moves every one of them.
#[test]
fn a_change_of_rate_gives_the_reference_values() {
    let x: Vec<f64> = (0..441_u32)
        .map(|i| f64::from((i * 7919) % 1009) / 1009.0 - 0.5)
        .collect();
    let up: [(usize, f64); 7] = [
        (0, -0.500_337_557_481_957_9),
        (1, 0.293_128_465_941_498_4),
        (7, -0.074_846_000_968_314_95),
        (100, -0.510_845_034_457_521_6),
        (240, 0.135_191_457_571_284_12),
        (478, -0.124_016_566_393_312_72),
        (479, -0.206_502_306_825_193_16),
    ];
    let down: [(usize, f64); 7] = [
        (0, -0.173_288_644_382_348_98),
        (1, 0.272_598_544_438_937_16),
        (7, 0.099_079_747_590_708_78),
        (100, 0.263_331_591_674_128_95),
        (110, 0.216_635_969_278_112_02),
        (219, 0.139_032_489_783_692_98),
        (220, -0.179_370_401_673_131_1),
    ];
    for (from, length, wanted) in [(44_100, 480, up), (96_000, 221, down)] {
        let y = resample(&x, from, 48_000);
        assert_eq!(y.len(), length);
        for (at, value) in wanted {
            assert!(
                (y[at] - value).abs() < 1e-12,
                "{from} Hz, sample {at}: {} against {value}",
                y[at]
            );
        }
    }
}
