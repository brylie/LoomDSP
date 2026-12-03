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

/// A `fmt ` chunk of these fields.
fn format(tag: u16, channels: u16, rate: u32, align: u16, bits: u16) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend(tag.to_le_bytes());
    body.extend(channels.to_le_bytes());
    body.extend(rate.to_le_bytes());
    body.extend((rate * u32::from(align)).to_le_bytes());
    body.extend(align.to_le_bytes());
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

/// Reads a whole file.
fn read_all(bytes: &[u8]) -> Result<Vec<Vec<f32>>, LoadError> {
    let mut file = Cursor::new(bytes);
    let header = header(&mut file, bytes.len() as u64)?;
    decode(&mut file, &header, header.frames as usize, 2, &|| false).map(|(channels, _)| channels)
}

/// Each format reads its lowest, middle, and highest value at the right level.
#[test]
fn every_format_is_read() {
    let read = |tag, bits: u16, data: &[u8]| {
        let file = wav(&[format(tag, 1, 48_000, bits / 8, bits), chunk(b"data", data)]);
        read_all(&file).unwrap().remove(0)
    };
    assert_eq!(read(1, 8, &[0, 128, 255]), [-1.0, 0.0, 127.0 / 128.0]);
    assert_eq!(read(1, 16, &[0, 0x80, 0, 0, 0, 0x40]), [-1.0, 0.0, 0.5]);
    assert_eq!(read(1, 24, &[0, 0, 0x80, 0, 0, 0, 0, 0, 0x40]), [-1.0, 0.0, 0.5]);
    assert_eq!(read(1, 32, &[0, 0, 0, 0x80, 0, 0, 0, 0x40]), [-1.0, 0.5]);
    let float: Vec<u8> = [-1.5_f32, 0.25].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(read(3, 32, &float), [-1.5, 0.25]);
}

/// The longer header that `WAVEFORMATEXTENSIBLE` is, as other tools write it.
#[test]
fn the_extensible_header_is_read() {
    let mut body = format(0xfffe, 2, 44_100, 8, 32)[8..].to_vec();
    body.extend([22, 0, 32, 0, 3, 0, 0, 0, 3, 0]);
    body.extend(SUBFORMAT_END);
    let data: Vec<u8> = [0.5_f32, -0.5].iter().flat_map(|v| v.to_le_bytes()).collect();
    let file = wav(&[chunk(b"fmt ", &body), chunk(b"data", &data)]);
    assert_eq!(read_all(&file).unwrap(), [[0.5], [-0.5]]);
    body[30] ^= 1;
    let other = wav(&[chunk(b"fmt ", &body), chunk(b"data", &data)]);
    assert_eq!(read_all(&other), Err(LoadError::NotWav));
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
    ]);
    assert_eq!(read_all(&file).unwrap(), [[0.5]]);
    let mut huge = b"junk".to_vec();
    huge.extend(0xffff_fff0_u32.to_le_bytes());
    assert_eq!(read_all(&wav(&[huge, good, data])), Err(LoadError::Incomplete));
}

/// A file whose header says what cannot be is refused, with the reason a
/// player reads.
#[test]
fn bad_headers_are_refused() {
    let data = chunk(b"data", &[0; 16]);
    let refused = |fmt: Vec<u8>| read_all(&wav(&[fmt, data.clone()])).unwrap_err();
    assert_eq!(refused(format(1, 0, 48_000, 2, 16)), LoadError::Channels(0));
    assert_eq!(refused(format(1, 6, 48_000, 12, 16)), LoadError::Channels(6));
    assert_eq!(
        refused(format(1, 2, 48_000, 3, 16)),
        LoadError::NotWav,
        "wrong block_align"
    );
    assert_eq!(refused(format(1, 2, 48_000, 0, 16)), LoadError::NotWav);
    assert_eq!(refused(format(1, 1, 0, 2, 16)), LoadError::Rate);
    assert_eq!(refused(format(1, 1, 400_000, 2, 16)), LoadError::Rate);
    assert_eq!(refused(format(85, 1, 48_000, 2, 16)), LoadError::NotWav, "MP3 in a WAV");
    assert_eq!(refused(format(3, 1, 48_000, 8, 64)), LoadError::NotWav);
    assert_eq!(refused(chunk(b"fmt ", &[0; 8])), LoadError::NotWav);
    assert_eq!(read_all(b"RIFF"), Err(LoadError::NotWav));
    assert_eq!(read_all(b"not audio at all"), Err(LoadError::NotWav));
    assert_eq!(read_all(&wav(std::slice::from_ref(&data))), Err(LoadError::NotWav));
    assert_eq!(
        read_all(&wav(&[format(1, 1, 48_000, 2, 16)])),
        Err(LoadError::Incomplete)
    );
}

/// The header's length must be in the file: a file that was cut off, and the
/// length a live recording writes before it knows, are incomplete.
#[test]
fn a_cut_file_is_incomplete() {
    let good = format(1, 1, 48_000, 2, 16);
    let mut whole = wav(&[good.clone(), chunk(b"data", &[0; 64])]);
    whole.truncate(whole.len() - 1);
    assert_eq!(read_all(&whole), Err(LoadError::Incomplete));
    let mut endless = b"data".to_vec();
    endless.extend([0xff; 4]);
    endless.extend([0; 64]);
    assert_eq!(read_all(&wav(&[good.clone(), endless])), Err(LoadError::Incomplete));
    assert_eq!(read_all(&wav(&[good, chunk(b"data", &[0])])), Err(LoadError::Empty));
}

/// Reading stops where the caller says, and gives up when asked.
#[test]
fn reading_is_bounded_and_can_stop() {
    let bytes = wav(&[format(1, 1, 48_000, 1, 8), chunk(b"data", &[128; 100_000])]);
    let mut file = Cursor::new(&bytes);
    let header = header(&mut file, bytes.len() as u64).unwrap();
    assert_eq!(decode(&mut file, &header, 10, 1, &|| false).unwrap().0[0].len(), 10);
    assert_eq!(
        decode(&mut file, &header, 100_000, 1, &|| true),
        Err(LoadError::Stopped)
    );
}

/// Stereo for a mono slot is averaged as it is read, each side made safe first,
/// and only one channel of memory is asked for.
#[test]
fn stereo_is_averaged_as_it_is_read() {
    let sides = [0.5, 0.25, f32::NAN, 0.5, 4_000.0, 0.0];
    let data: Vec<u8> = sides.iter().flat_map(|v| v.to_le_bytes()).collect();
    let bytes = wav(&[format(3, 2, 48_000, 8, 32), chunk(b"data", &data)]);
    let mut file = Cursor::new(&bytes);
    let header = header(&mut file, bytes.len() as u64).unwrap();
    let (channels, cleaned) = decode(&mut file, &header, 3, 1, &|| false).unwrap();
    assert_eq!(channels, [[0.375, 0.25, 500.0]]);
    assert_eq!(channels[0].capacity(), 3);
    assert_eq!((cleaned.silenced, cleaned.limited), (1, 1));
}

/// A file of random bytes, and a good one with bytes changed, never panics.
#[test]
fn strange_bytes_are_safe() {
    let good = wav(&[format(1, 2, 48_000, 4, 16), chunk(b"data", &[0; 64])]);
    let mut seed = 1_u32;
    for _ in 0..5_000 {
        let mut bytes = good.clone();
        for _ in 0..3 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let at = (seed >> 8) as usize % bytes.len();
            bytes[at] = seed as u8;
        }
        let _ = read_all(&bytes);
    }
}
