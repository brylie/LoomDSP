//! Files that the `flac` tool wrote (see `files/README.md`). Our writer and our
//! reader could share a mistake. These files cannot.

use crate::support::{read, write};
use kudelma_codecs::flac::{Header, Reader};

/// A file: its bytes, rate, bits, channels, frames, and the MD5 of its samples.
struct File {
    bytes: &'static [u8],
    sample_rate: u32,
    bits: u8,
    channels: usize,
    frames: usize,
    md5: &'static str,
}

/// Every file, with the options of the tool.
macro_rules! files {
    ($($name:literal, $options:literal, $rate:literal, $bits:literal, $channels:literal, $frames:literal, $md5:literal;)*) => {
        [$((concat!($name, " (", $options, ")"), File {
            bytes: include_bytes!(concat!("files/", $name, ".flac")),
            sample_rate: $rate,
            bits: $bits,
            channels: $channels,
            frames: $frames,
            md5: $md5,
        })),*]
    };
}

const FILES: [(&str, File); 12] = files! {
    "level-0-mono-16", "-0", 44_100, 16, 1, 4500, "2f4acd7441c8eaf9d63af13ab39d59a6";
    "level-5-stereo-16", "-5", 48_000, 16, 2, 4500, "c247915a4ea84e5dfa7557e2a2c8cf33";
    "level-8-stereo-24", "-8 -e -p", 96_000, 24, 2, 3000, "6df0e9ddfb885b9e201b283ab58c522a";
    "mono-8", "-8", 22_050, 8, 1, 9000, "7882e67dae631b61d739463eec4cf842";
    "wasted-bits", "-5", 88_200, 24, 2, 3000, "2ced251a938cdcbdb4be94f3386f39db";
    "mono-32", "-8", 192_000, 32, 1, 2500, "9693d94b4ef0f0d2f8c876e2a2902d87";
    "stereo-32", "-8", 48_000, 32, 2, 1500, "1987a554a8e1a4fbf3694ee6bf78072b";
    "order-32", "--lax -l 32 -r 15 -b 8192 -m", 48_000, 16, 2, 4000, "9636fcc0af4f582e4c6d71fdcac4eacb";
    "small-blocks", "--lax -b 16 -l 0", 8_000, 16, 2, 1003, "74a57c5cb22bf07e5ae6d1a9fa3abee9";
    "tags", "-5 -P 500 -S 10x and three tags", 48_000, 16, 1, 1500, "e2cc88b6a3a9228d573e9da54c4aa54f";
    "three-samples", "-8", 11_025, 24, 2, 3, "dc315b82b30db1dba711ad2a52e3715f";
    "unknown-length", "-5 to a pipe", 48_000, 16, 1, 3000, "f2294d4ee7c9e0c689402adfaefb0aba";
};

/// The MD5 that a stream states, in hexadecimal.
fn md5(stream: &[u8]) -> Option<String> {
    let md5 = Header::read(stream).unwrap().md5?;
    Some(md5.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Every file is read, with the right samples. Reading checks them against the
/// MD5 in the file, and the test checks that against the one worked out before.
#[test]
fn every_file_is_read() {
    for (name, file) in FILES {
        let whole = read(file.bytes).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!((whole.sample_rate, whole.bits), (file.sample_rate, file.bits), "{name}");
        assert_eq!(whole.channels.len(), file.channels, "{name}");
        assert!(
            whole.channels.iter().all(|channel| channel.len() == file.frames),
            "{name}"
        );
        // The tool could not go back to state the MD5 in a pipe. What our
        // writer works out is the same number.
        let stated = md5(file.bytes).or_else(|| md5(&write(file.sample_rate, file.bits, &whole.channels)));
        assert_eq!(stated.as_deref(), Some(file.md5), "{name}");
    }
}

/// The tags of the file that has some.
#[test]
fn the_tags_are_read() {
    let (_, file) = &FILES[9];
    let reader = Reader::new(file.bytes).unwrap();
    assert_eq!(reader.tags().get("title"), Some("A note"));
    assert_eq!(reader.tags().get("artist"), Some("Zoë"));
    assert_eq!(reader.tags().get("licence"), None);
    assert_eq!(reader.tags().get("license"), Some("CC0-1.0"));
}

/// The file whose length is not known says so.
#[test]
fn the_unknown_length_is_unknown() {
    let (_, file) = &FILES[11];
    let header = Header::read(file.bytes).unwrap();
    assert_eq!((header.frames, header.md5), (None, None));
}
