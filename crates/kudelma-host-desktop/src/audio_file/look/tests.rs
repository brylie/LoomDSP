use super::*;
use crate::audio_file::{Amounts, Load, load_named};
use kudelma_codecs::flac::{Format, Writer};
use kudelma_core::{BufferSpec, Scale};
use kudelma_patch::data::PatchData;
use kudelma_test::TempDir;
use std::cell::Cell;
use std::fs;
use std::io;

/// A FLAC file of 16 bits with this many frames of silence.
fn flac(sample_rate: u32, channels: u8, frames: usize) -> Vec<u8> {
    flac_of(0, sample_rate, channels, frames)
}

/// [`flac`], with this value for each sample.
fn flac_of(value: i32, sample_rate: u32, channels: u8, frames: usize) -> Vec<u8> {
    let format = Format {
        sample_rate,
        channels,
        bits: 16,
    };
    let mut writer = Writer::new(format).unwrap();
    let samples = vec![value; frames];
    writer.write(&vec![&samples[..]; channels.into()]).unwrap();
    writer.finish().unwrap()
}

/// The same file, stating `frames` frames.
fn claiming(mut file: Vec<u8>, frames: u64) -> Vec<u8> {
    let bytes = frames.to_be_bytes();
    file[21] = (file[21] & 0xf0) | (bytes[3] & 0x0f);
    file[22..26].copy_from_slice(&bytes[4..]);
    file
}

/// A patch in `base` that names these files.
fn patch(base: &Path, files: &[&str]) -> Patch {
    let modules: Vec<String> = (1..=files.len())
        .map(|id| format!("(id: {id}, kind: \"test.data@1\", data: {{\"audio\": Buffer(file: \"S.audio/a.flac\")}})"))
        .collect();
    let mut patch = Patch::from_ron(&format!("Patch(version: 1, modules: [{}])", modules.join(", "))).unwrap();
    let mut files = files.iter();
    patch.each_data(|_, _, entry| {
        if let PatchData::Buffer(buffer) = entry {
            buffer.file = (*files.next().unwrap()).to_string();
            buffer.base = Some(base.into());
        }
    });
    patch
}

/// The files that a patch in `base` names.
fn named(base: &Path, files: &[&str]) -> Named {
    let mut named = Named::default();
    named.add(&patch(base, files));
    named
}

/// A folder with these files in `Song.audio`.
fn folder(files: &[(&str, &[u8])]) -> TempDir {
    let dir = TempDir::new("audio-look");
    fs::create_dir(dir.path().join("Song.audio")).unwrap();
    for (name, bytes) in files {
        fs::write(dir.path().join("Song.audio").join(name), bytes).unwrap();
    }
    dir
}

/// A look gives the size of a file, and what its header says.
#[test]
fn a_look_gives_the_facts_of_a_file() {
    let bytes = flac(44_100, 2, 4_410);
    let dir = folder(&[("a.flac", &bytes)]);
    let named = named(dir.path(), &["Song.audio/a.flac", "Song.audio/b.flac"]);
    let looks = named.look(&Reading::of(&named), &|| false);
    let facts = FileFacts {
        size: bytes.len() as u64,
        rate: 44_100,
        channels: 2,
        bits: 16,
        frames: 4_410,
    };
    assert_eq!(looks.get(dir.path(), "Song.audio/a.flac"), Seen::Audio(facts));
    let Seen::Not { size: 0, why } = looks.get(dir.path(), "Song.audio/b.flac") else {
        panic!("a missing file was seen");
    };
    assert!(why.is_missing());
    // What was not looked at is missing too.
    assert_eq!(looks.get(dir.path(), "Song.audio/c.flac"), Seen::MISSING);
}

/// A file whose header alone shows that a load refuses it cannot be read: it has no
/// frames, states none, states more than its bytes can hold, or has a rate that no
/// audio has. Its size counts.
#[test]
fn a_header_that_a_load_refuses_cannot_be_read() {
    let good = flac(48_000, 1, 48_000);
    let mut three = good.clone();
    three[20] = (three[20] & 0xf1) | (2 << 1);
    let most = kudelma_codecs::flac::most_frames(good.len() as u64);
    let cases = [
        (claiming(good.clone(), 0), LoadError::NoLength),
        (claiming(good.clone(), most + 1), LoadError::Incomplete),
        (claiming(good.clone(), (1 << 36) - 1), LoadError::Incomplete),
        (flac(7_999, 1, 48_000), LoadError::Rate),
        (flac(384_001, 1, 48_000), LoadError::Rate),
        (three, LoadError::ManyChannels),
    ];
    for (bytes, why) in cases {
        let size = bytes.len() as u64;
        assert_eq!(FileFacts::read_start(&bytes[..], size), Err(why));
        let dir = folder(&[("a.flac", &bytes)]);
        let named = named(dir.path(), &["Song.audio/a.flac"]);
        let looks = named.look(&Reading::of(&named), &|| false);
        assert_eq!(looks.get(dir.path(), "Song.audio/a.flac"), Seen::Not { size, why });
    }
    for bytes in [&b"RIFF"[..], &[], &good[..41]] {
        assert!(FileFacts::read_start(bytes, 48_000).is_err());
    }
    assert!(FileFacts::read_start(&claiming(good.clone(), most)[..], good.len() as u64).is_ok());
}

