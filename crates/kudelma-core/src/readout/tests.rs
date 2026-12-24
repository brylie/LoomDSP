use super::*;
use std::sync::Arc;

/// A new store reads all zeros and has nothing new.
#[test]
fn a_new_store_reads_zeros() {
    let store = ReadoutStore::new(4);
    assert!(!store.update());
    let mut out = [9; 4];
    store.read(&mut out);
    assert_eq!(out, [0; 4]);
}

/// A write is seen after one update, and only once.
#[test]
fn a_write_is_taken_once() {
    let store = ReadoutStore::new(3);
    store.publish(&[1, 2, 3]);
    assert!(store.update());
    let mut out = [0; 3];
    store.read(&mut out);
    assert_eq!(out, [1, 2, 3]);
    assert!(!store.update(), "nothing new until the next write");
    store.read(&mut out);
    assert_eq!(out, [1, 2, 3], "the reader keeps its buffer");
}

/// Of several writes between two reads, the reader gets the newest.
#[test]
fn the_reader_gets_the_newest_write() {
    let store = ReadoutStore::new(2);
    for n in 1..=5 {
        store.publish(&[n, n * 10]);
    }
    assert!(store.update());
    let mut out = [0; 2];
    store.read(&mut out);
    assert_eq!(out, [5, 50]);
}

/// Short writes leave zeros after them; long writes are cut.
#[test]
fn short_writes_clear_the_rest_and_long_ones_are_cut() {
    let store = ReadoutStore::new(3);
    store.publish(&[7, 7, 7]);
    store.update();
    store.publish(&[4]);
    store.update();
    let mut out = [0; 3];
    store.read(&mut out);
    assert_eq!(out, [4, 0, 0]);
    store.publish(&[1, 2, 3, 4, 5]);
    store.update();
    store.read(&mut out);
    assert_eq!(out, [1, 2, 3]);
}

/// The length is clamped to the limit.
#[test]
fn the_length_is_clamped() {
    assert_eq!(ReadoutStore::new(MAX_READOUT + 5).len(), MAX_READOUT);
    assert!(ReadoutStore::new(0).is_empty());
}

/// A reader on another thread never sees a torn write: every word of a
/// write is the same number, so a buffer with two numbers in it would be
/// half of one write and half of another.
#[test]
fn a_reader_on_another_thread_never_sees_a_torn_write() {
    const WORDS: usize = 256;
    const WRITES: u32 = 20_000;
    let store = Arc::new(ReadoutStore::new(WORDS));
    let writer = {
        let store = Arc::clone(&store);
        std::thread::spawn(move || {
            for n in 1..=WRITES {
                store.publish(&[n; WORDS]);
            }
        })
    };
    let mut out = [0u32; WORDS];
    let mut last = 0;
    while last < WRITES {
        if store.update() {
            store.read(&mut out);
            let first = out[0];
            assert!(out.iter().all(|&w| w == first), "torn write: {first} with others");
            assert!(first >= last, "writes arrive in order");
            last = first;
        }
    }
    writer.join().expect("the writer ends");
}
