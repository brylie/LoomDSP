# ADR-0061: Our own audio codecs, in `loom-codecs`

- **Status:** Accepted
- **Date:** 2026-12-03
- **Related requirements:** FR-FILE-06 (a patch can embed samples), NFR-SEC-02 (resource limits), NFR-PORT-02 (portable core), NFR-OSS-01 (permissive licences), FR-SDK-06 (crates others can use)
- **Related decisions:** [ADR-0006](0006-dependency-and-licence-policy.md) (dependencies, build our own), [ADR-0018](0018-clean-room-module-development.md) (clean room), [ADR-0035](0035-pure-dsp-algorithms-in-loom-dsp.md) and [ADR-0047](0047-portable-midi-protocol.md) (small portable crates)
- **Specification:** [Audio codecs](../design/audio-codecs.md)

## Context

A patch can carry audio, and people share patches. The audio must be small, must come back bit for bit, and must be safe to open when a stranger made it. FLAC fits: it is lossless, most audio programs read it, and RFC 9639 (2024) describes all of it.

Something has to read and write FLAC. It reads untrusted bytes, so a panic or a large allocation there is a fault in the app. It must build for `wasm32-unknown-unknown`. Its licence must be permissive, with credit where code is used.

## Options considered

1. **A published crate for each direction.** Least work. But it is two crates by two authors, each with its own limits on memory and its own behaviour on bad input, in the place where a patch meets a stranger's bytes. To judge that, we would have to read their source, and we choose to read no other codec's source, even to judge it: Brylie's rule is that clean room is preferred, for safety.
2. **Bindings to the C library.** Well tested. But it is C code that reads untrusted bytes, and it does not build for wasm as the rest does.
3. **WAV only, with a general compressor.** Simple. But a general compressor saves little on audio, and other programs could not open the file.
4. **Our own codec, inside `loom-analysis` or `loom-host-desktop`.** No new crate. But those crates touch files and are desktop only, and the compiler could not hold a codec to stricter rules than its neighbours.
5. **Our own codecs in a crate of their own.** More to write, test, and keep. In return, every limit and every error is ours, and the lints can refuse what could panic.

## Decision

Option 5 (Brylie, 2026-12-03). `crates/loom-codecs` holds our own readers and writers for audio file formats, one module per format. FLAC is the first.

- **Clean room.** The code comes from RFCs and papers only, named in the crate. No other codec's source is read. ADR-0018 asks this of modules; here it is our own choice.
- **Pure.** No dependency that reaches users, no `unsafe`, and no files, threads, or clock. Bytes come from a `std::io::Read` the caller gives, and go to memory the caller gets.
- **A bad file gives an error.** It never panics, never takes memory for more than one block because a file says so, and never works longer than its bytes and samples account for. Lints refuse code that could panic, and tests cover what lints cannot see.
- **claxon checks us, in tests only.** It reads what we write, so a mistake that our writer and our reader share is found. Its source is never read.

*Why our own:* the safety rules are the hard part, and we can only promise them for code we wrote. *Why a crate:* the lints and the purity test apply to a whole crate, and other apps can use it without LoomDSP's engine.

## Consequences

- We keep a codec. The standard is finished and does not move, and the tests compare with another program's files and reader.
- The crate builds for wasm, and `mise run wasm` and `mise run portable` check it.
- A later format is a module in this crate with the same rules, or a new decision if it cannot meet them.
- The codec is small on purpose: one or two channels, no seeking. Files outside that give a clear error.