/// A source that gives one byte at a time, and counts what it gave.
struct Slow<'a> {
    bytes: &'a [u8],
    given: &'a Cell<usize>,
}

impl Read for Slow<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let at = self.given.get();
        let (Some(place), Some(byte)) = (buffer.first_mut(), self.bytes.get(at)) else {
            return Ok(0);
        };
        *place = *byte;
        self.given.set(at + 1);
        Ok(1)
    }
}

/// A short read goes on, and no more than the header is read.
#[test]
fn a_short_read_goes_on() {
    let bytes = flac(48_000, 1, 48_000);
    let given = Cell::new(0);
    let source = Slow {
        bytes: &bytes,
        given: &given,
    };
    let facts = FileFacts::read_start(source, bytes.len() as u64).unwrap();
    assert_eq!(facts.frames, 48_000);
    assert_eq!(given.get(), 42);
}

/// Many places that name one file are one look at it. A patch that names none has
/// none. The folders are read in order.
#[test]
fn each_file_is_looked_at_once() {
    let (one, two) = (Path::new("/one"), Path::new("/two"));
    let mut all = named(two, &["Song.audio/a.flac", "Song.audio/b.flac", "Song.audio/a.flac"]);
    all.add(&patch(one, &["Song.audio/a.flac"]));
    assert_eq!(all.0[two].len(), 2);
    assert_eq!(all.folders().collect::<Vec<_>>(), [one, two]);
    let reading = Reading::of(&all);
    assert!(reading.is_in(one) && !reading.is_in(two));
    let stopped = Cell::new(0);
    let looks = all.look(&reading, &|| stopped.replace(stopped.get() + 1) >= 2);
    // It stops within one file, and knows where.
    assert_eq!(looks.seen.len(), 2);
    assert!(reading.is_in(two));
    assert!(named(one, &[]).is_empty());
}

/// A file that is not as it was seen is not decoded, also when it states less. A file
/// that was missing and comes back is not decoded either.
#[test]
fn only_what_was_seen_is_decoded() {
    let bytes = flac(48_000, 1, 48_000);
    let dir = folder(&[("a.flac", &bytes)]);
    let path = dir.path().join("Song.audio/a.flac");
    let named = named(dir.path(), &["Song.audio/a.flac"]);
    let seen = named
        .look(&Reading::of(&named), &|| false)
        .get(dir.path(), "Song.audio/a.flac");
    let file = AudioFile {
        file: "Song.audio/a.flac".to_string(),
        frame_length: None,
        slices: Vec::new(),
        scale: Scale::ONE,
        base: Some(dir.path().into()),
    };
    let load = Load {
        limits: BufferSpec {
            channels: 2,
            max_seconds: 2.0,
            frame_length: None,
            wavetable: false,
            files: true,
        },
        sample_rate: 48_000.0,
        room: Amounts::ALL,
        slices: Vec::new(),
        stop: &|| false,
    };
    let load_it = |seen: &Seen| load_named(&file, seen, &load).map(|loaded| loaded.buffer.frames());
    assert_eq!(load_it(&seen), Ok(48_000));
    assert!(load_it(&Seen::MISSING).unwrap_err().is_missing());
    for other in [
        flac(48_000, 1, 47_999),
        flac(48_000, 1, 48_001),
        flac(44_100, 1, 48_000),
        flac(48_000, 2, 48_000),
        [&bytes[..], &[0]].concat(),
        claiming(bytes.clone(), 40_000),
    ] {
        fs::write(&path, other).unwrap();
        assert_eq!(load_it(&seen), Err(LoadError::Changed));
    }
    // It takes the memory that was counted, so it is loaded.
    let other = flac_of(5, 48_000, 1, 48_000);
    assert_eq!((other.len(), other == bytes), (bytes.len(), false));
    fs::write(&path, other).unwrap();
    assert_eq!(load_it(&seen), Ok(48_000));
}

/// What the app wrote is known with no look, also under its next name.
#[test]
fn what_is_written_is_known() {
    let facts = FileFacts {
        size: 100,
        rate: 48_000,
        channels: 1,
        bits: 16,
        frames: 5,
    };
    let mut looks = Looks::default();
    assert!(looks.is_empty());
    looks.note("/x/Song.audio/a.flac".into(), facts);
    looks.alias(Path::new("/x/Song.audio/a.flac"), Path::new("/y/Song.audio/b.flac"));
    let mut all = Looks::default();
    all.add(&looks);
    for (base, file) in [("/x", "Song.audio/a.flac"), ("/y", "Song.audio/b.flac")] {
        assert_eq!(all.get(Path::new(base), file), Seen::Audio(facts));
    }
}
