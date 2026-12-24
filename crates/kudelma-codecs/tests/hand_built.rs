//! Valid streams that our writer never makes, built bit by bit.

use crate::support::build::{Bits, Frame, Stream, comments, constant, rice, subframe, verbatim};
use crate::support::read;
use kudelma_codecs::flac::{Header, Reader, most_frames};

/// Reads a stream with one mono frame.
fn mono(bits: i64, size: usize, subframe: Bits) -> Vec<i32> {
    let mut stream = Stream::mono(vec![Frame::mono(size, subframe).any_depth()]);
    stream.bits = bits;
    read(&stream.bytes()).unwrap().channels.remove(0)
}

/// The smallest frame with the most samples has the 12 bytes that the bound on a
/// stream's frames counts with, and a stream of it is read.
#[test]
fn the_smallest_frame_sets_the_bound() {
    let mut frame = Frame::mono(1, constant(0, 4)).any_depth();
    frame.size_code = 0b0111;
    frame.uncommon = vec![0xff, 0xfe];
    let mut stream = Stream::mono(Vec::new());
    stream.bits = 4;
    (stream.smallest, stream.largest) = (65_535, 65_535);
    let start = stream.bytes().len();
    stream.frames = vec![frame.clone(), frame.numbered(1)];
    let bytes = stream.bytes();
    assert_eq!(bytes.len() - start, 2 * 12);
    assert_eq!(read(&bytes).unwrap().channels[0].len(), 2 * 65_535);
    assert_eq!(most_frames(2 * 12), 2 * 65_535);
    assert!(most_frames(bytes.len() as u64) >= 2 * 65_535);
    assert_eq!((most_frames(11), most_frames(12)), (0, 65_535));
    assert_eq!(most_frames(u64::MAX), u64::MAX);
}

/// The lowest and highest sample of each depth, from 4 to 32 bits, with the
/// depth from streaminfo and, where there is one, from its code.
#[test]
fn every_depth() {
    for bits in 4..=32 {
        let top = (1_i64 << (bits - 1)) - 1;
        let samples = [top, -top - 1, 0, -1, 1];
        let expected: Vec<i32> = samples.iter().map(|sample| i32::try_from(*sample).unwrap()).collect();
        let body = verbatim(&samples, bits as u32);
        assert_eq!(mono(bits, 5, body.clone()), expected, "{bits} bits");
        let codes = [
            (8, 0b001),
            (12, 0b010),
            (16, 0b100),
            (20, 0b101),
            (24, 0b110),
            (32, 0b111),
        ];
        if let Some((_, code)) = codes.iter().find(|(own, _)| *own == bits) {
            let mut frame = Frame::mono(5, body);
            frame.depth_code = *code;
            let mut stream = Stream::mono(vec![frame]);
            stream.bits = bits;
            assert_eq!(read(&stream.bytes()).unwrap().channels, [expected]);
        }
    }
}

/// Each stereo layout with 32 bits, where the side channel has 33 (9.2.3), at
/// both ends of its range.
#[test]
fn stereo_with_32_bits() {
    let (top, low) = (i64::from(i32::MAX), i64::from(i32::MIN));
    for (left, right) in [
        (top, low),
        (low, top),
        (top, top),
        (low, low),
        (-1, 0),
        (0, -1),
        (5, 2),
        (-5, 2),
    ] {
        let (mid, side) = ((left + right) >> 1, left - right);
        for (layout, first, second) in [
            (0b0001, constant(left, 32), constant(right, 32)),
            (0b1000, constant(left, 32), constant(side, 33)),
            (0b1001, constant(side, 33), constant(right, 32)),
            (0b1010, constant(mid, 32), constant(side, 33)),
        ] {
            let mut stream = Stream::stereo(vec![Frame::stereo(3, layout, first, second).any_depth()]);
            stream.bits = 32;
            let expected = [vec![left as i32; 3], vec![right as i32; 3]];
            assert_eq!(
                read(&stream.bytes()).unwrap().channels,
                expected,
                "{layout:04b} {left} {right}"
            );
        }
    }
}

/// A fixed predictor with its first samples and an escaped residual of 31 bits.
fn fixed(order: i64, first: &[i64], depth: u32, residual: &[i64]) -> Bits {
    let mut bits = first
        .iter()
        .fold(subframe(8 + order), |bits, sample| bits.put(*sample, depth));
    bits = bits.put(0, 2).put(0, 4).put(0b1111, 4).put(31, 5);
    residual.iter().fold(bits, |bits, residual| bits.put(*residual, 31))
}

