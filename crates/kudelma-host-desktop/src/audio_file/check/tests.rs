use super::*;
use crate::audio_file::{FILES, ORIGINALS};
use kudelma_codecs::flac::{Format, Writer};
use kudelma_test::TempDir;
use std::cell::Cell;
use std::fs;
use std::io::{self, Cursor, SeekFrom};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A mono FLAC file of 16 bits with this many frames, of noise: each takes about
/// two bytes.
fn flac(sample_rate: u32, frames: usize) -> Vec<u8> {
    let format = Format {
        sample_rate,
        channels: 1,
        bits: 16,
    };
    let mut writer = Writer::new(format).unwrap();
    let noise = (0..frames as u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 16) as i32 - 32_768);
    writer.write(&[&noise.collect::<Vec<i32>>()]).unwrap();
    writer.finish().unwrap()
}

/// The same file, stating `frames` frames: 36 bits.
fn claiming(mut file: Vec<u8>, frames: u64) -> Vec<u8> {
    let bytes = frames.to_be_bytes();
    file[21] = (file[21] & 0xf0) | (bytes[3] & 0x0f);
    file[22..26].copy_from_slice(&bytes[4..]);
    file
}

/// A file that counts the bytes read of it, and may panic when it is read.
struct Counted<'a> {
    file: Cursor<Vec<u8>>,
    read: &'a Cell<usize>,
    panics: bool,
}

impl Read for Counted<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        assert!(!self.panics, "a bug");
        let read = self.file.read(buffer)?;
        self.read.set(self.read.get() + read);
        Ok(read)
    }
}

impl Seek for Counted<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file.seek(to)
    }
}

/// What a check finds in a file, and how many bytes it read.
fn check(check: &mut AudioCheck, file: Vec<u8>, size: u64) -> (Result<(), LoadError>, usize) {
    let read = Cell::new(0);
    let file = Counted {
        file: Cursor::new(file),
        read: &read,
        panics: false,
    };
    let found = check.read_all(file, size).map(drop);
    (found, read.get())
}

/// A folder `Song.audio` with one file `a.flac`, which holds these bytes.
fn folder(bytes: &[u8]) -> TempDir {
    let dir = TempDir::new("audio-check");
    fs::create_dir(dir.path().join("Song.audio")).unwrap();
    fs::write(dir.path().join("Song.audio/a.flac"), bytes).unwrap();
    dir
}

/// Whether a file with these bytes is whole.
fn whole(bytes: &[u8]) -> bool {
    AudioCheck::default().is_whole(folder(bytes).path(), "Song.audio/a.flac")
}

/// A file that is missing, cut short, or damaged anywhere is not whole. Damage in
/// the checksum over all samples counts, which no frame's own tells.
#[test]
fn only_a_whole_file_has_audio() {
    let good = flac(8_000, 8_000);
    assert!(whole(&good));
    assert!(!whole(&good[..good.len() - 1]));
    let mut last = good.clone();
    *last.last_mut().unwrap() ^= 1;
    assert!(!whole(&last));
    let mut checksum = good.clone();
    checksum[30] ^= 1;
    assert!(!whole(&checksum));
    assert!(!whole(&claiming(good.clone(), 7_999)), "longer than it says");
    assert!(!whole(&claiming(good.clone(), 8_001)), "shorter than it says");
    let mut check = AudioCheck::default();
    assert!(!check.is_whole(Path::new("/x"), "Song.audio/a.flac"));
    assert!(!check.is_whole(folder(&good).path(), "../a.flac"));
}

