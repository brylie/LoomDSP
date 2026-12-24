//! Every rule refuses a stream that breaks it, and only it. Each stream is a
//! good one with one change, and its checksums are worked out again.

use crate::support::build::{Bits, Frame, Stream, comments, constant, rice, subframe, with_blocks};
use crate::support::{read, write};
use kudelma_codecs::flac::{Fault, ReadError, Reader};
use kudelma_codecs::wav;
use std::io::{self, Read};

/// A stream with one mono frame, and a change to the frame.
fn frame(change: impl FnOnce(&mut Frame)) -> Vec<u8> {
    let mut frame = Frame::mono(16, constant(5, 16));
    change(&mut frame);
    Stream::mono(vec![frame]).bytes()
}

/// A stream with two mono frames of 16 samples, and a change to the second.
fn second(change: impl FnOnce(&mut Frame)) -> Vec<u8> {
    let first = Frame::mono(16, constant(5, 16));
    let mut second = first.clone().numbered(1);
    change(&mut second);
    Stream::mono(vec![first, second]).bytes()
}

/// A good stream, and a change to what it says about itself.
fn stream(change: impl FnOnce(&mut Stream)) -> Vec<u8> {
    let mut stream = Stream::mono(vec![Frame::mono(16, constant(5, 16))]);
    change(&mut stream);
    stream.bytes()
}

/// A stream with one mono frame of 16 samples and this subframe.
fn body(subframe: Bits) -> Vec<u8> {
    frame(|frame| frame.subframes = vec![subframe])
}

/// A stream of variable blocks, and a number for its second frame.
fn variable(number: &[u8]) -> Vec<u8> {
    let mut first = Frame::mono(16, constant(5, 16));
    first.is_variable = true;
    let mut second = first.clone();
    second.number = number.to_vec();
    Stream::mono(vec![first, second]).bytes()
}

/// A stream of mono frames with these sizes, numbered by blocks.
fn sized(sizes: &[usize]) -> Vec<u8> {
    let frames = sizes.iter().enumerate();
    let frames = frames.map(|(number, size)| Frame::mono(*size, constant(5, 16)).numbered(number as u8));
    let mut stream = Stream::mono(frames.collect());
    (stream.smallest, stream.largest) = (16, 64);
    stream.bytes()
}

/// A comment block whose bytes are changed.
fn comment(change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut data = comments(&[b"A=b"]);
    change(&mut data);
    stream(|stream| stream.blocks = vec![(4, data)])
}

/// The header of a linear subframe of order 1.
fn linear(precision: i64, shift: i64) -> Bits {
    subframe(32)
        .put(0, 16)
        .put(precision, 4)
        .put(shift, 5)
        .put(0, precision as u32 + 1)
        .put(0, 2)
        .put(0, 4)
        .put(0b1111, 4)
        .put(0, 5)
}

