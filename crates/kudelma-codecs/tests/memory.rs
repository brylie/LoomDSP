//! Reading needs little memory, whatever a stream claims. The test counts what
//! is allocated, so it is a binary of its own.

#[path = "support/build.rs"]
#[expect(dead_code, reason = "the other tests use the rest of it")]
mod build;

use build::{Frame, Stream, comments, constant, verbatim};
use kudelma_codecs::flac::Reader;
use kudelma_codecs::wav;
use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counts the bytes that are allocated.
struct Counting;

static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system's allocator with the same arguments,
// and the counters are atomic.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        MOST.fetch_max(now, Ordering::Relaxed);
        // SAFETY: the caller keeps the rules of `alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        NOW.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller keeps the rules of `dealloc`.
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Reads a source to its end or an error. Gives the frames, and the most bytes
/// that were allocated at once.
fn measure(source: impl Read) -> (u64, usize) {
    let before = NOW.load(Ordering::Relaxed);
    MOST.store(before, Ordering::Relaxed);
    let mut frames = 0;
    if let Ok(mut reader) = Reader::new(source) {
        while let Ok(Some(block)) = reader.next_block() {
            frames += block.frames() as u64;
        }
    }
    (frames, MOST.load(Ordering::Relaxed) - before)
}

/// What a reader may hold: the buffer, two channels of 65,535 samples as they
/// are read and as they are given, the comments, and what growing a list costs.
const MOST_BYTES: usize = 2_000_000;

/// An hour of silence, as the frames are asked for.
struct Silence {
    number: u32,
    end: u32,
    waiting: Vec<u8>,
}

impl Read for Silence {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.waiting.is_empty() && self.number < self.end {
            let mut frame = Frame::stereo(1, 0b0001, constant(0, 32), constant(0, 32)).any_depth();
            frame.size_code = 0b0111;
            frame.uncommon = vec![0xff, 0xfe];
            frame.number = char::from_u32(self.number).unwrap().to_string().into_bytes();
            self.waiting = frame.bytes();
            self.number += 1;
        }
        let count = buffer.len().min(self.waiting.len());
        buffer[..count].copy_from_slice(&self.waiting[..count]);
        self.waiting.drain(..count);
        Ok(count)
    }
}

/// A WAV file of 4 GB, and no such bytes anywhere: its start, and zeros.
struct Endless {
    start: Vec<u8>,
    at: u64,
}

/// The bytes of [`Endless`].
const ENDLESS: u64 = 4_000_000_000;

impl Read for Endless {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        for byte in buffer.iter_mut() {
            *byte = self.start.get(self.at as usize).copied().unwrap_or(0);
            self.at += 1;
        }
        Ok(buffer.len())
    }
}

impl Seek for Endless {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.at = match to {
            SeekFrom::Start(at) => at,
            SeekFrom::End(_) => ENDLESS,
            SeekFrom::Current(_) => self.at,
        };
        Ok(self.at)
    }
}

/// A WAV file that holds hours is read one block at a time.
fn wav_needs_little_memory() {
    let mut start = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0".to_vec();
    start.extend([3, 0, 2, 0, 0x80, 0xbb, 0, 0, 0, 0xdc, 5, 0, 8, 0, 32, 0]);
    start.extend(b"data");
    start.extend((ENDLESS as u32 - 44).to_le_bytes());
    let before = NOW.load(Ordering::Relaxed);
    MOST.store(before, Ordering::Relaxed);
    let mut reader = wav::Reader::new(Endless { start, at: 0 }).unwrap();
    assert!(reader.header().frames > 400_000_000);
    for _ in 0..10 {
        assert!(reader.next_block().unwrap().is_some());
    }
    let most = MOST.load(Ordering::Relaxed) - before;
    assert!(most < 100_000, "{most} bytes");
}

