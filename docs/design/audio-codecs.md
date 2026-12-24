# Audio Codecs Specification

How `kudelma-codecs` reads and writes audio file formats: what it takes, what it refuses, and what it promises about a bad file.

- **Kind:** living specification.
- **Status:** Implemented
- **Decision behind it:** [ADR-0061](../adr/0061-our-own-audio-codecs.md), with [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room).
- **Requirements:** FR-FILE-06, NFR-SEC-02, NFR-PORT-02, FR-SDK-06.
- **Background:** [How FLAC works](../learn/how-flac-works.md).
- **Issues:** [#50](https://github.com/brylie/LoomDSP/issues/50)
- **Code:** `crates/kudelma-codecs`.

A number in round brackets with no other name, such as (9.2.7), is a section of [RFC 9639](https://www.rfc-editor.org/rfc/rfc9639).

## The crate

1. **Bytes in and samples out, and back.** The crate knows no files, threads, clock, window, or patch. The caller opens the file, decides what to keep, and stops when it wants to. *Why:* the same code then works in the app, in a browser, and in a test.
2. **No dependency that reaches users, and no `unsafe`.** *Why:* the bytes come from strangers, so all code that touches them is ours and checked by the compiler. *Checked by:* `purity.rs`, and `forbid(unsafe_code)`.
3. **Nothing in it panics.** Lints refuse an index that may not be there, a sum that may overflow, a number that may be cut, and every `unwrap`, `expect`, and `panic!`. An exception is an `expect` on one item with its reason. There are these: the tables of the checksums, which the compiler works out while it builds, and one conversion from a float in the writer. The code that reads a stream has none. *Why:* a panic would end the app in the middle of a set. *Checked by:* clippy, `the_crate_denies_what_could_panic`, and the changed streams of `mutations.rs`.
4. **Clean room.** The sources are RFCs, published standards, and papers, named in the crate's README. Test files are made from our own sound. claxon reads what we write, in tests only, and its source is never read.
5. **One block at a time.** A reader gives a block and waits. *Why:* the caller can stop between blocks, so the crate needs no callback and no thread.

## FLAC: what the reader takes

| Item | Rule | Section | Test |
|---|---|---|---|
| Channels | 1 or 2. *Why:* Kudelma's cables carry mono and stereo. | ours | `stereo_with_32_bits`, `Fault::Channels` |
| Bits | 4 to 32 | 8.2 | `every_depth` |
| Sample rate | 1 to 1,048,575 Hz. The caller decides what it can play. | 8.2, 9.1.2, 9.1.7 | `every_rate` |
| Block size | 1 to 65,535, all of one size or each with its own | 8.2, 9.1.1, 9.1.6 | `every_block_size`, `variable_blocks` |
| Subframes | constant, verbatim, fixed orders 0 to 4, linear orders 1 to 32 | 9.2.1 to 9.2.6 | `every_fixed_order`, `every_linear_order`, `the_largest_prediction` |
| Wasted bits | as many as leave one bit | 9.2.2 | `every_count_of_wasted_bits` |
| Stereo | left and right, left and side, side and right, mid and side. A side channel has one bit more, so up to 33. | 4.2, 9.1.3, 9.2.3 | `every_stereo_layout_is_used`, `a_fixed_side_channel_at_its_extremes` |
| Residual | Rice parameters of 4 and 5 bits, and an escaped width of 0 to 31 bits | 9.2.7 to 9.2.7.3 | `every_rice_parameter`, `every_escape_width`, `the_largest_residuals`, `mixed_partitions`, `the_smallest_partition` |
| Number of frames | Stated, or 0 for "unknown" | 8.2 | `unknown_length_and_checksum`, `the_unknown_length_is_unknown` |
| Checksum of the samples | Stated, or all 0 for "unknown" | 8.2 | `unknown_length_and_checksum` |
| Comments | At most 256 and 65,536 bytes are kept. One that is not text, or has no name, is left out. The text is plain text, never markup, and a stranger wrote it: the caller cleans and cuts it before it is shown. | 8.6 | `comments_have_limits`, `the_tags_are_read` |
| Other metadata | Passed over: padding, application, seek table, cue sheet, picture, and the types with no meaning yet | 8.1, 8.3 to 8.5, 8.7, 8.8 | `metadata_is_passed` |
| Sizes of frames in bytes | Passed over. *Why:* they help a player that seeks, and nothing here depends on them. | 8.2 | `metadata_is_passed` |

**The start alone.** `Header::read` reads the first 42 bytes and nothing after them, so a caller can look at a file without reading it. `Header` is what the stream claims. *Checked by:* `the_header_alone`.

**What bytes can hold.** `most_frames` gives the most frames that a stream of so many bytes can hold, so a caller can refuse a claim before it takes memory. The smallest frame of the most samples, 65,535 (9.1.6), has 12 bytes. Its header has 8 (9.1): 2 with the sync code, 2 of codes, 1 of the coded number, 2 of the block size, and 1 of checksum. Its subframe has 8 bits of header (9.2.1) and one sample of at least 4 bits (9.2.3), filled to 2 bytes. Its checksum has 2 (9.3). *Checked by:* `the_smallest_frame_sets_the_bound`.

**The whole standard, by other hands.** The three examples of Appendix D are read to their last sample (`rfc_examples.rs`), and so are twelve files that the `flac` tool wrote (`foreign.rs`).

## FLAC: what the reader refuses

Each row is one `Fault`. `every_rule_refuses` takes streams for each row that break this rule and no other, with checksums that are right, and expects this name. `the_specification_lists_every_rule` compares this table with the code.

| Fault | What is refused | Section |
|---|---|---|
| `Signature` | Anything that does not start with `fLaC`: Ogg, or an ID3 tag in front | 6 |
| `NoStreaminfo` | A first metadata block that is not streaminfo | 8 |
| `SecondStreaminfo` | Streaminfo twice | 8.2 |
| `StreaminfoSize` | Streaminfo that is not 34 bytes | 8.2 |
| `BlockSizeRange` | Streaminfo with a block size below 16, or a smallest that is larger than the largest | 8.2 |
| `NotAudio` | A sample rate of 0 | 8.2 |
| `Channels` | More than 2 channels | ours |
| `BitDepth` | Fewer than 4 bits | 8.2 |
| `ForbiddenMetadata` | Metadata of type 127 | 8.1 |
| `ManyMetadata` | More than 1,024 metadata blocks | ours |
| `SecondComments` | Two comment blocks | 8.6 |
| `CommentLength` | A length that passes the end of its comment block | 8.6 |
| `Sync` | A frame that does not start with the sync code, and bytes after the last frame | 9.1 |
| `StrategyChanged` | A change between blocks of one size and blocks of their own size | 9.1 |
| `UnevenBlocks` | Blocks that differ in a stream with blocks of one size. The last one may be smaller. | 4.1 |
| `ReservedBlockSize` | Block size bits 0000 | 9.1.1 |
| `ForbiddenSampleRate` | Sample rate bits 1111 | 9.1.2 |
| `ReservedChannels` | Channels bits 1011 to 1111 | 9.1.3 |
| `ReservedBitDepth` | Bit depth bits 011 | 9.1.4 |
| `ReservedBit` | The reserved bit set | 9.1.4 |
| `CodedNumber` | A frame number that is not a whole code, is longer than needed (RFC 3629, 3), or has more than 31 bits | 9.1.5 |
| `WrongNumber` | A frame number or sample number that is not the next one | 9.1.5 |
| `HeaderChecksum` | A frame header with a wrong CRC-8 | 9.1.8 |
| `BlockTooLarge` | A block larger than streaminfo states, or of 65,536 | 9.1.6 |
| `BlockTooSmall` | A block that is not the last, and is smaller than 16 or than streaminfo states | 9.1.6 |
| `FormatChanged` | A frame that differs from streaminfo in rate, channels, or bits | 9 |
| `SubframeBit` | A subframe whose first bit is 1 | 9.2.1 |
| `ReservedSubframe` | A reserved subframe type | 9.2.1 |
| `WastedBits` | Wasted bits that leave no bit | 9.2.2 |
| `Precision` | Precision bits 1111. A precision of 15 bits, stored as 1110, is valid. | 9.2.6 |
| `NegativeShift` | A negative shift | 9.2.6 |
| `ReservedResidual` | Residual coding method 10 or 11 | 9.2.7 |
| `Partitions` | Partitions that do not divide the block, and a partition or a block that is not larger than the predictor order | 9.2.7 |
| `ResidualRange` | A residual that does not fit 32 bits, or is the lowest 32-bit value | 9.2.7.3 |
| `SampleRange` | A sample that does not fit its bits | 5 |
| `Filling` | Filling bits that are not 0 | 9.3 |
| `FrameChecksum` | A frame with a wrong CRC-16 | 9.3 |
| `ManySamples` | More samples than streaminfo states | 8.2 |
| `FewSamples` | Fewer samples than streaminfo states | 8.2 |
| `SampleChecksum` | Samples that do not match the MD5 in streaminfo | 8.2 |

**Stricter than the standard.** `Channels` and `ManyMetadata` are limits of our own. `NotAudio` refuses a rate of 0, which the standard allows for what is not audio (8.2). `FormatChanged` refuses a change that a decoder may choose to follow (9). `Signature` and `Sync` refuse an ID3 tag in front and bytes at the end, which some programs pass over. `UnevenBlocks` refuses blocks of different sizes that are not marked as such. Programs before July 2007 could write them, and the mark was added because a frame number then has two meanings (Appendix B.1). `CommentLength` refuses the whole file, its audio too, when only the comments are damaged. *Why:* a length there that is wrong means that the file is damaged or made to do harm, and then nothing in it is taken.

**A limit is not damage.** A caller can tell them apart: `Fault::is_own_limit` is true for `Channels` and `ManyMetadata`. *Checked by:* `own_limits_are_told_apart`. So the app can say "more than two channels" and not "damaged".

The standard lets a decoder stop at data that is not valid (5), and at a frame that differs from streaminfo (9). This one always stops. *Why:* a file that breaks a rule is damaged or made to do harm, and half of a sound is worse than a clear message.

## FLAC: what the reader promises

1. **A checksum comes before what it covers is used.** The CRC-8 is checked before a field of the frame header is used, and the CRC-16 before a sample of the frame is given. *Checked by:* `a_damaged_frame_gives_nothing`, `every_rule_refuses`.
2. **The samples are good only at the end.** The MD5 over all of them comes last. So the caller keeps nothing as final until `next_block` gives `Ok(None)`. *Checked by:* `every_rule_refuses` (`SampleChecksum`, `FewSamples`).
3. **After an error nothing more is read.** The next call says `Ended`. *Checked by:* `an_error_ends_the_stream`.
4. **A cut stream is an error** wherever it is cut. *Checked by:* `a_cut_stream_is_an_error`.
5. **At most 2 MB, whatever a stream claims.** A number in a stream never asks for more than one block's worth: lists grow as samples come, or take room for the one block that is being read, and a block ends at 65,535 samples in each of two channels. They are 8 bytes each while they are worked out, and 4 bytes each as they are given. A comment is checked against its block before it is read. *Checked by:* `reading_needs_little_memory`, which counts what is allocated.
6. **The work is in line with the bytes read and the samples given.** Bits are taken from a stream at most once for each bit it has and each sample it gives. Each sample is then worked out from at most 32 before it, and passed over a fixed number of times. *Checked by:* `work_is_bounded`, which counts how often bits are taken, not time. The second part has no test: the loops go over a block once. *Also checked by:* `changed_streams_take_bounded_work`, on 20,000 changed streams.
7. **A source that gives nothing ends.** "Interrupted" is tried again, at most 99 times in a row. "Would block" is given to the caller. *Checked by:* `sources_of_every_kind`.
8. **No bytes cause a panic.** The test changes good streams by a seed, 2,000 times in an ordinary run. More than half of the changed frames get right checksums again, to reach the code behind them, and the test counts that it was reached. Every changed stream that still reads to its end is also read by claxon, and when claxon reads it too, the samples are equal. It refuses 32 bits and escaped partitions, which other tests cover. `KUDELMA_CODECS_MUTATIONS=1000000 cargo test -p kudelma-codecs --test integration mutations` makes a long run, before each release. *Checked by:* `changed_streams_never_panic`, `random_bytes_never_panic`.
9. **A small file can hold hours.** A block of silence takes about 15 bytes, so the caller decides how much it keeps. *Checked by:* `a_constant_makes_many_samples`.

## FLAC: what the writer makes

1. **16 or 24 bits, 1 or 2 channels, 1 to 1,048,575 Hz.** Anything else, a sample that does not fit, channels of unequal length, an empty stream, and one of more than 2^36 - 1 samples are errors. *Checked by:* `the_writer_refuses`, `a_stream_has_an_end`.
2. **Nothing is lost.** Every signal comes back bit for bit, read by our reader and by claxon. claxon does not take rates above 655,350 Hz, so our reader alone reads the highest one. *Checked by:* `round_trip.rs`.
3. **Blocks of 4,096**, and the last as it is. *Why:* it is inside the streamable subset at every rate (7) and has a code of its own (9.1.1).
4. **The shortest of four subframes is written:** constant, verbatim, fixed, and linear, by their exact sizes, and then the shortest of the four stereo layouts. Within them, one fixed order of 0 to 4, one linear order of up to 12 with 14-bit coefficients, and the partitions of up to order 8 are chosen by estimate. *Why:* trying each would take many times as long. *Checked by:* `each_sound_gets_its_kind`, which also compares the sizes with the bits written, `every_stereo_layout_is_used`, and `streams_are_the_same_everywhere`.
5. **The streamable subset** (7), but for one case: a rate that has no place in a frame header is stated in streaminfo alone. *Checked by:* `every_rate_comes_back`.
6. **The same samples give the same bytes** on every system, however they are cut into pieces. The predictor uses plus, minus, times, division, and rounding of `f64` only, which IEEE 754 fixes to the last bit, and no sine or logarithm. Its method is Makhoul's (1975) with Welch's window. *Checked by:* `pieces_give_the_same_bytes`, and `streams_are_the_same_everywhere`, which CI runs on Linux, macOS, and Windows.
7. **At most 5% larger than the `flac` tool at level 5.** *Checked by:* `streams_are_as_small_as_level_5`, on ten made-up sounds. What it does not show: recordings.
8. **At least 100 times real time** for ten seconds of 24-bit stereo at 48 kHz, in both directions, on the reference machine. *Checked by hand:* `cargo bench -p kudelma-codecs`.
9. **The vendor text is `Kudelma`, with no comments,** and streaminfo states the sizes of the smallest and the largest frame. *Checked by:* `the_stream_describes_itself`.

## WAV

`wav::Reader` reads WAV, as Microsoft and IBM ("Multimedia Programming Interface and Data Specifications 1.0", 1991) and Microsoft's documents on `WAVEFORMATEX` and `WAVEFORMATEXTENSIBLE` state it. There is no WAV writer. The tests are in `wav/reader/tests.rs`.

1. **What it takes:** 1 or 2 channels, at any sample rate but 0, as whole numbers of 8, 16, 24, or 32 bits or as floats of 32 bits, with the short or the extensible header. *Checked by:* `every_kind_is_read`, `the_extensible_header_is_read`.
2. **Whole numbers come as `i32`,** in the range of the file's bits, and floats as `f32`, as they stand. A float may be no number, infinite, or far too large. Making it safe is the caller's work, and so is scaling.
3. **Every length is checked against the file before it is used.** So a file that was cut, and the length `0xFFFFFFFF` that a recorder writes before it knows, are errors and not guesses. *Checked by:* `a_cut_file_is_truncated`, `other_chunks_are_passed_over`.
4. **One block of at most 4,096 frames at a time, in at most 100 KB,** whatever the file claims. *Checked by:* `reading_needs_little_memory`.
5. **No bytes cause a panic.** *Checked by:* `strange_bytes_are_safe`, on 10,000 changed files.
6. **After an error nothing more is read,** and a source that says "interrupted" 100 times in a row ends. *Checked by:* `the_source_may_fail`.

What it refuses. `every_rule_refuses` has a file for each row. More than two channels, and none, is an error of its own, which says how many there are.

| Fault | What is refused |
|---|---|
| `Signature` | Anything that does not start with `RIFF`, a length, and `WAVE` |
| `NoFormat` | Audio before the chunk that describes it, and a file with neither |
| `FormatSize` | A description that is shorter than its fields |
| `Format` | Any other kind of audio: compressed, floats of 64 bits, or 20 bits |
| `FrameSize` | A size of a frame that is not that of its samples |
| `SampleRate` | A sample rate of 0 |
| `ManyChunks` | More than 1,024 chunks |
| `NoAudio` | Audio with no whole frame |

## Out of scope

- More than two channels, FLAC in Ogg or MP4, seeking, and pictures.
- Writing WAV.
- Scaling to floats, resampling, and limits on what a patch may hold. They belong to the caller.
- Writing comments. Not built yet.