/// Streams that break each rule.
fn broken(fault: Fault) -> Vec<Vec<u8>> {
    let good = stream(|_| {});
    match fault {
        Fault::Signature => vec![
            [b"ID3\x04\0\0\0\0\0\0".as_slice(), &good].concat(),
            [b"OggS".as_slice(), &good].concat(),
            [b"fLaX", &good[4..]].concat(),
        ],
        Fault::NoStreaminfo => vec![with_blocks(&[(4, comments(&[]))]), with_blocks(&[(127, vec![0; 34])])],
        Fault::SecondStreaminfo => vec![stream(|stream| stream.blocks = vec![(0, stream.streaminfo())])],
        Fault::StreaminfoSize => vec![with_blocks(&[(0, vec![1; 33])]), with_blocks(&[(0, vec![1; 35])])],
        Fault::BlockSizeRange => vec![
            stream(|stream| stream.smallest = 15),
            stream(|stream| stream.smallest = 0),
            stream(|stream| (stream.smallest, stream.largest) = (4097, 4096)),
        ],
        Fault::NotAudio => vec![stream(|stream| stream.rate = 0)],
        Fault::Channels => vec![
            stream(|stream| stream.channels = 3),
            stream(|stream| stream.channels = 8),
        ],
        Fault::BitDepth => vec![stream(|stream| stream.bits = 1), stream(|stream| stream.bits = 3)],
        Fault::ForbiddenMetadata => vec![stream(|stream| stream.blocks = vec![(127, vec![])])],
        Fault::ManyMetadata => vec![stream(|stream| stream.blocks = vec![(1, vec![]); 1024])],
        Fault::SecondComments => vec![stream(|stream| stream.blocks = vec![(4, comments(&[])); 2])],
        Fault::CommentLength => vec![
            comment(Vec::clear),
            comment(|data| data.truncate(3)),
            comment(|data| data[3] = 255),
            comment(|data| data.truncate(8)),
            comment(|data| data[8] = 2),
            comment(|data| data[11] = 255),
            comment(|data| data[12] = 4),
            comment(|data| data[15] = 255),
        ],
        Fault::Sync => vec![
            frame(|frame| frame.sync = 0x7ffd),
            frame(|frame| frame.sync = 0x3ffc),
            // Anything after the last frame.
            [good.as_slice(), &[0; 16]].concat(),
            [good.as_slice(), b"TAG", &[0; 125]].concat(),
        ],
        Fault::StrategyChanged => vec![second(|frame| {
            frame.is_variable = true;
            frame.number = vec![16];
        })],
        Fault::UnevenBlocks => vec![sized(&[32, 33]), sized(&[32, 31, 32]), sized(&[32, 31, 31])],
        Fault::ReservedBlockSize => vec![frame(|frame| {
            frame.size_code = 0;
            frame.uncommon = vec![];
        })],
        Fault::ForbiddenSampleRate => vec![frame(|frame| frame.rate_code = 15)],
        Fault::ReservedChannels => (11..16)
            .map(|channels| frame(|frame| frame.channels = channels))
            .collect(),
        Fault::ReservedBitDepth => vec![frame(|frame| frame.depth_code = 3)],
        Fault::ReservedBit => vec![frame(|frame| frame.reserved = 1)],
        Fault::CodedNumber => {
            let mut streams: Vec<_> = [
                // No code starts like these.
                &[0x80][..],
                &[0xbf],
                &[0xff],
                // A byte that should go on does not.
                &[0xc2, 0x00],
                &[0xc2, 0xc0],
                &[0xe1, 0x80, 0x40],
                // 16, in codes of 2 to 7 bytes, where 1 is enough.
                &[0xc0, 0x90],
                &[0xe0, 0x80, 0x90],
                &[0xf0, 0x80, 0x80, 0x90],
                &[0xf8, 0x80, 0x80, 0x80, 0x90],
                &[0xfc, 0x80, 0x80, 0x80, 0x80, 0x90],
                &[0xfe, 0x80, 0x80, 0x80, 0x80, 0x80, 0x90],
                // One below what each length is for.
                &[0xc1, 0xbf],
                &[0xe0, 0x9f, 0xbf],
                &[0xf0, 0x8f, 0xbf, 0xbf],
                &[0xf8, 0x87, 0xbf, 0xbf, 0xbf],
                &[0xfc, 0x83, 0xbf, 0xbf, 0xbf, 0xbf],
                &[0xfe, 0x81, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf],
            ]
            .into_iter()
            .map(variable)
            .collect();
            // A frame number of more than 31 bits.
            streams.push(second(|frame| {
                frame.number = vec![0xfe, 0x82, 0x80, 0x80, 0x80, 0x80, 0x80]
            }));
            streams
        }
        Fault::WrongNumber => vec![
            frame(|frame| frame.number = vec![1]),
            second(|frame| frame.number = vec![0]),
            second(|frame| frame.number = vec![2]),
            // The smallest numbers of 2 to 7 bytes, and the largest of all.
            second(|frame| frame.number = vec![0xc2, 0x80]),
            second(|frame| frame.number = vec![0xe0, 0xa0, 0x80]),
            second(|frame| frame.number = vec![0xf0, 0x90, 0x80, 0x80]),
            second(|frame| frame.number = vec![0xf8, 0x88, 0x80, 0x80, 0x80]),
            second(|frame| frame.number = vec![0xfc, 0x84, 0x80, 0x80, 0x80, 0x80]),
            second(|frame| frame.number = vec![0xfd, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf]),
            variable(&[0xfe, 0x82, 0x80, 0x80, 0x80, 0x80, 0x80]),
            variable(&[0xfe, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf]),
            variable(&[15]),
            variable(&[17]),
        ],
        Fault::HeaderChecksum => vec![
            frame(|frame| frame.wrong_crc8 = 1),
            // The checksum is looked at before the reserved values.
            frame(|frame| {
                frame.wrong_crc8 = 0x80;
                frame.reserved = 1;
                frame.channels = 15;
                frame.depth_code = 3;
                frame.rate_code = 15;
            }),
        ],
        Fault::BlockTooLarge => vec![
            frame(|frame| {
                frame.size_code = 0b0111;
                frame.uncommon = vec![0xff, 0xff];
            }),
            // One sample more than streaminfo says.
            frame(|frame| {
                frame.size_code = 0b0111;
                frame.uncommon = vec![0x10, 0x00];
            }),
        ],
        Fault::BlockTooSmall => vec![
            {
                let short = Frame::mono(15, constant(5, 16));
                Stream::mono(vec![short.clone(), short.numbered(1)]).bytes()
            },
            {
                let first = Frame::mono(99, constant(5, 16));
                let mut stream = Stream::mono(vec![first.clone(), first.numbered(1)]);
                stream.smallest = 100;
                stream.bytes()
            },
        ],
        Fault::FormatChanged => vec![
            second(|frame| frame.rate_code = 0b1001),
            second(|frame| {
                frame.rate_code = 0b1100;
                frame.uncommon.push(47);
            }),
            second(|frame| {
                frame.rate_code = 0b1101;
                frame.uncommon.extend([0, 0]);
            }),
            second(|frame| frame.depth_code = 0b110),
            second(|frame| frame.channels = 1),
            second(|frame| frame.channels = 2),
            second(|frame| frame.channels = 7),
            second(|frame| frame.channels = 8),
            stream(|stream| stream.channels = 2),
        ],
        Fault::SubframeBit => vec![body(Bits::default().put(1, 1).put(0, 7).put(5, 16))],
        Fault::ReservedSubframe => (2..8)
            .chain(13..32)
            .map(|kind| body(subframe(kind).put(0, 600)))
            .collect(),
        Fault::WastedBits => vec![
            // 16 bits of 16, and far too many.
            body(Bits::default().put(0, 7).put(1, 1).unary(15).put(0, 60)),
            body(Bits::default().put(0, 7).put(1, 1).unary(100_000)),
        ],
        Fault::Precision => vec![body(linear(15, 0))],
        Fault::NegativeShift => (-16..0).map(|shift| body(linear(0, shift))).collect(),
        Fault::ReservedResidual => (2..4)
            .map(|method| body(subframe(8).put(method, 2).put(0, 100)))
            .collect(),
        Fault::Partitions => vec![
            // 16 samples do not make 32 partitions.
            body(subframe(8).put(0, 2).put(5, 4).put(0, 400)),
            body(subframe(8).put(0, 2).put(15, 4).put(0, 400)),
            // 15 samples do not make 2.
            frame(|frame| {
                frame.uncommon = vec![14];
                frame.subframes = vec![subframe(8).put(0, 2).put(1, 4).put(0, 100)];
            }),
            // 16 samples in 4 partitions have 4 each, which is not more than
            // the order.
            body(
                (0..4)
                    .fold(subframe(12), |bits, _| bits.put(0, 16))
                    .put(0, 2)
                    .put(2, 4)
                    .put(0, 400),
            ),
            // A block that is not larger than the order.
            frame(|frame| {
                frame.uncommon = vec![3];
                frame.subframes = vec![subframe(12).put(0, 64).put(0, 100)];
            }),
            frame(|frame| {
                frame.uncommon = vec![3];
                frame.subframes = vec![subframe(35).put(0, 200)];
            }),
        ],
        Fault::ResidualRange => {
            let start = subframe(8).put(1, 2).put(0, 4).put(30, 5);
            vec![
                // The lowest number of 32 bits.
                body(start.clone().and(&rice(-(1 << 31), 30)).put(0, 1000)),
                body(start.clone().and(&rice(1 << 31, 30)).put(0, 1000)),
                body(start.unary(5000)),
            ]
        }
        Fault::SampleRange => vec![
            // A predicted sample of 17 bits.
            body((0..15).fold(
                subframe(9).put(32_767, 16).put(0, 2).put(0, 4).put(0b1111, 4).put(2, 5),
                |bits, _| bits.put(1, 2),
            )),
            // A residual of 17 bits with no predictor.
            body(
                (0..16).fold(subframe(8).put(0, 2).put(0, 4).put(0b1111, 4).put(17, 5), |bits, _| {
                    bits.put(32_768, 17)
                }),
            ),
            // A right channel of 17 bits, from each layout.
            {
                let frame = Frame::stereo(16, 0b1000, constant(-32_768, 16), constant(1, 17));
                Stream::stereo(vec![frame]).bytes()
            },
            {
                let frame = Frame::stereo(16, 0b1001, constant(1, 17), constant(32_767, 16));
                Stream::stereo(vec![frame]).bytes()
            },
            {
                let frame = Frame::stereo(16, 0b1010, constant(32_767, 16), constant(2, 17));
                Stream::stereo(vec![frame]).bytes()
            },
        ],
        Fault::Filling => vec![frame(|frame| {
            frame.subframes = vec![subframe(9).put(0, 16).put(0, 2).put(0, 4).put(0b1111, 4).put(0, 5)];
            frame.filling = true;
        })],
        Fault::FrameChecksum => vec![frame(|frame| frame.wrong_crc16 = 1)],
        Fault::ManySamples => vec![
            stream(|stream| stream.count = 15),
            stream(|stream| stream.count = 1),
            // A whole frame after the last one.
            {
                let mut stream = Stream::mono(vec![
                    Frame::mono(16, constant(5, 16)),
                    Frame::mono(16, constant(5, 16)).numbered(1),
                ]);
                stream.count = 16;
                stream.bytes()
            },
        ],
        Fault::FewSamples => vec![
            stream(|stream| stream.count = 17),
            stream(|stream| stream.count = (1 << 36) - 1),
            stream(|stream| {
                stream.count = 1;
                stream.frames.clear();
            }),
        ],
        Fault::SampleChecksum => vec![stream(|stream| stream.md5 = [1; 16]), {
            let mut stream = write(48_000, 16, &[vec![1, 2, 3]]);
            stream[26] ^= 1;
            stream
        }],
        other => panic!("no stream breaks {other:?}"),
    }
}

