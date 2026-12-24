use super::*;
use kudelma_test::TempDir;
use std::cell::Cell;
use std::io::Cursor;

/// More bytes than one chunk, with no pattern of the chunk's length.
fn bytes() -> Vec<u8> {
    (0..CHUNK * 2 + 7).map(|i| (i * 7 % 251) as u8).collect()
}

/// A file that is read from its start, and then from its start again, has the
/// digest of all its bytes, also of those after the last that were read.
#[test]
fn a_file_read_in_part_is_digested_whole() {
    let dir = TempDir::new("digest");
    let path = dir.path().join("a.flac");
    std::fs::write(&path, bytes()).unwrap();
    let file = File::open(&path).unwrap();
    let digesting = Digesting::default();
    let mut start = [0; 4];
    let mut tap = digesting.tap(&file);
    tap.read_exact(&mut start).unwrap();
    tap.rewind().unwrap();
    let mut more = [0; 100];
    tap.read_exact(&mut more).unwrap();
    assert_eq!(more[..4], start);
    let digest = digesting.finish(&file, bytes().len() as u64, &|| false).unwrap();
    assert_eq!(digest, Some(Digest::of(&bytes())));
}

/// Passed over bytes leave no digest, and a stop ends the reading.
#[test]
fn a_gap_leaves_no_digest() {
    let dir = TempDir::new("digest");
    let path = dir.path().join("a.flac");
    std::fs::write(&path, bytes()).unwrap();
    let file = File::open(&path).unwrap();
    let digesting = Digesting::default();
    let mut tap = digesting.tap(&file);
    tap.seek(SeekFrom::Start(10)).unwrap();
    tap.read_exact(&mut [0; 4]).unwrap();
    assert_eq!(digesting.finish(&file, bytes().len() as u64, &|| false).unwrap(), None);
    let stopped = Digesting::default().finish(&file, bytes().len() as u64, &|| true);
    assert_eq!(stopped.unwrap_err(), LoadError::Stopped);
}

/// A file that is too large, or has another size by now, has no digest, and it is
/// not read to its end.
#[test]
fn a_file_of_another_size_has_no_digest() {
    let dir = TempDir::new("digest");
    let path = dir.path().join("a.flac");
    std::fs::write(&path, bytes()).unwrap();
    let file = File::open(&path).unwrap();
    let asked = Cell::new(0);
    let stop = || {
        asked.set(asked.get() + 1);
        false
    };
    for (size, asks) in [(MOST + 1, 0), (1, 1), (bytes().len() as u64 + 1, 4)] {
        asked.set(0);
        assert_eq!(Digesting::default().finish(&file, size, &stop).unwrap(), None);
        assert_eq!(asked.get(), asks, "{size}");
    }
}

/// A copy has the bytes of the digest, or is refused: with one byte changed, one
/// less, one more, or when it cannot be read.
#[test]
fn a_copy_is_the_same_or_refused() {
    /// A source that cannot be read.
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }
    let digest = Digest::of(&bytes());
    let copy = |bytes: Vec<u8>| {
        let mut out = Vec::new();
        copy_same(&mut Cursor::new(bytes), &mut out, &digest, &|| false).map(|()| out)
    };
    assert_eq!(copy(bytes()).unwrap(), bytes());
    let mut changed = bytes();
    changed[CHUNK] ^= 1;
    let mut less = bytes();
    less.pop();
    let more = [bytes(), vec![0; CHUNK]].concat();
    for other in [changed, less, more] {
        assert!(matches!(copy(other), Err(CopyError::Changed)));
    }
    let broken = copy_same(&mut Broken, &mut Vec::new(), &digest, &|| false);
    assert!(matches!(broken, Err(CopyError::Changed)));
}

/// A copy stops between two chunks, and a disk with no room is a reason of its
/// own.
#[test]
fn a_copy_stops_and_says_what_the_disk_says() {
    let digest = Digest::of(&bytes());
    let asked = Cell::new(0);
    let stop = || asked.replace(asked.get() + 1) == 1;
    let mut out = Vec::new();
    let stopped = copy_same(&mut Cursor::new(bytes()), &mut out, &digest, &stop);
    assert!(matches!(stopped, Err(CopyError::Stopped)));
    assert!(!out.is_empty() && out.len() < bytes().len());
    let mut small = [0; 10];
    let full = copy_same(&mut Cursor::new(bytes()), &mut &mut small[..], &digest, &|| false);
    assert!(matches!(full, Err(CopyError::Write(_))));
}