/// All in one test, as tests beside each other would share the counter.
#[test]
fn reading_needs_little_memory() {
    wav_needs_little_memory();
    // 16 MB of padding, and a picture of 16 MB that is not there.
    let mut stream = Stream::mono(vec![Frame::mono(16, constant(5, 16))]);
    stream.blocks = vec![(1, vec![0; 0xff_ffff])];
    let bytes = stream.bytes();
    let (frames, most) = measure(bytes.as_slice());
    assert!(frames == 16 && most < 100_000, "{frames} frames, {most} bytes");
    let (frames, most) = measure(&bytes[..100]);
    assert!(frames == 0 && most < 100_000, "{most} bytes");
    // A stream of 16 samples that claims 2^36 - 1.
    let mut stream = Stream::mono(vec![Frame::mono(16, constant(5, 16))]);
    stream.count = (1 << 36) - 1;
    stream.largest = 65_535;
    let (frames, most) = measure(stream.bytes().as_slice());
    assert!(frames == 16 && most < 100_000, "{frames} frames, {most} bytes");
    // A comment block of 16 MB: one comment, and millions.
    let one = vec![b'x'; 16_000_000];
    let empty: &[u8] = &[];
    for data in [comments(&[&one]), comments(&vec![empty; 4_000_000])] {
        let mut stream = Stream::mono(vec![Frame::mono(16, constant(5, 16))]);
        stream.blocks = vec![(4, data)];
        let bytes = stream.bytes();
        let (frames, most) = measure(bytes.as_slice());
        assert!(frames == 16 && most < 200_000, "{frames} frames, {most} bytes");
    }
    // A comment block that claims 4 billion comments and 4 GB in one.
    for (at, value) in [(8, u32::MAX), (0, u32::MAX), (12, u32::MAX)] {
        let mut data = comments(&[b"A=b"]);
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        let mut stream = Stream::mono(vec![]);
        stream.blocks = vec![(4, data)];
        let (_, most) = measure(stream.bytes().as_slice());
        assert!(most < 100_000, "{most} bytes");
    }
    // The largest blocks of samples that stand on their own, so the lists grow
    // one sample at a time.
    let samples: Vec<i64> = (0..65_535).collect();
    let mut frame = Frame::stereo(1, 0b0001, verbatim(&samples, 32), verbatim(&samples, 32)).any_depth();
    frame.size_code = 0b0111;
    frame.uncommon = vec![0xff, 0xfe];
    let mut stream = Stream::stereo(vec![frame.clone(), frame.numbered(1)]);
    stream.bits = 32;
    (stream.smallest, stream.largest) = (65_535, 65_535);
    // As many comments as are kept, in as many bytes.
    let comment = [b"A=".as_slice(), &[b'x'; 254]].concat();
    stream.blocks = vec![(4, comments(&vec![comment.as_slice(); 256]))];
    let bytes = stream.bytes();
    let (frames, most) = measure(bytes.as_slice());
    assert_eq!(frames, 2 * 65_535);
    println!("{most} bytes at most");
    assert!(most < MOST_BYTES, "{most} bytes");
    // A large block of one value and then a larger one of samples, with the same
    // comments. A list that had just the room of the first would double.
    let mut large = Frame::stereo(1, 0b0001, constant(0, 32), constant(0, 32)).any_depth();
    large.size_code = 0b0111;
    large.uncommon = vec![0xff, 0xfd];
    large.is_variable = true;
    let mut larger = Frame::stereo(1, 0b0001, verbatim(&samples, 32), verbatim(&samples, 32)).any_depth();
    larger.size_code = 0b0111;
    larger.uncommon = vec![0xff, 0xfe];
    larger.is_variable = true;
    larger.number = char::from_u32(65_534).unwrap().to_string().into_bytes();
    stream.frames = vec![large, larger];
    stream.smallest = 16;
    let bytes = stream.bytes();
    let (frames, most) = measure(bytes.as_slice());
    assert_eq!(frames, 65_534 + 65_535);
    println!("{most} bytes at most");
    assert!(most < MOST_BYTES, "{most} bytes");
    // An hour of silence in 55 KB, as 32-bit stereo in the largest blocks.
    let mut stream = Stream::stereo(Vec::new());
    stream.bits = 32;
    (stream.smallest, stream.largest) = (65_535, 65_535);
    let start = stream.bytes();
    let silence = Silence {
        number: 0,
        end: 2600,
        waiting: Vec::new(),
    };
    let (frames, most) = measure(start.as_slice().chain(silence));
    assert_eq!(frames, 2600 * 65_535);
    assert!(most < MOST_BYTES, "{most} bytes");
}
