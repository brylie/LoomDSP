//! Reads the sounds of a review: WAV files, and the one audited AIFF format.
//! Every sound comes back at 48 kHz, with what the file itself held.

use super::Fault;
use super::signals::RATE;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// The longest sound a review reads, in seconds.
pub const MAX_SECONDS: usize = 60;

/// The largest file a review reads, in bytes: 128 MiB.
pub const MAX_BYTES: u64 = 128 * 1024 * 1024;

/// Half the length of the low-pass filter of a change of rate, in periods of
/// the slower of the two rates.
const HALF_PERIODS: usize = 10;

/// The shape of the Kaiser window of that filter. 5 gives about 50 dB below
/// the pass band.
const KAISER_BETA: f64 = 5.0;

/// The SHA-256 hash of `bytes`, as 64 hexadecimal digits.
#[must_use]
pub fn digest_bytes(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The SHA-256 hash of the file at `path`.
///
/// # Errors
///
/// When the file cannot be read.
pub fn digest(path: &Path) -> Result<String, Fault> {
    Ok(digest_bytes(&read_bytes(path)?))
}

/// The bytes of the file at `path`, with its name in the error.
fn read_bytes(path: &Path) -> Result<Vec<u8>, Fault> {
    std::fs::read(path).map_err(|e| Fault::new(format!("{}: {e}", path.display())))
}

/// The SHA-256 hash of `x` as 32-bit floats, the bytes a WAV file would hold.
#[must_use]
pub fn digest_samples(x: &[f64]) -> String {
    let bytes: Vec<u8> = x.iter().flat_map(|&v| (v as f32).to_le_bytes()).collect();
    digest_bytes(&bytes)
}

/// What a file held before it was brought to 48 kHz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// The file's name, with no folder.
    pub filename: String,
    /// The SHA-256 hash of the file.
    pub sha256: String,
    /// Its sample rate, in hertz.
    pub sample_rate: u32,
    /// Its channels, 1 or 2.
    pub channels: usize,
    /// Its length, in frames at its own rate.
    pub frames: usize,
    /// Its largest sample, on any channel.
    pub peak: f64,
}

/// A sound at 48 kHz, on one channel or two.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    /// The left channel, or the only one. Measurements read this one.
    pub left: Vec<f64>,
    /// The right channel of a stereo sound.
    pub right: Option<Vec<f64>>,
}

impl Sound {
    /// A sound of one channel.
    #[must_use]
    pub fn mono(left: Vec<f64>) -> Self {
        Self { left, right: None }
    }

    /// The channels, left first.
    pub fn channels(&self) -> impl Iterator<Item = &[f64]> {
        std::iter::once(self.left.as_slice()).chain(self.right.as_deref())
    }

    /// How many channels: 1 or 2.
    #[must_use]
    pub fn count(&self) -> usize {
        1 + usize::from(self.right.is_some())
    }
}

/// Reads the one audited recording format: AIFF, 44.1 kHz, stereo, 24 bits.
/// Gives the rate and the two channels.
///
/// # Errors
///
/// When the bytes are any other format, or are cut short.
pub fn read_iowa(data: &[u8]) -> Result<(u32, [Vec<f64>; 2]), Fault> {
    let bad = || Fault::new("unexpected Iowa recording format");
    if data.get(..4) != Some(b"FORM") || data.get(8..12) != Some(b"AIFF") {
        return Err(Fault::new("expected AIFF"));
    }
    let (mut common, mut sound) = (None, None);
    let mut at = 12;
    while at + 8 <= data.len() {
        let size = u32::from_be_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]) as usize;
        let body = data.get(at + 8..(at + 8 + size).min(data.len())).unwrap_or(&[]);
        match &data[at..at + 4] {
            b"COMM" => common = Some(body),
            b"SSND" => sound = Some(body),
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    let (common, sound) = (common.ok_or_else(bad)?, sound.ok_or_else(bad)?);
    // Channels, frames, bits, then the rate as an 80-bit float: 44,100.
    if common.len() != 18 || common[..2] != [0, 2] || common[6..8] != [0, 24] {
        return Err(bad());
    }
    if common[8..] != [0x40, 0x0e, 0xac, 0x44, 0, 0, 0, 0, 0, 0] {
        return Err(bad());
    }
    let frames = u32::from_be_bytes([common[2], common[3], common[4], common[5]]) as usize;
    let offset = u32::from_be_bytes(sound.get(..4).ok_or_else(bad)?.try_into().map_err(|_| bad())?) as usize;
    let raw = sound.get(8 + offset..8 + offset + frames * 6).ok_or_else(bad)?;
    let mut channels = [Vec::with_capacity(frames), Vec::with_capacity(frames)];
    for frame in raw.as_chunks::<6>().0 {
        for (channel, b) in channels.iter_mut().zip(frame.as_chunks::<3>().0) {
            let value = i32::from_be_bytes([b[0], b[1], b[2], 0]);
            channel.push(f64::from(value) / 2_147_483_648.0);
        }
    }
    Ok((44_100, channels))
}