/// Every rule refuses each stream made for it, and names itself.
#[test]
fn every_rule_refuses() {
    for fault in Fault::ALL {
        for (number, stream) in broken(*fault).iter().enumerate() {
            match read(stream) {
                Err(ReadError::Invalid(found)) => assert_eq!(found, *fault, "stream {number}"),
                other => panic!("{fault:?}, stream {number}: {other:?}"),
            }
        }
    }
}

/// The streams that the broken ones are made from are good.
#[test]
fn the_unbroken_streams_are_good() {
    for good in [
        stream(|_| {}),
        frame(|_| {}),
        second(|_| {}),
        variable(&[16]),
        comment(|_| {}),
        sized(&[32, 32, 32]),
        sized(&[32, 32, 1]),
        body(linear(0, 0)),
        body(linear(14, 15)),
    ] {
        read(&good).unwrap();
    }
}

/// Every rule has words and a section, and no two have the same words.
#[test]
fn every_rule_has_words() {
    let mut words: Vec<String> = Fault::ALL.iter().map(ToString::to_string).collect();
    words.sort();
    words.dedup();
    assert_eq!(words.len(), Fault::ALL.len());
    for fault in Fault::ALL {
        assert!(fault.section() == "ours" || fault.section().starts_with(|digit: char| digit.is_ascii_digit()));
    }
    for error in [
        ReadError::Stalled,
        ReadError::Truncated,
        ReadError::Ended,
        ReadError::Invalid(Fault::Sync),
    ] {
        assert!(!error.to_string().is_empty());
    }
}

