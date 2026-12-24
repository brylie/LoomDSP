# kudelma-codecs

Readers and writers for audio file formats, from [Kudelma](https://github.com/brylie/Kudelma). Bytes go in and samples come out, and back. It is safe Rust with no dependencies, and it knows no files, threads, clock, or window. It reads and writes FLAC, and reads WAV. Not published yet, and the API can change until it is.

```rust
use kudelma_codecs::flac::{Format, Reader, Writer};

let format = Format { sample_rate: 48_000, channels: 1, bits: 16 };
let mut writer = Writer::new(format)?;
writer.write(&[&[0, 1200, -1200, 0]])?;
let stream = writer.finish()?;

let mut reader = Reader::new(stream.as_slice())?;
let mut samples = Vec::new();
while let Some(block) = reader.next_block()? {
    samples.extend_from_slice(block.channel(0).unwrap_or(&[]));
}
// Only here, after the last block, are the samples known to be good.
assert_eq!(samples, [0, 1200, -1200, 0]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## What you must do as a caller

- **Open the file**, and give the reader any `std::io::Read`.
- **Keep nothing until the end.** The checksum over all samples comes last, so a stream can turn out bad after many good blocks. The samples are good only when `next_block` gives `Ok(None)`.
- **Cancel through your source.** `Reader::new` passes over everything in front of the audio, up to 1,024 blocks of 16 MB, before you get control back. Let your own `Read` give an error to stop it there. After that, stop between blocks.
- **Limit what you keep.** The reader holds at most 2 MB whatever a stream claims. A small file can still hold hours of silence, so stop when you have enough: the reader works one block at a time. Never ask for memory by `Header::frames`. It is a claim.
- **Do not trust the text.** A comment is what a stranger wrote. It is plain text, never markup. It may hold line ends, control characters, and marks that turn the direction of writing, so clean and cut it before you show or print it.
- **Scale.** Samples are whole numbers in the file's own range.

## Limits

For FLAC:

| | Reads | Writes |
|---|---|---|
| Channels | 1 or 2 | 1 or 2 |
| Bits | 4 to 32 | 16 or 24 |
| Sample rate | 1 to 1,048,575 Hz | the same |
| Text | 256 comments, 64 KB | the writer's name only |

The WAV reader takes 1 or 2 channels of 8, 16, 24, or 32 bits or of 32-bit floats, and gives whole numbers or floats as they stand. Its file must also be a `std::io::Seek`.

The FLAC reader does not read FLAC in Ogg or MP4, files with an ID3 tag in front, pictures, or cue sheets (they are passed over), and it does not seek.

## Sources

Written from published text only. No other FLAC program's source was read.

- M. van Beurden and A. Weaver, [RFC 9639, Free Lossless Audio Codec (FLAC)](https://www.rfc-editor.org/rfc/rfc9639), 2024. Comments in the code name its sections.
- F. Yergeau, [RFC 3629, UTF-8](https://www.rfc-editor.org/rfc/rfc3629), 2003, for the numbers in frame headers.
- R. Rivest, [RFC 1321, The MD5 Message-Digest Algorithm](https://www.rfc-editor.org/rfc/rfc1321), 1992. MD5 finds damage here. It proves nothing about who made a file.
- Microsoft and IBM, "Multimedia Programming Interface and Data Specifications 1.0", 1991, and Microsoft's documents on `WAVEFORMATEX` and `WAVEFORMATEXTENSIBLE`, for WAV.
- J. Makhoul, "Linear Prediction: A Tutorial Review", Proceedings of the IEEE, 63(4), 1975, for the predictor that the writer chooses.

The rules with a test for each are in [the specification](https://github.com/brylie/Kudelma/blob/main/docs/design/audio-codecs.md). [How FLAC works](https://github.com/brylie/Kudelma/blob/main/docs/learn/how-flac-works.md) explains the ideas.
