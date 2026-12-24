//! How fast FLAC is written and read: ten seconds of a 24-bit stereo note at
//! 48 kHz. The goal is 100 times real time, so 100 ms each.

#[path = "../tests/support/signals.rs"]
#[expect(dead_code, reason = "the tests use the rest of it")]
mod signals;

use criterion::{Criterion, criterion_group, criterion_main};
use kudelma_codecs::flac::{Format, Reader, Writer};
use std::hint::black_box;

/// Writes the channels.
fn write(channels: &[&[i32]]) -> Vec<u8> {
    let format = Format {
        sample_rate: 48_000,
        channels: 2,
        bits: 24,
    };
    let mut writer = Writer::new(format).unwrap();
    writer.write(channels).unwrap();
    writer.finish().unwrap()
}

/// Reads a stream, and gives how many frames it holds.
fn read(stream: &[u8]) -> usize {
    let mut reader = Reader::new(stream).unwrap();
    let mut frames = 0;
    while let Some(block) = reader.next_block().unwrap() {
        frames += black_box(block).frames();
    }
    frames
}

/// Both directions.
fn flac(c: &mut Criterion) {
    let left = signals::note(480_000, 24, 1, 1.0);
    let right = signals::note(480_000, 24, 2, 1.002);
    let channels: [&[i32]; 2] = [&left, &right];
    let stream = write(&channels);
    c.bench_function("flac/write 10 s", |b| b.iter(|| write(black_box(&channels))));
    c.bench_function("flac/read 10 s", |b| b.iter(|| read(black_box(&stream))));
}

criterion_group!(benches, flac);
criterion_main!(benches);
