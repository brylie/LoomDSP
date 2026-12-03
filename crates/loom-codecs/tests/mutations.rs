//! Streams that are changed at random. Whatever the change, reading ends with
//! samples or an error, and never with a panic.
//!
//! `LOOM_CODECS_MUTATIONS=1000000` makes a long run, for a release of the crate.

use crate::support::build::{Bits, Frame, Stream, comments, constant, crc8, crc16, rice, subframe};
use crate::support::signals::{Random, noise, note};
use crate::support::write;
use loom_codecs::flac::{Fault, Header, ReadError, Reader};

/// A stream in pieces: what is in front of the audio, and each frame.
#[derive(Clone)]
struct Pieces {
    start: Vec<u8>,
    frames: Vec<Vec<u8>>,
}

impl Pieces {
    /// Cuts a good stream at its frames. A frame starts with the sync code and
    /// ends with its checksum.
    fn of(stream: &[u8]) -> Self {
        let mut pieces = Self {
            start: Vec::new(),
            frames: Vec::new(),
        };
        // The end of the metadata.
        let mut at = 4;
        loop {
            let last = stream[at] & 0x80 != 0;
            at += 4 + u32::from_be_bytes([0, stream[at + 1], stream[at + 2], stream[at + 3]]) as usize;
            if last {
                break;
            }
        }
        pieces.start = stream[..at].to_vec();
        while at < stream.len() {
            let end = (at + 10..=stream.len())
                .find(|end| {
                    let next = *end == stream.len() || stream[*end..].starts_with(&[0xff]);
                    next && crc16(&stream[at..end - 2]) == stream[end - 2..*end]
                })
                .unwrap();
            pieces.frames.push(stream[at..end].to_vec());
            at = end;
        }
        pieces
    }

    /// The stream again.
    fn join(&self) -> Vec<u8> {
        self.frames.iter().fold(self.start.clone(), |mut stream, frame| {
            stream.extend(frame);
            stream
        })
    }
}

/// Makes both checksums of a frame right, as far as it has them.
fn repair(frame: &mut [u8]) {
    let Some([_, _, sizes, _, number]) = frame.first_chunk() else {
        return;
    };
    // What the number, the size, and the rate add to a header (9.1.5 to 9.1.7).
    let number = (number.leading_ones() as usize).max(1);
    let size = [0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0][usize::from(sizes >> 4)];
    let rate = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 2, 0][usize::from(sizes & 15)];
    let header = 4 + number + size + rate;
    if frame.len() > header + 2 {
        frame[header] = crc8(&frame[..header]);
        let end = frame.len() - 2;
        let crc = crc16(&frame[..end]);
        frame[end..].copy_from_slice(&crc);
    }
}

/// Changes some bytes: single bits, whole bytes, cuts, repeats, and swaps.
fn change(bytes: &mut Vec<u8>, random: &mut Random) {
    for _ in 0..=random.below(4) {
        if bytes.is_empty() {
            return;
        }
        let at = random.below(bytes.len());
        let length = 1 + random.below(16.min(bytes.len() - at));
        match random.below(7) {
            0 | 1 => bytes[at] ^= 1 << random.below(8),
            2 => bytes[at] = random.next() as u8,
            3 => bytes[at] = [0, 0xff, 0x80, 0x7f][random.below(4)],
            4 => drop(bytes.drain(at..at + length)),
            5 => {
                let piece = bytes[at..at + length].to_vec();
                bytes.splice(at..at, piece);
            }
            _ => {
                let other = random.below(bytes.len());
                bytes.swap(at, other);
            }
        }
    }
}

/// The good streams that are changed: ours, the RFC's kinds that ours do not
/// use, and one with comments.
fn good() -> Vec<Pieces> {
    let mut streams = vec![
        write(48_000, 16, &[note(4096 + 200, 16, 1, 1.0)]),
        write(44_100, 24, &[note(300, 24, 1, 1.0), noise(300, 10, 2)]),
        write(96_000, 24, &[vec![5; 300], (0..300).collect()]),
        include_bytes!("files/stereo-32.flac").to_vec(),
        include_bytes!("files/order-32.flac").to_vec(),
        include_bytes!("files/small-blocks.flac").to_vec(),
        include_bytes!("files/tags.flac").to_vec(),
    ];
    let mut rice_code = subframe(9).put(7, 16).put(1, 2).put(2, 4);
    for partition in 0..4 {
        rice_code = rice_code.put(3, 5);
        for _ in usize::from(partition == 0)..4 {
            rice_code = rice_code.and(&rice(-2, 3));
        }
    }
    let wasted = Bits::default().put(0, 7).put(1, 1).unary(3).put(5, 12);
    let mut variable = Frame::mono(16, rice_code);
    variable.is_variable = true;
    let mut next = Frame::mono(16, wasted);
    next.is_variable = true;
    next.number = vec![16];
    let mut stream = Stream::mono(vec![variable, next]);
    stream.blocks = vec![
        (1, vec![0; 20]),
        (4, comments(&[b"TITLE=x", b"ARTIST=y"])),
        (6, vec![1; 40]),
    ];
    streams.push(stream.bytes());
    streams.push(Stream::stereo(vec![Frame::stereo(16, 0b1010, constant(3, 16), constant(-1, 17))]).bytes());
    streams.iter().map(|stream| Pieces::of(stream)).collect()
}