/// The rules that are limits of this reader, and no damage, are these two.
#[test]
fn own_limits_are_told_apart() {
    let own = Fault::ALL.iter().filter(|fault| fault.is_own_limit());
    let own: Vec<&Fault> = own.collect();
    assert_eq!(own, [&Fault::Channels, &Fault::ManyMetadata]);
}

/// The specification's table has a row for every rule, with its section, and
/// no other rows.
#[test]
fn the_specification_lists_every_rule() {
    let text = include_str!("../../../docs/design/audio-codecs.md");
    let refuses = text
        .split("\n## ")
        .find(|part| part.starts_with("FLAC: what the reader refuses"));
    let rows: Vec<(&str, &str)> = refuses
        .unwrap()
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.strip_prefix("| `")?.split_once("` | ")?;
            let (_, section) = rest.strip_suffix(" |")?.rsplit_once(" | ")?;
            Some((name, section))
        })
        .collect();
    let rules: Vec<(String, &str)> = Fault::ALL
        .iter()
        .map(|fault| (format!("{fault:?}"), fault.section()))
        .collect();
    let rules: Vec<(&str, &str)> = rules.iter().map(|(name, section)| (name.as_str(), *section)).collect();
    assert_eq!(rows, rules);
}

/// The specification's table for WAV has a row for every rule, and no other
/// rows.
#[test]
fn the_specification_lists_every_wav_rule() {
    let text = include_str!("../../../docs/design/audio-codecs.md");
    let refuses = text.split("\n## ").find(|part| part.starts_with("WAV"));
    let rows: Vec<&str> = refuses
        .unwrap()
        .lines()
        .filter_map(|line| Some(line.strip_prefix("| `")?.split_once("` | ")?.0))
        .collect();
    let rules: Vec<String> = wav::Fault::ALL.iter().map(|fault| format!("{fault:?}")).collect();
    assert_eq!(rows, rules);
}