/// The error for a file outside the limits of length, rate, or channels.
fn outside(path: &Path) -> Fault {
    let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    Fault::new(format!("{name} must be mono or stereo, 8–192 kHz, up to 60 seconds"))
}

/// The channels of a WAV file, each sample scaled to -1 to 1, and its rate.
fn read_wav(path: &Path, bytes: &[u8]) -> Result<(u32, Vec<Vec<f64>>), Fault> {
    let named = |e: hound::Error| Fault::new(format!("{}: {e}", path.display()));
    let mut reader = hound::WavReader::new(std::io::Cursor::new(bytes)).map_err(named)?;
    let spec = reader.spec();
    // Refuse a file outside the limits from its header, before any sample
    // is read: a long file of small samples would grow many times in memory.
    if !(8000..=192_000).contains(&spec.sample_rate)
        || spec.channels > 2
        || reader.duration() as usize > MAX_SECONDS * spec.sample_rate as usize
    {
        return Err(outside(path));
    }
    let samples: Vec<f64> = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, 32) => reader
            .samples::<f32>()
            .map(|s| s.map(f64::from))
            .collect::<Result<_, _>>()
            .map_err(named)?,
        (hound::SampleFormat::Int, bits @ (8 | 16 | 24 | 32)) => {
            let scale = 1.0 / (1_i64 << (bits - 1)) as f64;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| f64::from(v) * scale))
                .collect::<Result<_, _>>()
                .map_err(named)?
        }
        (_, bits) => {
            return Err(Fault::new(format!(
                "{}: {bits}-bit samples of this kind are not read. Use 8, 16, 24 or 32-bit whole numbers, or 32-bit floats",
                path.display()
            )));
        }
    };
    let count = usize::from(spec.channels.max(1));
    let mut channels = vec![Vec::with_capacity(samples.len() / count); count];
    for frame in samples.chunks_exact(count) {
        for (channel, &sample) in channels.iter_mut().zip(frame) {
            channel.push(sample);
        }
    }
    Ok((spec.sample_rate, channels))
}

