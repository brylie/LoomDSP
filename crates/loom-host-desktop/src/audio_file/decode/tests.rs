use super::*;
use std::io::Cursor;

/// A WAV file of one kind (1 for whole numbers, 3 for floats).
fn wav(kind: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Cursor<Vec<u8>> {
    let frame = channels * bits / 8;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((data.len() as u32 + 36).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(kind.to_le_bytes());
    bytes.extend(channels.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * u32::from(frame)).to_le_bytes());
    bytes.extend(frame.to_le_bytes());
    bytes.extend(bits.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend(data);
    Cursor::new(bytes)
}

/// The bytes of a 32-bit float file's audio.
fn floats(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Each kind reads its lowest, middle, and highest value at the right level.
#[test]
fn every_kind_is_read_at_its_level() {
    let read = |kind, bits: u16, data: &[u8]| {
        let mut reader = open(wav(kind, 1, 48_000, bits, data)).unwrap();
        let frames = reader.header().frames as usize;
        decode(&mut reader, frames, 1, &|| false).unwrap().0.remove(0)
    };
    assert_eq!(read(1, 8, &[0, 128, 255]), [-1.0, 0.0, 127.0 / 128.0]);
    assert_eq!(read(1, 16, &[0, 0x80, 0, 0, 0, 0x40]), [-1.0, 0.0, 0.5]);
    assert_eq!(read(1, 24, &[0, 0, 0x80, 0, 0, 0, 0, 0, 0x40]), [-1.0, 0.0, 0.5]);
    assert_eq!(read(1, 32, &[0, 0, 0, 0x80, 0, 0, 0, 0x40]), [-1.0, 0.5]);
    assert_eq!(read(3, 32, &floats(&[-1.5, 0.25])), [-1.5, 0.25]);
}

/// A file that is refused says why, as a player reads it.
#[test]
fn a_refused_file_says_why() {
    let refused = |source| open(source).map(|_| ()).unwrap_err();
    let data = [0; 24];
    assert_eq!(refused(wav(1, 6, 48_000, 16, &data)), LoadError::Channels(6));
    assert_eq!(refused(wav(1, 0, 48_000, 16, &data)), LoadError::Channels(0));
    assert_eq!(refused(wav(1, 1, 0, 16, &data)), LoadError::Rate);
    assert_eq!(refused(wav(1, 1, 7_999, 16, &data)), LoadError::Rate);
    assert_eq!(refused(wav(1, 1, 384_001, 16, &data)), LoadError::Rate);
    assert_eq!(refused(wav(85, 1, 48_000, 16, &data)), LoadError::NotWav, "MP3 in WAV");
    assert_eq!(refused(wav(3, 1, 48_000, 64, &data)), LoadError::NotWav);
    assert_eq!(refused(wav(1, 1, 48_000, 16, &[])), LoadError::Empty);
    assert_eq!(refused(Cursor::new(b"not audio".to_vec())), LoadError::NotWav);
    let mut cut = wav(1, 1, 48_000, 16, &data).into_inner();
    cut.pop();
    assert_eq!(refused(Cursor::new(cut)), LoadError::Incomplete);
    assert!(open(wav(1, 1, 8_000, 16, &data)).is_ok());
    assert!(open(wav(1, 1, 384_000, 16, &data)).is_ok());
}

/// Reading stops where the caller says, and gives up when asked.
#[test]
fn reading_is_bounded_and_can_stop() {
    let file = wav(1, 1, 48_000, 8, &[128; 100_000]);
    let read = |frames, stop: &dyn Fn() -> bool| {
        let mut reader = open(file.clone()).unwrap();
        decode(&mut reader, frames, 1, stop).map(|(channels, _)| channels[0].len())
    };
    assert_eq!(read(10, &|| false), Ok(10));
    assert_eq!(read(50_001, &|| false), Ok(50_001));
    assert_eq!(read(100_000, &|| true), Err(LoadError::Stopped));
}

/// Stereo for a mono slot is averaged as it is read, each side made safe first,
/// and only one channel of memory is asked for.
#[test]
fn stereo_is_averaged_as_it_is_read() {
    let data = floats(&[0.5, 0.25, f32::NAN, 0.5, 4_000.0, 0.0]);
    let mut reader = open(wav(3, 2, 48_000, 32, &data)).unwrap();
    let (channels, cleaned) = decode(&mut reader, 3, 1, &|| false).unwrap();
    assert_eq!(channels, [[0.375, 0.25, 500.0]]);
    assert_eq!(channels[0].capacity(), 3);
    assert_eq!((cleaned.silenced, cleaned.limited), (1, 1));
}
