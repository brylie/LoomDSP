# Open Questions and Risks

Each open item lists the options and a current leaning. Close an item by writing an ADR or updating the requirement it affects. Resolved items stay in the list so the reasoning is not lost.

## Resolved

| ID | Question | Decision | Where recorded |
|---|---|---|---|
| OQ-01 | Desktop first or browser first? | Desktop first. The browser is a first-class target, whose build is deferred (Brylie, 2026-11-19; [UI design goal 3](../design/ui-layer.md#design-goals)). | Vision, roadmap |
| OQ-02 | UI framework and node editor | Our own UI layer on `winit`, `wgpu`, and AccessKit (decided 2026-11-09), and our own patch canvas, after spikes with two node-editor crates (one GPU fill-rate bound on Retina, one with a poor look). | ADR-0009, ADR-0010, ADR-0041 |
| OQ-03 | Stereo on every cable? | No. Channel count is inferred per cable. Stereo flows where audio needs it. | FR-SIG-07, ADR-0007, ADR-0020 |
| OQ-04 | Pitch and value conventions | Our own documented conventions, following the Eurorack and Bitwig Grid idea of "patch anything to anything". | FR-SIG-03, 05, ADR-0007 |
| OQ-05 | Patch file format | RON, because it keeps Serde's full data model (enums, structs, tuples). | FR-FILE-01, ADR-0008 |
| OQ-06 | VST3 licensing | Steinberg released VST 3 SDK 3.8.0 under the MIT licence (October 2025). The `vst3` crate is MIT/Apache-2.0 and now ships generated bindings. The older `vst3-sys` crate is GPLv3 and is excluded. | FR-NATIVE-02, ADR-0006 |
| OQ-07 | Plugin wrapper framework | No nih-plug (or its fork nice-plug), because of their contribution policies. Use `clack` (MIT/Apache-2.0) for CLAP. Build our own VST3 adapter on the `vst3` crate and publish it as a crate. | FR-NATIVE-01, 02, FR-SDK-06 |
| OQ-08 | Exported plugin licence | The runtime is Apache-2.0, with its licence and NOTICE included in every export. The patch author chooses the licence for their patch. | FR-NATIVE-09 |
| OQ-09 | Block vs. per-sample processing | Hybrid: blocks for acyclic parts, per sample inside feedback loops. Validate with benchmarks in M0. | ADR-0002, NFR-PERF-08 |
| OQ-10 | Project name | Kudelma, Finnish for something woven (decided 2026-12-24). The name stands apart from other music software. | ADR-0099 |
| OQ-12 | Maturity of the spiked node-editor crate | Not used: the canvas is our own. Findings reported upstream as a courtesy. | ADR-0010 |
| OQ-14 | Iced version churn | Closed (2026-11-29): the app has its own UI layer (ADR-0041), so no toolkit's release schedule binds it. | ADR-0041, [plan](../dev/leaving-iced-plan.md) |
| OQ-19 | What is a trigger? | An output is high for exactly one sample. Inputs count rising edges, read with two thresholds: high above 0.2, low again below 0.1 (ADR-0068). The first frame counts as following a low one. A fixed 1 ms pulse was rejected, because close triggers would merge. | FR-SIG-06, ADR-0007, ADR-0068 |
| OQ-17 | Module data beyond parameters | Typed data slots (curve, pattern, buffer, notes). Curves, patterns, and notes inline in the patch; audio as FLAC files in a sidecar folder. Swapped in from the control thread. Undo covers player edits, not live recording. All but recording is built, and recording comes with [#311](https://github.com/brylie/LoomDSP/issues/311). | FR-LIB-19, FR-FILE-11, ADR-0032, ADR-0060, ADR-0063, ADR-0064, [module data](../design/module-data.md) |
| OQ-20 | How roles are named and versioned | Settled (2026-11-08): namespaced IDs with a version (`core.role.filter@1`), each port and parameter required or optional. A new version only adds optional parameters, and a part fits a slot by role id. A part may fill several roles, and may map role names to its own. | FR-SDK-08, ADR-0017, [sub-patches](../design/sub-patches.md#roles) |
| OQ-21 | What carries across a slot swap | Settled (2026-11-08): parameters by role name, clamped to the new part's range. Each part keeps its own values and data in the patch, keyed by part, restored on swap back, never converted. A swap is one undo step and fades over 10 ms, undo included. | FR-ENCAP-08, [sub-patches](../design/sub-patches.md#slots) |
| OQ-22 | Is the scale a module or a patch setting? | Like the transport: the engine holds one tuning and one active scale per patch, read without cables. A Scale and tuning module stores up to 8 scales and switches them from a trigger. | FR-LIB-29, ADR-0033, [scale and tuning](../design/scale-and-tuning.md) |
| OQ-16 | How notes travel on cables | Per-voice signals only: pitch, gate, velocity, and expression in a polyphonic bundle, which is an inferred cable width as stereo is, with voices run as module copies. No event cable kind. Every module that makes or changes notes allocates voices with one shared algorithm. Decided without the planned prototype, because the engine already runs copies and lands events on their sample. | FR-SIG-08, FR-LIB-13, ADR-0038, [polyphony](../design/polyphony.md) |

## Open

### OQ-11. Desktop audio and MIDI I/O

- `cpal` is the standard Rust crate for audio I/O. It is Apache-2.0 licensed, so it passes our licence rules. But it lives in the RustAudio organisation, whose community AI policy restricts AI-generated contributions. We could use it, but probably could not send it AI-assisted fixes.
- **Options:**
  1. Use `cpal` as a dependency behind our own host-adapter trait. Accept that we may not contribute upstream.
  2. Write our own audio backends (CoreAudio, WASAPI, ALSA/PipeWire/JACK).
  3. Use `cpal` now, and replace it per platform later if we hit limits.
- **Leaning:** option 3. Writing audio backends for three platforms is a large project, and not where Kudelma adds value early on. The adapter trait (NFR-PORT-02) keeps it replaceable.
- Same review needed for MIDI I/O (`midir`, which is outside the RustAudio organisation; check its licence and contribution policy).

<a id="oq-13-embedding-iced-in-plugin-windows"></a>

### OQ-13. Embedding the UI in plugin windows

- Plugins draw inside a window owned by the DAW, and the DAW runs the event loop. The app's window shell (`kudelma_ui::shell`, on `winit`) creates its own window and runs its own loop, so it cannot be that driver.
- Since ADR-0041 the question is ours, not a toolkit's: the runtime and the `App` trait name no `winit` type and take every event from a `Driver` ([UI layer spec](../design/ui-layer.md), section 2, rule 9), so a plugin driver can be added beside the shell, on the host's parent window and callbacks ([UI layer spec](../design/ui-layer.md#a-contract-for-every-app-built-on-kudelma-ui)). That driver could be another published primitive (FR-SDK-06).
- Still open: what the plugin driver uses for its window and its GPU surface in each host, and whether AccessKit works inside a window the host owns (a follow-up of #683).
- **Action:** a spike when plugin export is scheduled (deferred).
- Trade-offs of our own UI stack, and when to revisit: [research snapshot, 2026-11](../research/2026-11-own-ui-stack-tradeoffs.md).

### OQ-15. Looper recording

- Loopers record audio and MIDI (FR-LIB-20). Recording on the audio thread must not allocate or touch the disk.
- **Leaning:** record into memory allocated when the looper is created or resized (on the control thread), with a maximum loop length per looper. Saving loops to disk, and loading them, happens on a control thread. Long-form recording to disk is out of scope for now.
- **Sizes** are those of [module data](../design/module-data.md#limits). A recording is rounded to 24 bits once, when it ends, off the audio thread. Until then the player hears it as it was recorded.
  - At a limit it stops and keeps what it has. No question is asked, as a performer cannot answer one. The longest take is worked out when recording starts, from the room that is left, so the audio thread only counts frames.
  - A render must not depend on how fast the rounding is.
- Decide the maximum lengths in M3.

### OQ-18. How third-party modules are distributed

VCV Rack's ecosystem works because people can install modules without building the program (FR-SHARE-05). Our current rule is "compile modules in, no runtime loading of native code" (FR-SDK-04), for safety and portability.

| Option | For | Against |
|---|---|---|
| Compile in from source (curated list) | Safe, portable, simple. | Users cannot add modules without a new Kudelma build. Slow for the ecosystem. |
| Native dynamic libraries (like VCV Rack) | Full speed. Proven model. | Rust has no stable ABI, so modules must match the exact compiler and Kudelma version. Untrusted native code runs with full access. Builds needed for every platform. |
| WebAssembly modules, run in a sandbox | Safe (sandboxed), one build for all platforms, any language that compiles to WASM. | Slower than native. Real-time safety of the WASM runtime (no allocation or JIT pauses on the audio thread) must be proven. |

- **Leaning:** compile in for now. Spike WebAssembly modules in M4: measure the cost of a filter and an oscillator as WASM against native, and check the runtime's real-time behaviour. Decide before announcing a module SDK.

### OQ-23. Accessibility for a UI drawn in a browser canvas

- The web is a first-class target (Brylie's decision, 2026-11-19; [UI design goal 3](../design/ui-layer.md#design-goals)). `kudelma-ui` draws into a GPU surface, and on the web that is a canvas element. A browser's screen reader does not see inside a canvas: the UI needs a mirror in the page's own accessibility tree, usually hidden DOM elements kept in step with the UI.
- On 2026-11-22 no official AccessKit adapter for the web was listed on crates.io, beside the core crate, `accesskit_winit`, and the platform adapters ([research snapshot](../research/2026-11-next-100-guis.md)).
- Options to weigh when the web build is planned: an AccessKit adapter for the web, upstream or our own (it would map the same tree `kudelma-ui` already builds into DOM nodes with ARIA roles); or a DOM mirror inside `kudelma-ui`'s web driver only. An outside review of the UI layer (2026-11-29, [snapshot](../research/2026-11-29-ui-layer-peer-review.md)) recommends the second as the first step: the driver builds the mirror from the tree, the changes, and the node IDs the runtime already gives, so nothing in the runtime waits on an upstream adapter.
- **Action:** decide before the web build is scheduled, and before any web-only UI work starts. Until then, keep the accessibility tree `kudelma-ui` builds independent of any platform adapter, as it is today, so either option can use it.

## Risks

| ID | Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|---|
| R-01 | UI work is much larger than DSP work, and the project stalls on the canvas and panel editor. | High | High | Own canvas with a small first version and performance gates (ADR-0010). Ship the headless engine and CLI early so progress stays visible. |
| R-02 | Per-sample feedback regions are too slow for large patches. | Medium | High | Benchmark in M0 (NFR-PERF-08). Limit per-sample mode to cycle regions only. |
| R-04 | A dependency's licence blocks permissive plugin export. | Medium | High | `cargo-deny` in CI from M0 with an allow list (ADR-0006). |
| R-05 | Scope creep: features that do not fit the grid (separate DAW views, mixers, track lists). | Medium | Medium | Everything new must be a module (ADR-0011). Non-goals in the vision document. |
| R-06 | Single maintainer, limited time. | High | High | Small phases with usable results. Public backlog with contributor labels. AI-assisted development. |
| R-07 | macOS signing and notarisation makes export hard for non-developers. | High | Medium | Document the process. Consider unsigned builds with clear instructions. |
| R-08 | Building our own primitives (VST3 adapter, GUI embedding) adds maintenance load. | High | Medium | Only build what has no acceptable alternative. Keep each crate small, documented, and tested so others can help maintain it. |
| R-09 | Building our own canvas (ADR-0010) takes much longer than estimated. | Medium | High | Done: the canvas shipped (M1), and our own UI layer (ADR-0041) draws text, windows, and ordinary widgets. Build a measured prototype first, with performance gates on the reference laptop. Keep the scope of the first version small. |
| R-10 | Strict dependency rules leave a gap with no acceptable crate. | Medium | Medium | Licence rules are strict (Must). AI-policy preference is soft (Should). We can use a permissive crate even if we cannot contribute to it. |
| R-11 | "Everything is a module" makes the library very large, and the project spreads thin. | High | High | Grow by phase, following the [module catalogue](module-catalogue.md). Prioritise modules for live performance. Build primitives, shared traits, and open abstractions instead of one fixed module per device (ADR-0017). Make the module SDK good enough that the community can add modules. |
| R-12 | Note handling (OQ-16) is decided late and forces rework in modules already built. | Low | High | Decided in M2 (ADR-0038): per-voice signals, which the engine already runs as copies. No prototype was built, so the first M3 note effect is the test of the model. If it needs events, a superseding ADR adds an event cable kind beside per-voice signals, and nothing built on bundles changes. |
| R-13 | No way to install third-party modules without rebuilding slows the community (OQ-18). | Medium | Medium | Ship a strong built-in library first. Decide OQ-18 early in M4. |

## Notes on the background research

The research document was a good starting point. Points that changed during review:

1. **"Acyclic graph" vs. feedback.** The research describes the graph as a DAG and also promises single-sample feedback. Feedback needs cycles. FR-GRAPH-03 and ADR-0002 resolve this.
2. **Web Audio block sizes.** The 128-sample AudioWorklet limit only matters for the web target. The desktop engine works with any host buffer size.
3. **Which GUI toolkit.** The research compared general GUI toolkits. Kudelma uses none: it has its own UI layer (ADR-0041) and its own canvas (ADR-0010), with its own knobs and sliders, so the audio widget crate the research cited is not needed.
4. **Performance figures** in the research come from varied sources. We will replace them with our own benchmarks in M0.