/// Reads a sound and brings it to 48 kHz.
///
/// `iowa` reads the audited AIFF format in place of WAV. `stereo` keeps the
/// right channel of a stereo file; without it only the left is kept.
///
/// # Errors
///
/// When the file is over 128 MiB, is not mono or stereo, is outside 8 to
/// 192 kHz, is empty or over 60 seconds, or holds a sample that is not a
/// number.
pub fn read_audio(path: &Path, iowa: bool, stereo: bool) -> Result<(Sound, Source), Fault> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let size = std::fs::metadata(path)
        .map_err(|e| Fault::new(format!("{}: {e}", path.display())))?
        .len();
    if size > MAX_BYTES {
        return Err(Fault::new(format!("{name} exceeds 128 MiB")));
    }
    let bytes = read_bytes(path)?;
    let (rate, channels) = if iowa {
        let (rate, channels) = read_iowa(&bytes)?;
        (rate, channels.to_vec())
    } else {
        read_wav(path, &bytes)?
    };
    let frames = channels.first().map_or(0, Vec::len);
    if !(8000..=192_000).contains(&rate) || !(1..=MAX_SECONDS * rate as usize).contains(&frames) || channels.len() > 2 {
        return Err(outside(path));
    }
    if channels.iter().flatten().any(|v| !v.is_finite()) {
        return Err(Fault::new(format!("non-finite sample in {name}")));
    }
    let source = Source {
        filename: name,
        sha256: digest_bytes(&bytes),
        sample_rate: rate,
        channels: channels.len(),
        frames,
        peak: channels.iter().flatten().fold(0.0, |m, v| m.max(v.abs())),
    };
    let mut channels = channels.into_iter().map(|x| resample(&x, rate as usize, RATE));
    let left = channels.next().unwrap_or_default();
    let right = channels.next().filter(|_| stereo);
    Ok((Sound { left, right }, source))
}

/// The modified Bessel function of the first kind and order zero, by its
/// power series.
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..60 {
        term *= (x / 2.0 / f64::from(k)).powi(2);
        sum += term;
        if term < 1e-17 * sum {
            break;
        }
    }
    sum
}

/// `x` at the rate `to`, when it was sampled at the rate `from`.
///
/// The sound is thought of at the lowest rate both divide, low-passed at half
/// the slower rate by a windowed sinc, and read at the new rate. Only the
/// filter values that meet a real sample are worked, so the cost is the
/// output's length times about twenty periods.
#[must_use]
pub fn resample(x: &[f64], from: usize, to: usize) -> Vec<f64> {
    if from == to || x.is_empty() {
        return x.to_vec();
    }
    let common = gcd(from, to);
    let (up, down) = (to / common, from / common);
    let slower = up.max(down);
    let half = HALF_PERIODS * slower;
    // The low-pass filter, with a gain of `up` to make up for the zeros put
    // between the samples.
    let mut taps: Vec<f64> = (0..=2 * half)
        .map(|i| {
            let t = i as f64 - half as f64;
            let sinc = if t == 0.0 {
                1.0
            } else {
                (std::f64::consts::PI * t / slower as f64).sin() / (std::f64::consts::PI * t / slower as f64)
            };
            let across = 1.0 - (t / half as f64).powi(2);
            sinc * bessel_i0(KAISER_BETA * across.max(0.0).sqrt()) / bessel_i0(KAISER_BETA)
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    for tap in &mut taps {
        *tap *= up as f64 / sum;
    }
    let length = (x.len() * up).div_ceil(down);
    (0..length)
        .map(|n| {
            // Output `n` sits at `n · down` on the fine grid, and input `k` at
            // `k · up`. The filter's middle is at `half`.
            let centre = n * down + half;
            let first = (centre.saturating_sub(2 * half)).div_ceil(up);
            let last = (centre / up).min(x.len() - 1);
            (first..=last).map(|k| x[k] * taps[centre - k * up]).sum()
        })
        .collect()
}

/// The greatest number that divides both `a` and `b`.
fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Writes a sound as a 32-bit float WAV file at 48 kHz.
///
/// # Errors
///
/// When the file cannot be written.
pub fn write_sound(path: &Path, sound: &Sound) -> Result<(), Fault> {
    let audio = crate::Audio {
        sample_rate: RATE as u32,
        channels: sound
            .channels()
            .map(|x| x.iter().map(|&v| v as f32).collect())
            .collect(),
    };
    crate::write_wav(path, &audio).map_err(|e| Fault::new(format!("{}: {e}", path.display())))
}

/// Writes one channel as a 32-bit float WAV file at 48 kHz.
///
/// # Errors
///
/// When the file cannot be written.
pub fn write_float(path: &Path, x: &[f64]) -> Result<(), Fault> {
    write_sound(path, &Sound::mono(x.to_vec()))
}

#[cfg(test)]
mod tests;
