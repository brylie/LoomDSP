use super::*;
use std::io::Cursor;

/// A chunk: its name, its length, its body, and the byte that makes the length
/// even.
fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut bytes = name.to_vec();
    bytes.extend((body.len() as u32).to_le_bytes());
    bytes.extend(body);
    if body.len() % 2 == 1 {
        bytes.push(0);
    }
    bytes
}

/// The start of a chunk that says it is `size` bytes long.
fn chunk_start(name: &[u8; 4], size: u32) -> Vec<u8> {
    [&name[..], &size.to_le_bytes()].concat()
}

/// A `fmt ` chunk of these fields.
fn format(kind: u16, channels: u16, rate: u32, frame: u16, bits: u16) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend(kind.to_le_bytes());
    body.extend(channels.to_le_bytes());
    body.extend(rate.to_le_bytes());
    body.extend((rate * u32::from(frame)).to_le_bytes());
    body.extend(frame.to_le_bytes());
    body.extend(bits.to_le_bytes());
    chunk(b"fmt ", &body)
}

/// A file of these chunks.
fn wav(chunks: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = chunks.concat();
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((body.len() as u32 + 4).to_le_bytes());
    bytes.extend(b"WAVE");
    bytes.extend(body);
    bytes
}

/// What a file holds.
#[derive(Debug, PartialEq)]
enum Held {
    Whole(Vec<Vec<i32>>),
    Float(Vec<Vec<f32>>),
}

/// Reads a whole file.
fn read_all(bytes: &[u8]) -> Result<Held> {
    let mut reader = Reader::new(Cursor::new(bytes))?;
    let header = *reader.header();
    let mut whole = vec![Vec::new(); usize::from(header.channels)];
    let mut float = vec![Vec::new(); usize::from(header.channels)];
    while let Some(block) = reader.next_block()? {
        for channel in 0..usize::from(header.channels) {
            match block.channel(channel).unwrap() {
                Channel::Whole(samples) => whole[channel].extend_from_slice(samples),
                Channel::Float(samples) => float[channel].extend_from_slice(samples),
            }
        }
        assert_eq!(block.channel(usize::from(header.channels)), None);
    }
    Ok(if header.is_float {
        Held::Float(float)
    } else {
        Held::Whole(whole)
    })
}

/// Why a file is refused, as text.
fn refusal(bytes: &[u8]) -> String {
    format!("{:?}", read_all(bytes).unwrap_err())
}

/// The rule a file breaks.
fn fault(bytes: &[u8]) -> Fault {
    match read_all(bytes) {
        Err(ReadError::Invalid(fault)) => fault,
        other => panic!("{other:?}"),
    }
}

/// Each kind of sample reads its lowest, middle, and highest value.
#[test]
fn every_kind_is_read() {
    let read = |kind, bits: u16, data: &[u8]| {
        read_all(&wav(&[format(kind, 1, 48_000, bits / 8, bits), chunk(b"data", data)])).unwrap()
    };
    let whole = |samples: &[i32]| Held::Whole(vec![samples.to_vec()]);
    assert_eq!(read(1, 8, &[0, 128, 255]), whole(&[-128, 0, 127]));
    assert_eq!(read(1, 16, &[0, 0x80, 0, 0, 0xff, 0x7f]), whole(&[-32_768, 0, 32_767]));
    assert_eq!(
        read(1, 24, &[0, 0, 0x80, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f]),
        whole(&[-8_388_608, -1, 8_388_607])
    );
    assert_eq!(
        read(1, 32, &[0, 0, 0, 0x80, 0xff, 0xff, 0xff, 0x7f]),
        whole(&[i32::MIN, i32::MAX])
    );
    let floats = [-1.5, 0.25, f32::INFINITY];
    let bytes: Vec<u8> = floats.iter().flat_map(|v: &f32| v.to_le_bytes()).collect();
    assert_eq!(read(3, 32, &bytes), Held::Float(vec![floats.to_vec()]));
}

/// The header says what is in the file, and a frame that is not whole is no
/// frame.
#[test]
fn the_header_is_read() {
    let file = wav(&[format(1, 2, 44_100, 6, 24), chunk(b"data", &[0; 17])]);
    let reader = Reader::new(Cursor::new(&file)).unwrap();
    let expected = Header {
        sample_rate: 44_100,
        channels: 2,
        bits: 24,
        is_float: false,
        frames: 2,
    };
    assert_eq!(*reader.header(), expected);
    assert_eq!(read_all(&file).unwrap(), Held::Whole(vec![vec![0; 2]; 2]));
}