/// A file that states more audio than fits in memory, or more than its bytes can
/// hold, is refused before any of its frames is read. There is no limit on length:
/// the memory for originals refuses a small file that states hours.
#[test]
fn a_claim_past_the_room_is_not_read() {
    let just_the_start = |claim: u64, size: Option<u64>, refused: LoadError| {
        let file = claiming(flac(8_000, 40_000), claim);
        let size = size.unwrap_or(file.len() as u64);
        let (found, read) = check(&mut AudioCheck::default(), file.clone(), size);
        assert_eq!(found, Err(refused));
        assert!(
            read <= 8_192 + 4 && (60_000..100_000).contains(&file.len()),
            "{read} bytes"
        );
    };
    // A file of less than 100 kB that states almost 9 hours of mono at 8 kHz: one
    // frame more than the memory for originals holds.
    let hours = ORIGINALS / 4 + 1;
    assert!(hours / 8_000 > 8 * 3_600);
    just_the_start(hours, None, LoadError::NoRoom(Limit::Memory));
    just_the_start((1 << 36) - 1, Some(4_000), LoadError::Incomplete);
    // At a high rate, less than an hour is more than fits in memory.
    let size = FILES;
    let file = claiming(flac(384_000, 40_000), 1_700 * 384_000);
    let (found, read) = check(&mut AudioCheck::default(), file, size);
    assert_eq!(found, Err(LoadError::NoRoom(Limit::Memory)));
    assert!(read <= 8_192 + 4, "{read} bytes");
    // A file that is itself too large is not read at all.
    let (found, read) = check(&mut AudioCheck::default(), flac(8_000, 100), FILES + 1);
    assert_eq!((found, read), (Err(LoadError::NoRoom(Limit::Files)), 0));
}

/// All files together have the room of one patch.
#[test]
fn the_files_share_one_room() {
    let file = flac(8_000, 8_000);
    let size = file.len() as u64;
    let mut memory = AudioCheck::default();
    memory.room.originals = 2 * 8_000 * 4 + 1;
    let mut bytes = AudioCheck::default();
    bytes.room.files = 2 * size + 1;
    for (room, refused) in [
        (&mut memory, LoadError::NoRoom(Limit::Memory)),
        (&mut bytes, LoadError::NoRoom(Limit::Files)),
    ] {
        let mut next = || check(room, file.clone(), size).0;
        assert_eq!([next(), next(), next()], [Ok(()), Ok(()), Err(refused)]);
    }
}

/// A file that many places name is read once, and takes its room once.
#[test]
fn a_file_is_read_once() {
    let dir = folder(&flac(8_000, 8_000));
    let mut check = AudioCheck::default();
    check.room.originals = 8_000 * 4;
    assert!(check.is_whole(dir.path(), "Song.audio/a.flac"));
    // It would be found missing if it were looked for again.
    fs::remove_file(dir.path().join("Song.audio/a.flac")).unwrap();
    for _ in 0..3 {
        assert!(check.is_whole(dir.path(), "Song.audio/a.flac"));
    }
    assert!(!check.is_whole(dir.path(), "Song.audio/b.flac"));
}

/// A check stops between two blocks once it is asked to, and the file it read is
/// not whole.
#[test]
fn a_check_stops_between_blocks() {
    let file = flac(8_000, 400_000);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let found = WholeAudio::default();
    let mut stopping = AudioCheck::filling(found.clone(), move || count.fetch_add(1, Ordering::Relaxed) >= 3);
    let size = file.len() as u64;
    let (result, read) = check(&mut stopping, file.clone(), size);
    assert!(result.is_err());
    assert!(read < file.len() / 4, "{read} bytes of {}", file.len());

    let dir = folder(&file);
    assert!(!stopping.is_whole(dir.path(), "Song.audio/a.flac"));
    assert_eq!(found.get(dir.path(), "Song.audio/a.flac"), Some(false));
}

/// Another thread reads what a check found so far. It knows nothing of a file that
/// the check did not see.
#[test]
fn what_was_found_is_seen_while_the_check_runs() {
    let dir = folder(&flac(8_000, 8));
    let found = WholeAudio::default();
    let mut check = AudioCheck::filling(found.clone(), || false);
    let before = found.so_far();
    assert!(check.is_whole(dir.path(), "Song.audio/a.flac"));
    assert!(!check.is_whole(dir.path(), "Song.audio/b.flac"));
    assert_eq!(found.get(dir.path(), "Song.audio/a.flac"), Some(true));
    assert_eq!(found.get(dir.path(), "Song.audio/b.flac"), Some(false));
    assert_eq!(found.get(dir.path(), "Song.audio/c.flac"), None);
    assert_eq!(found.get(Path::new("/x"), "Song.audio/a.flac"), None);
    assert_eq!(before.get(dir.path(), "Song.audio/a.flac"), None);
}