/// A side channel of 33 bits at the ends of its range, with each fixed
/// predictor. The right channel is the lowest sample and the left one the
/// highest, so the difference is the largest there is.
#[test]
fn a_fixed_side_channel_at_its_extremes() {
    let coefficients: [&[i64]; 5] = [&[], &[1], &[2, -1], &[3, -3, 1], &[4, -6, 4, -1]];
    let side = (1_i64 << 32) - 1;
    for sign in [1, -1] {
        for (order, coefficients) in coefficients.iter().enumerate().skip(1) {
            // All samples are equal, so the prediction is the sample itself.
            assert_eq!(coefficients.iter().sum::<i64>(), 1);
            let first = vec![side * sign; order];
            let body = fixed(order as i64, &first, 33, &vec![0; 8 - order]);
            let (left, right) = if sign > 0 {
                (i32::MAX, i32::MIN)
            } else {
                (i32::MIN, i32::MAX)
            };
            let other = constant(i64::from(left), 32);
            let mut stream = Stream::stereo(vec![Frame::stereo(8, 0b1000, other, body).any_depth()]);
            stream.bits = 32;
            let whole = read(&stream.bytes()).unwrap();
            assert_eq!(whole.channels, [vec![left; 8], vec![right; 8]], "order {order}");
        }
    }
}

/// Each fixed predictor, against its formula (9.2.5).
#[test]
fn every_fixed_order() {
    let samples: Vec<i64> = vec![3, -7, 20, 21, -300, 4000, 12, 0, -1];
    let coefficients: [&[i64]; 5] = [&[], &[1], &[2, -1], &[3, -3, 1], &[4, -6, 4, -1]];
    for (order, coefficients) in coefficients.iter().enumerate() {
        let residual: Vec<i64> = (order..samples.len())
            .map(|n| samples[n] - (0..order).map(|k| coefficients[k] * samples[n - 1 - k]).sum::<i64>())
            .collect();
        let body = fixed(order as i64, &samples[..order], 16, &residual);
        assert_eq!(
            mono(16, 9, body).iter().map(|s| i64::from(*s)).collect::<Vec<_>>(),
            samples,
            "order {order}"
        );
    }
}

/// A linear predictor with every order up to 32, every precision up to 15, and
/// every shift up to 15 (9.2.6).
#[test]
fn every_linear_order() {
    for order in 1..=32_usize {
        for precision in [1, 2, 5, 14, 15_u32] {
            for shift in [0, 1, 7, 15_u32] {
                let top = (1_i64 << (precision - 1)) - 1;
                let coefficients: Vec<i64> = (0..order as i64)
                    .map(|k| {
                        if precision == 1 {
                            -(k % 2)
                        } else {
                            (k * 37 + 11) % (2 * top + 2) - top - 1
                        }
                    })
                    .collect();
                let samples: Vec<i64> = (0..40).map(|n: i64| (n * n * 31 + n * 7) % 401 - 200).collect();
                let mut bits = samples[..order]
                    .iter()
                    .fold(subframe(31 + order as i64), |bits, sample| bits.put(*sample, 16));
                bits = bits.put(i64::from(precision) - 1, 4).put(i64::from(shift), 5);
                bits = coefficients
                    .iter()
                    .fold(bits, |bits, coefficient| bits.put(*coefficient, precision));
                bits = bits.put(0, 2).put(0, 4).put(0b1111, 4).put(31, 5);
                for n in order..40 {
                    let sum: i64 = (0..order).map(|k| coefficients[k] * samples[n - 1 - k]).sum();
                    bits = bits.put(samples[n] - (sum >> shift), 31);
                }
                let read: Vec<i64> = mono(16, 40, bits).iter().map(|sample| i64::from(*sample)).collect();
                assert_eq!(read, samples, "order {order}, precision {precision}, shift {shift}");
            }
        }
    }
}