/// The longer header that `WAVEFORMATEXTENSIBLE` is, as other tools write it.
#[test]
fn the_extensible_header_is_read() {
    let mut body = format(EXTENSIBLE, 2, 44_100, 8, 32)[8..].to_vec();
    body.extend([22, 0, 32, 0, 3, 0, 0, 0, 3, 0]);
    body.extend(KIND_END);
    let data: Vec<u8> = [0.5_f32, -0.5].iter().flat_map(|v| v.to_le_bytes()).collect();
    let file = wav(&[chunk(b"fmt ", &body), chunk(b"data", &data)]);
    assert_eq!(read_all(&file).unwrap(), Held::Float(vec![vec![0.5], vec![-0.5]]));
    let short = wav(&[chunk(b"fmt ", &body[..38]), chunk(b"data", &data)]);
    assert_eq!(fault(&short), Fault::FormatSize);
    body[30] ^= 1;
    let other = wav(&[chunk(b"fmt ", &body), chunk(b"data", &data)]);
    assert_eq!(fault(&other), Fault::Format);
}

/// Chunks of other kinds are passed over, also of an odd length, and a chunk
/// longer than the file is refused before anything of it is read.
#[test]
fn other_chunks_are_passed_over() {
    let good = format(1, 1, 48_000, 2, 16);
    let data = chunk(b"data", &[0, 0x40]);
    let file = wav(&[
        chunk(b"LIST", b"odd"),
        good.clone(),
        chunk(b"junk", &[7; 33]),
        data.clone(),
        chunk(b"LIST", b"after"),
    ]);
    assert_eq!(read_all(&file).unwrap(), Held::Whole(vec![vec![0x4000]]));
    let huge = chunk_start(b"junk", 0xffff_fff0);
    assert_eq!(refusal(&wav(&[huge, good, data])), "Truncated");
}

/// Every rule refuses its own file.
#[test]
fn every_rule_refuses() {
    let data = chunk(b"data", &[0; 16]);
    let good = format(1, 1, 48_000, 2, 16);
    let with = |format: Vec<u8>| wav(&[format, data.clone()]);
    let many = vec![chunk(b"junk", &[]); MOST_CHUNKS as usize];
    let files = [
        (Fault::Signature, b"RIFF".to_vec()),
        (Fault::Signature, b"not audio at all".to_vec()),
        (Fault::Signature, Vec::new()),
        (Fault::NoFormat, wav(std::slice::from_ref(&data))),
        (Fault::NoFormat, wav(&[])),
        (Fault::FormatSize, with(chunk(b"fmt ", &[0; 8]))),
        (Fault::Format, with(format(85, 1, 48_000, 2, 16))),
        (Fault::Format, with(format(3, 1, 48_000, 8, 64))),
        (Fault::Format, with(format(1, 1, 48_000, 3, 20))),
        (Fault::FrameSize, with(format(1, 2, 48_000, 3, 16))),
        (Fault::FrameSize, with(format(1, 2, 48_000, 0, 16))),
        (Fault::SampleRate, with(format(1, 1, 0, 2, 16))),
        (Fault::ManyChunks, wav(&[many.concat(), good.clone(), data.clone()])),
        (Fault::NoAudio, wav(&[good.clone(), chunk(b"data", &[0])])),
    ];
    for (expected, file) in &files {
        assert_eq!(fault(file), *expected);
    }
    for rule in Fault::ALL {
        assert!(files.iter().any(|(expected, _)| expected == rule), "{rule:?}");
        assert!(!rule.to_string().is_empty());
    }
    assert_eq!(refusal(&with(format(1, 0, 48_000, 2, 16))), "Channels(0)");
    assert_eq!(refusal(&with(format(1, 6, 48_000, 12, 16))), "Channels(6)");
    assert_eq!(refusal(&wav(&[good])), "Truncated");
}

/// One chunk less than too many is read.
#[test]
fn the_most_chunks_are_read() {
    let many = vec![chunk(b"junk", &[]); MOST_CHUNKS as usize - 2];
    let file = wav(&[many.concat(), format(1, 1, 48_000, 2, 16), chunk(b"data", &[0; 2])]);
    assert_eq!(read_all(&file).unwrap(), Held::Whole(vec![vec![0]]));
}