/// Reads a stream that may be broken, and checks what it gives.
fn check(stream: &[u8], seed: u64) -> Result<(), ReadError> {
    let _ = Header::read(stream);
    let mut reader = Reader::new(stream)?;
    let header = *reader.header();
    assert!(
        (1..=2).contains(&header.channels) && (4..=32).contains(&header.bits),
        "seed {seed}"
    );
    let most = i32::MAX >> (32 - header.bits);
    let mut frames = 0_u64;
    loop {
        match reader.next_block()? {
            Some(block) => {
                assert!((1..=65_535).contains(&block.frames()), "seed {seed}");
                frames += block.frames() as u64;
                assert!(header.frames.is_none_or(|stated| frames <= stated), "seed {seed}");
                for channel in 0..usize::from(header.channels) {
                    let samples = block.channel(channel).unwrap();
                    assert_eq!(samples.len(), block.frames(), "seed {seed}");
                    assert!(
                        samples.iter().all(|sample| (!most..=most).contains(sample)),
                        "seed {seed}"
                    );
                }
                // Each frame takes at least 10 bytes, so this has to end.
                assert!(frames <= stream.len() as u64 * 6554, "seed {seed}");
            }
            None => return Ok(()),
        }
    }
}

/// How many streams are changed.
#[expect(clippy::disallowed_methods, reason = "a long run is asked for by a variable")]
fn count() -> u64 {
    std::env::var("LOOM_CODECS_MUTATIONS")
        .ok()
        .and_then(|count| count.parse().ok())
        .unwrap_or(2000)
}

/// Changed streams never panic. Three in five of the changed frames get right
/// checksums again, to reach the code behind them.
#[test]
fn changed_streams_never_panic() {
    let good = good();
    for pieces in &good {
        check(&pieces.join(), 0).unwrap();
    }
    let mut whole = 0;
    let mut behind = 0;
    for seed in 1..=count() {
        let mut random = Random::new(seed);
        let mut pieces = good[random.below(good.len())].clone();
        match random.below(8) {
            0 => change(&mut pieces.start, &mut random),
            1 => {
                let end = pieces.frames.len();
                pieces.frames.swap(random.below(end), end - 1);
            }
            2 => {
                let frame = pieces.frames[random.below(pieces.frames.len())].clone();
                pieces.frames.push(frame);
            }
            choice => {
                let at = random.below(pieces.frames.len());
                change(&mut pieces.frames[at], &mut random);
                if choice >= 5 {
                    repair(&mut pieces.frames[at]);
                }
            }
        }
        let mut stream = pieces.join();
        if random.below(10) == 0 {
            stream.truncate(random.below(stream.len()));
        }
        match check(&stream, seed) {
            Ok(()) => whole += 1,
            // What is wrong here stands behind both checksums of a frame, or is
            // found while the frame is read.
            Err(ReadError::Invalid(
                Fault::Partitions
                | Fault::Precision
                | Fault::NegativeShift
                | Fault::ReservedSubframe
                | Fault::ReservedResidual
                | Fault::ResidualRange
                | Fault::SampleRange
                | Fault::SampleChecksum
                | Fault::FormatChanged
                | Fault::WrongNumber,
            )) => behind += 1,
            Err(_) => {}
        }
    }
    // Changes are not all of one kind: some streams stay readable, and many get
    // past a header.
    assert!(whole > 0 && whole < count());
    assert!(behind > count() / 5, "{behind} of {}", count());
}

/// Bytes that are no stream at all, also after a good start.
#[test]
fn random_bytes_never_panic() {
    let start = Stream::mono(Vec::new()).bytes();
    for seed in 0..count() {
        let mut random = Random::new(seed);
        let length = random.below(300);
        let bytes: Vec<u8> = (0..length).map(|_| random.next() as u8).collect();
        let _ = check(&bytes, seed);
        let _ = check(&[b"fLaC", bytes.as_slice()].concat(), seed);
        let _ = check(&[start.as_slice(), &bytes].concat(), seed);
        let _ = check(&[start.as_slice(), &[0xff, 0xf8], &bytes].concat(), seed);
    }
}