/// The largest sum that a predictor can make: 32 coefficients of 15 bits and 32
/// side samples of 33 bits, all at their ends (A.3).
#[test]
fn the_largest_prediction() {
    for (coefficient, side) in [(-(1_i64 << 14), -(1_i64 << 32) + 1), (-(1 << 14), (1 << 32) - 1)] {
        let mut bits = (0..32).fold(subframe(63), |bits, _| bits.put(side, 33));
        bits = bits.put(14, 4).put(15, 5);
        bits = (0..32).fold(bits, |bits, _| bits.put(coefficient, 15));
        bits = bits.put(0, 2).put(0, 4).put(0b1111, 4).put(0, 5);
        let left = if side > 0 { i32::MAX } else { i32::MIN };
        let mut stream = Stream::stereo(vec![
            Frame::stereo(33, 0b1000, constant(i64::from(left), 32), bits).any_depth(),
        ]);
        stream.bits = 32;
        // The sum is far past 33 bits, so the sample is refused and not wrapped.
        let error = read(&stream.bytes()).unwrap_err();
        assert_eq!(error.to_string(), "a sample is too large");
    }
}

/// A residual in Rice codes, with each parameter of both methods (9.2.7).
#[test]
fn every_rice_parameter() {
    for (method, width, last) in [(0, 4, 14), (1, 5, 30)] {
        for parameter in 0..=last {
            let samples = [0, 1, -1, 2, -2, 3, -3, 17, -18];
            let mut bits = subframe(8).put(method, 2).put(0, 4).put(i64::from(parameter), width);
            bits = samples
                .iter()
                .fold(bits, |bits, residual| bits.and(&rice(*residual, parameter)));
            let expected: Vec<i32> = samples.iter().map(|sample| *sample as i32).collect();
            assert_eq!(mono(16, 9, bits), expected, "method {method}, parameter {parameter}");
        }
    }
}

/// The largest residuals of 32 bits (9.2.7.3).
#[test]
fn the_largest_residuals() {
    let top = i64::from(i32::MAX);
    let samples = [top, -top, 0];
    let mut bits = subframe(8).put(1, 2).put(0, 4).put(30, 5);
    bits = samples
        .iter()
        .fold(bits, |bits, residual| bits.and(&rice(*residual, 30)));
    assert_eq!(mono(32, 3, bits), [i32::MAX, -i32::MAX, 0]);
}

/// Escaped partitions of every width, both methods, 0 bits and 31 (9.2.7.1).
#[test]
fn every_escape_width() {
    for (method, width, escape) in [(0, 4, 0b1111), (1, 5, 0b1_1111)] {
        for bits_each in 0..=31_u32 {
            let top = if bits_each == 0 {
                0
            } else {
                (1_i64 << (bits_each - 1)) - 1
            };
            let low = if bits_each == 0 { 0 } else { -top - 1 };
            let samples = [top, low, 0, top];
            let mut bits = subframe(8)
                .put(method, 2)
                .put(0, 4)
                .put(escape, width)
                .put(i64::from(bits_each), 5);
            bits = samples
                .iter()
                .fold(bits, |bits, residual| bits.put(*residual, bits_each));
            let expected: Vec<i32> = samples.iter().map(|sample| *sample as i32).collect();
            assert_eq!(mono(32, 4, bits), expected, "method {method}, {bits_each} bits");
        }
    }
}

/// Partitions of mixed kinds, down to one sample each. The first one is shorter
/// by the predictor's order (9.2.7).
#[test]
fn mixed_partitions() {
    // 16 samples in 4 partitions, after a predictor of order 1.
    let mut bits = subframe(9).put(100, 16).put(0, 2).put(2, 4);
    bits = bits.put(0, 4);
    for _ in 0..3 {
        bits = bits.and(&rice(1, 0));
    }
    bits = bits.put(0b1111, 4).put(0, 5);
    bits = bits.put(3, 4);
    for _ in 0..4 {
        bits = bits.and(&rice(-5, 3));
    }
    bits = bits.put(0b1111, 4).put(3, 5);
    for _ in 0..4 {
        bits = bits.put(-1, 3);
    }
    let expected = [100, 101, 102, 103, 103, 103, 103, 103, 98, 93, 88, 83, 82, 81, 80, 79];
    assert_eq!(mono(16, 16, bits), expected);
    // As many partitions as samples: 2^4 for 16.
    let mut bits = subframe(8).put(0, 2).put(4, 4);
    for residual in 0..16 {
        bits = bits.put(2, 4).and(&rice(residual, 2));
    }
    assert_eq!(mono(16, 16, bits), (0..16).collect::<Vec<i32>>());
}