/// Another thread reads the list in the middle of a file: it has the file before,
/// nothing of this one, and does not wait for the check.
#[test]
fn the_list_is_read_in_the_middle_of_a_file() {
    let dir = folder(&flac(8_000, 8));
    fs::write(dir.path().join("Song.audio/b.flac"), flac(8_000, 400_000)).unwrap();
    let found = WholeAudio::default();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (list, base, notes) = (found.clone(), dir.path().to_path_buf(), Arc::clone(&seen));
    let look = move || {
        let (list, base) = (list.clone(), base.clone());
        let get = move || ["a", "b"].map(|name| list.so_far().get(&base, &format!("Song.audio/{name}.flac")));
        notes.lock().unwrap().push(std::thread::spawn(get).join().unwrap());
        false
    };
    let mut check = AudioCheck::filling(found.clone(), look);
    assert!(check.is_whole(dir.path(), "Song.audio/a.flac"));
    seen.lock().unwrap().clear();
    assert!(check.is_whole(dir.path(), "Song.audio/b.flac"));
    let seen = seen.lock().unwrap();
    assert!(seen.len() > 1, "asked between blocks");
    assert!(seen.iter().all(|now| *now == [Some(true), None]), "{seen:?}");
}

/// A bug in the reader is an answer, not a crash, and the next file is still
/// checked.
#[test]
fn a_panic_is_no_whole_file() {
    let mut check = AudioCheck::default();
    let read = Cell::new(0);
    let file = Counted {
        file: Cursor::new(flac(8_000, 8)),
        read: &read,
        panics: true,
    };
    let found = check.guarded_check("Song.audio/a.flac", |check| check.read_all(file, 100));
    assert!(found.is_none());
    let dir = folder(&flac(8_000, 8));
    assert!(check.is_whole(dir.path(), "Song.audio/a.flac"));
}

/// A whole file counts as whole only while it is as it was when the check read it.
#[test]
fn a_file_that_changes_is_whole_no_more() {
    let dir = folder(&flac(8_000, 8));
    let path = dir.path().join("Song.audio/a.flac");
    fs::write(dir.path().join("Song.audio/b.flac"), "fLaC").unwrap();
    let found = WholeAudio::default();
    let mut check = AudioCheck::filling(found.clone(), || false);
    assert!(!found.is_whole_still(dir.path(), "Song.audio/a.flac"), "not seen");
    assert!(check.is_whole(dir.path(), "Song.audio/a.flac"));
    assert!(!check.is_whole(dir.path(), "Song.audio/b.flac"));
    let is_whole = || found.is_whole_still(dir.path(), "Song.audio/a.flac");
    assert!(is_whole());
    assert!(!found.is_whole_still(dir.path(), "Song.audio/b.flac"));

    let bytes = fs::read(&path).unwrap();
    let time = fs::metadata(&path).unwrap().modified().unwrap();
    let set_time = |time| {
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(time)
            .unwrap()
    };
    set_time(time + std::time::Duration::from_secs(10));
    assert!(!is_whole(), "another time");
    set_time(time);
    assert!(is_whole());
    fs::write(&path, flac(8_000, 9)).unwrap();
    set_time(time);
    assert!(!is_whole(), "another size");
    fs::write(&path, bytes).unwrap();
    set_time(time);
    assert!(is_whole());
    fs::remove_file(&path).unwrap();
    assert!(!is_whole(), "gone");
}

/// What a look finds of a file that holds `bytes`.
fn looked(bytes: &[u8]) -> Seen {
    Seen::Audio(FileFacts::read_start(bytes, bytes.len() as u64).unwrap())
}

/// A file that the look saw with other facts than the check is not whole, even when
/// the check found it whole and it has not changed since.
#[test]
fn a_file_swapped_before_the_check_is_not_whole() {
    let dir = folder(&flac(9_000, 8));
    let found = WholeAudio::default();
    let mut check = AudioCheck::filling(found.clone(), || false);
    assert!(check.is_whole(dir.path(), "Song.audio/a.flac"));
    let then = looked(&flac(8_000, 8));
    assert!(!found.is_whole_as(dir.path(), "Song.audio/a.flac", then));
    let now = looked(&flac(9_000, 8));
    assert!(found.is_whole_as(dir.path(), "Song.audio/a.flac", now));
    assert!(
        found.is_whole_still(dir.path(), "Song.audio/a.flac"),
        "a restore has no look"
    );
}