/// The header's length must be in the file: a file that was cut off, and the
/// length a live recording writes before it knows, are refused.
#[test]
fn a_cut_file_is_truncated() {
    let good = format(1, 1, 48_000, 2, 16);
    let mut whole = wav(&[good.clone(), chunk(b"data", &[0; 64])]);
    whole.truncate(whole.len() - 1);
    assert_eq!(refusal(&whole), "Truncated");
    let endless = [chunk_start(b"data", 0xffff_ffff), vec![0; 64]].concat();
    assert_eq!(refusal(&wav(&[good, endless])), "Truncated");
}

/// A file longer than one block comes in whole blocks and what is left, each
/// channel on its own.
#[test]
fn blocks_come_one_at_a_time() {
    let frames = BLOCK * 2 + 10;
    let data: Vec<u8> = (0..frames).flat_map(|n| [n as u8, 0, 0, n as u8]).collect();
    let file = wav(&[format(1, 2, 48_000, 4, 16), chunk(b"data", &data)]);
    let mut reader = Reader::new(Cursor::new(&file)).unwrap();
    let mut sizes = Vec::new();
    let mut at = 0;
    while let Some(block) = reader.next_block().unwrap() {
        sizes.push(block.frames());
        let left: Vec<i32> = (at..at + block.frames()).map(|n| i32::from(n as u8)).collect();
        let right: Vec<i32> = left.iter().map(|n| i32::from((n << 8) as i16)).collect();
        assert_eq!(block.channel(0), Some(Channel::Whole(&left)));
        assert_eq!(block.channel(1), Some(Channel::Whole(&right)));
        at += block.frames();
    }
    assert_eq!(sizes, [BLOCK, BLOCK, 10]);
    assert!(reader.next_block().unwrap().is_none());
}

/// A source that gives a little at a time, or an error.
struct Source {
    bytes: Cursor<Vec<u8>>,
    /// Reads that still work.
    good: usize,
    /// What the reads after that give.
    then: ErrorKind,
}

impl Read for Source {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.good == 0 {
            return Err(self.then.into());
        }
        self.good -= 1;
        let most = buffer.len().min(3);
        self.bytes.read(&mut buffer[..most])
    }
}

impl Seek for Source {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.bytes.seek(to)
    }
}

/// A source may give a few bytes at a time. Its errors are handed on, one that
/// never gives anything is left, and nothing is read after an error.
#[test]
fn the_source_may_fail() {
    let file = wav(&[format(1, 1, 48_000, 2, 16), chunk(b"data", &[1; 30])]);
    let source = |good, then| Source {
        bytes: Cursor::new(file.clone()),
        good,
        then,
    };
    let mut reader = Reader::new(source(1_000, ErrorKind::Other)).unwrap();
    assert_eq!(reader.next_block().unwrap().unwrap().frames(), 15);

    let started = (0..)
        .find(|&good| Reader::new(source(good, ErrorKind::Other)).is_ok())
        .unwrap();
    let mut reader = Reader::new(source(started, ErrorKind::PermissionDenied)).unwrap();
    let error = reader.next_block().unwrap_err();
    assert!(matches!(error, ReadError::Source(e) if e.kind() == ErrorKind::PermissionDenied));
    assert!(matches!(reader.next_block(), Err(ReadError::Ended)));
    let mut reader = Reader::new(source(started, ErrorKind::Interrupted)).unwrap();
    assert!(matches!(reader.next_block(), Err(ReadError::Stalled)));
}

/// Errors say what is wrong, and hand on the one behind them.
#[test]
fn errors_have_words() {
    let errors = [
        ReadError::Source(ErrorKind::Other.into()),
        ReadError::Stalled,
        ReadError::Truncated,
        ReadError::Invalid(Fault::Format),
        ReadError::Channels(6),
        ReadError::Ended,
    ];
    for error in &errors {
        assert!(!error.to_string().is_empty());
        let has_source = std::error::Error::source(error).is_some();
        assert_eq!(has_source, matches!(error, ReadError::Source(_)));
    }
}

/// A file of random bytes, and a good one with bytes changed, never panics.
#[test]
fn strange_bytes_are_safe() {
    let goods = [
        wav(&[format(1, 2, 48_000, 4, 16), chunk(b"data", &[0; 64])]),
        wav(&[
            format(3, 1, 48_000, 4, 32),
            chunk(b"LIST", &[1; 9]),
            chunk(b"data", &[9; 64]),
        ]),
    ];
    let mut seed = 1_u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed >> 8
    };
    for round in 0..10_000 {
        let mut bytes = goods[round % 2].clone();
        for _ in 0..3 {
            let at = random() as usize % bytes.len();
            bytes[at] = random() as u8;
        }
        let _ = read_all(&bytes);
    }
}