/// One partition more than the order is enough: 4096 samples and order 4 take
/// partition order 9, which is the example of 9.2.7.
#[test]
fn the_smallest_partition() {
    let mut bits = (0..4).fold(subframe(12), |bits, _| bits.put(0, 16)).put(0, 2).put(9, 4);
    for _ in 0..512 {
        bits = bits.put(0b1111, 4).put(0, 5);
    }
    let mut frame = Frame::mono(1, bits);
    frame.size_code = 0b1100;
    frame.uncommon = Vec::new();
    assert_eq!(
        read(&Stream::mono(vec![frame]).bytes()).unwrap().channels,
        [vec![0; 4096]]
    );
}

/// Wasted bits, up to all but one, with each kind of subframe (9.2.2).
#[test]
fn every_count_of_wasted_bits() {
    for wasted in 1..16_u32 {
        let header = |kind| Bits::default().put(kind, 7).put(1, 1).unary(wasted as usize - 1);
        let depth = 16 - wasted;
        let low = -(1_i64 << (depth - 1));
        let expected = vec![(low << wasted) as i32; 3];
        assert_eq!(mono(16, 3, header(0).put(low, depth)), expected, "{wasted}");
        let body = (0..3).fold(header(1), |bits, _| bits.put(low, depth));
        assert_eq!(mono(16, 3, body), expected, "{wasted}");
        let body = header(9).put(low, depth).put(0, 2).put(0, 4).put(0b1111, 4).put(0, 5);
        assert_eq!(mono(16, 3, body), expected, "{wasted}");
    }
}

/// Every block size that has a code, and uncommon ones of one and two bytes
/// (9.1.1 and 9.1.6).
#[test]
fn every_block_size() {
    let sizes = [
        (0b0001, vec![], 192),
        (0b0010, vec![], 576),
        (0b0011, vec![], 1152),
        (0b0100, vec![], 2304),
        (0b0101, vec![], 4608),
        (0b0110, vec![0], 1),
        (0b0110, vec![255], 256),
        (0b0111, vec![0, 0], 1),
        (0b0111, vec![0xff, 0xfe], 65_535),
        (0b1000, vec![], 256),
        (0b1001, vec![], 512),
        (0b1010, vec![], 1024),
        (0b1011, vec![], 2048),
        (0b1100, vec![], 4096),
        (0b1101, vec![], 8192),
        (0b1110, vec![], 16_384),
        (0b1111, vec![], 32_768),
    ];
    for (code, uncommon, size) in sizes {
        let mut frame = Frame::mono(1, constant(-7, 16));
        frame.size_code = code;
        frame.uncommon = uncommon;
        let mut stream = Stream::mono(vec![frame]);
        stream.largest = 65_535;
        stream.count = size;
        assert_eq!(
            read(&stream.bytes()).unwrap().channels,
            [vec![-7; size as usize]],
            "{code:04b}"
        );
    }
}

/// Blocks of sizes of their own, numbered by samples (9.1.5), up to numbers of
/// three bytes.
#[test]
fn variable_blocks() {
    let mut position = 0_usize;
    let mut frames = Vec::new();
    let mut expected = Vec::new();
    for (value, size) in [
        (1, 16),
        (2, 200),
        (3, 17),
        (4, 256),
        (5, 256),
        (6, 256),
        (7, 256),
        (8, 256),
        (9, 256),
        (10, 256),
        (11, 256),
        (12, 1),
    ] {
        let mut frame = Frame::mono(size, constant(value, 16));
        frame.is_variable = true;
        // The code of RFC 3629 is that of a character, up to 4 bytes.
        let character = char::from_u32(position as u32).unwrap();
        frame.number = character.to_string().into_bytes();
        frames.push(frame);
        expected.extend(vec![value as i32; size]);
        position += size;
    }
    assert!(position > 0x800);
    assert_eq!(read(&Stream::mono(frames).bytes()).unwrap().channels, [expected]);
}

