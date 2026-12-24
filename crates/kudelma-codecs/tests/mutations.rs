//! Streams that are changed at random. Whatever the change, reading ends with
//! samples or an error, and never with a panic.
//!
//! `KUDELMA_CODECS_MUTATIONS=1000000` makes a long run, for a release of the crate.

use crate::support::build::Stream;
use crate::support::mutate::{good, mutate};
use crate::support::signals::Random;
use crate::support::{read, write};
use kudelma_codecs::flac::{Fault, Header, ReadError, Reader};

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

/// Reads a stream that we read with claxon too. True when it took the stream,
/// and then the samples are equal. It refuses some that are good, such as 32
/// bits and escaped partitions, so other tests cover those.
fn compare(stream: &[u8], seed: u64) -> bool {
    let Ok(mut other) = claxon::FlacReader::new(stream) else {
        return false;
    };
    let Ok(samples) = other.samples().collect::<Result<Vec<i32>, _>>() else {
        return false;
    };
    let own = read(stream).unwrap().channels;
    for (number, channel) in own.iter().enumerate() {
        let theirs: Vec<i32> = samples.iter().skip(number).step_by(own.len()).copied().collect();
        assert!(theirs == *channel, "seed {seed}: the samples differ");
    }
    true
}

/// How many streams are changed.
#[expect(clippy::disallowed_methods, reason = "a long run is asked for by a variable")]
fn count() -> u64 {
    std::env::var("KUDELMA_CODECS_MUTATIONS")
        .ok()
        .and_then(|count| count.parse().ok())
        .unwrap_or(2000)
}

/// Changed streams never panic. Three in five of the changed frames get right
/// checksums again, to reach the code behind them.
#[test]
fn changed_streams_never_panic() {
    let good = good(write);
    let mut sounds = std::collections::BTreeSet::new();
    for pieces in &good {
        check(&pieces.join(), 0).unwrap();
        sounds.insert(read(&pieces.join()).unwrap().channels);
    }
    let mut whole = 0;
    let mut behind = 0;
    let mut compared = 0;
    let mut new_sounds = 0;
    for seed in 1..=count() {
        let stream = mutate(&good, seed);
        match check(&stream, seed) {
            Ok(()) => {
                whole += 1;
                if compare(&stream, seed) {
                    compared += 1;
                    new_sounds += u64::from(!sounds.contains(&read(&stream).unwrap().channels));
                }
            }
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
    assert!(compared > count() / 20, "{compared} of {whole} were read by both");
    assert!(new_sounds > count() / 50, "{new_sounds} of {compared} sounded new");
    println!(
        "{whole} whole, {compared} compared, {new_sounds} new sounds, {behind} behind a checksum, of {}",
        count()
    );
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