/// A stream that is cut anywhere is an error, and says that it is cut, or that
/// it is shorter than it states.
#[test]
fn a_cut_stream_is_an_error() {
    let whole = write(48_000, 16, &[(0..5000).collect(), vec![7; 5000]]);
    let frames: Vec<usize> = whole
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| **pair == [0xff, 0xf8])
        .map(|(at, _)| at)
        .collect();
    for length in 0..whole.len() {
        match read(&whole[..length]) {
            Err(ReadError::Truncated) => {}
            Err(ReadError::Invalid(Fault::FewSamples)) => assert!(frames.contains(&length), "{length}"),
            other => panic!("{length}: {other:?}"),
        }
    }
}

/// After an error nothing more is read.
#[test]
fn an_error_ends_the_stream() {
    let bytes = second(|frame| frame.wrong_crc16 = 1);
    let mut reader = Reader::new(bytes.as_slice()).unwrap();
    assert!(reader.next_block().unwrap().is_some());
    assert!(matches!(
        reader.next_block(),
        Err(ReadError::Invalid(Fault::FrameChecksum))
    ));
    assert!(matches!(reader.next_block(), Err(ReadError::Ended)));
    assert!(matches!(reader.next_block(), Err(ReadError::Ended)));
}

/// A frame that fails gives no sample: the checksum comes before the block.
#[test]
fn a_damaged_frame_gives_nothing() {
    let bytes = frame(|frame| frame.wrong_crc16 = 1);
    assert!(Reader::new(bytes.as_slice()).unwrap().next_block().is_err());
}

/// A source that gives what it has in odd pieces, with interruptions, or an
/// error at the end.
struct Pieces<'a> {
    bytes: &'a [u8],
    size: usize,
    /// How often to say "interrupted" before each piece.
    interruptions: usize,
    said: usize,
    /// The error after the last byte.
    last: Option<io::ErrorKind>,
}

impl Read for Pieces<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.said < self.interruptions {
            self.said += 1;
            return Err(io::ErrorKind::Interrupted.into());
        }
        self.said = 0;
        if let (true, Some(kind)) = (self.bytes.is_empty(), self.last) {
            return Err(kind.into());
        }
        let size = self.size.min(self.bytes.len()).min(buffer.len());
        buffer[..size].copy_from_slice(&self.bytes[..size]);
        self.bytes = &self.bytes[size..];
        Ok(size)
    }
}

/// Reads a source to its end, and gives how many frames came.
fn count(source: impl Read) -> Result<usize, ReadError> {
    let mut reader = Reader::new(source)?;
    let mut frames = 0;
    while let Some(block) = reader.next_block()? {
        frames += block.frames();
    }
    Ok(frames)
}

/// The size of the pieces and a few interruptions change nothing. A source that
/// never gives anything ends with an error, as does one that fails.
#[test]
fn sources_of_every_kind() {
    let bytes = write(48_000, 16, &[(0..9000).collect()]);
    let pieces = |size, interruptions, last| Pieces {
        bytes: &bytes,
        size,
        interruptions,
        said: 0,
        last,
    };
    for size in [1, 2, 7, 8, 9, 4095, 100_000] {
        assert_eq!(count(pieces(size, 0, None)).unwrap(), 9000, "pieces of {size}");
        assert_eq!(
            count(pieces(size, 99, None)).unwrap(),
            9000,
            "pieces of {size}, interrupted"
        );
        // The error comes where the stream's end has to be looked for.
        let error = count(pieces(size, 0, Some(io::ErrorKind::ConnectionReset)));
        assert!(matches!(error, Err(ReadError::Source(error)) if error.kind() == io::ErrorKind::ConnectionReset));
    }
    assert!(matches!(count(pieces(1, 100, None)), Err(ReadError::Stalled)));
    // Waiting is the caller's to do.
    let waiting = count(Pieces {
        last: Some(io::ErrorKind::WouldBlock),
        bytes: &bytes[..60],
        ..pieces(10, 0, None)
    });
    assert!(matches!(waiting, Err(ReadError::Source(_))));
    let error = waiting.unwrap_err();
    assert!(std::error::Error::source(&error).is_some());
    assert!(std::error::Error::source(&ReadError::Stalled).is_none());
}