/// Every rate, as codes and as numbers that follow (9.1.2 and 9.1.7).
#[test]
fn every_rate() {
    let rates = [
        (0b0000, vec![], 12_345),
        (0b0001, vec![], 88_200),
        (0b0010, vec![], 176_400),
        (0b0011, vec![], 192_000),
        (0b0100, vec![], 8_000),
        (0b0101, vec![], 16_000),
        (0b0110, vec![], 22_050),
        (0b0111, vec![], 24_000),
        (0b1000, vec![], 32_000),
        (0b1001, vec![], 44_100),
        (0b1010, vec![], 48_000),
        (0b1011, vec![], 96_000),
        (0b1100, vec![7], 7_000),
        (0b1101, vec![0x30, 0x39], 12_345),
        (0b1110, vec![0x96, 0], 384_000),
    ];
    for (code, follows, rate) in rates {
        let mut frame = Frame::mono(2, constant(1, 16));
        frame.rate_code = code;
        frame.uncommon.extend(follows);
        let mut stream = Stream::mono(vec![frame]);
        stream.rate = rate;
        assert_eq!(
            i64::from(read(&stream.bytes()).unwrap().sample_rate),
            rate,
            "{code:04b}"
        );
    }
}

/// Every metadata block but streaminfo is passed, also reserved ones and empty
/// ones, and comments are kept (8).
#[test]
fn metadata_is_passed() {
    let text: &[&[u8]] = &[
        b"TITLE=One=two",
        b"title=three",
        b"no name",
        b"=empty name",
        b"EMPTY=",
        b"BAD=\xff",
        "N\u{e4}me=x".as_bytes(),
    ];
    let mut stream = Stream::mono(vec![Frame::mono(1, constant(5, 16))]);
    stream.blocks = vec![
        (1, vec![0; 100_000]),
        (2, vec![1; 8]),
        (3, vec![2; 18]),
        (5, vec![]),
        (6, vec![3; 20_000]),
        (4, comments(text)),
        (7, vec![9; 3]),
        (126, vec![9; 3]),
    ];
    let bytes = stream.bytes();
    assert_eq!(read(&bytes).unwrap().channels, [[5]]);
    let reader = Reader::new(bytes.as_slice()).unwrap();
    let own = |name: &str, text: &str| (name.to_owned(), text.to_owned());
    let expected = [own("TITLE", "One=two"), own("title", "three"), own("EMPTY", "")];
    assert_eq!(reader.tags().comments, expected);
    assert_eq!(reader.tags().get("TiTlE"), Some("One=two"));
    // Comments may be followed by bytes that nothing describes.
    let mut data = comments(&[b"A=b"]);
    data.extend([1, 2, 3]);
    stream.blocks = vec![(4, data)];
    let bytes = stream.bytes();
    assert_eq!(read(&bytes).unwrap().channels, [[5]]);
}

/// Only 256 comments and 64 KB of them are kept. The rest is passed.
#[test]
fn comments_have_limits() {
    let comment: &[u8] = b"A=b";
    let mut stream = Stream::mono(vec![Frame::mono(1, constant(5, 16))]);
    stream.blocks = vec![(4, comments(&vec![comment; 100_000]))];
    let bytes = stream.bytes();
    assert_eq!(Reader::new(bytes.as_slice()).unwrap().tags().comments.len(), 256);
    assert_eq!(read(&bytes).unwrap().channels, [[5]]);
    let long = [b"L=".to_vec(), vec![b'x'; 65_534]].concat();
    let longer = [b"M=".to_vec(), vec![b'x'; 65_535]].concat();
    for (fields, expected) in [
        (vec![longer.as_slice(), comment], vec!["A"]),
        (vec![&long, comment], vec!["L"]),
    ] {
        stream.blocks = vec![(4, comments(&fields))];
        let bytes = stream.bytes();
        let reader = Reader::new(bytes.as_slice()).unwrap();
        let names: Vec<&str> = reader.tags().comments.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, expected);
    }
}

/// A stream may leave out its length and its MD5 (8.2). Then neither is
/// checked, and the header says so.
#[test]
fn unknown_length_and_checksum() {
    let stream = Stream::mono(vec![
        Frame::mono(16, constant(1, 16)),
        Frame::mono(3, constant(2, 16)).numbered(1),
    ]);
    let bytes = stream.bytes();
    let header = Header::read(bytes.as_slice()).unwrap();
    assert_eq!((header.frames, header.md5), (None, None));
    assert_eq!(read(&bytes).unwrap().channels[0].len(), 19);
    // No frame at all is a stream of no samples.
    let empty = Stream::mono(Vec::new()).bytes();
    assert_eq!(read(&empty).unwrap().channels, [Vec::<i32>::new()]);
}
