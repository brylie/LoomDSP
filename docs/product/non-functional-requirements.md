# Non-Functional Requirements

These describe how well the system must work. Numbers marked *(proposal)* should be confirmed after the first benchmarks in Phase 0.

## Real-time safety (`RT`)

The audio thread has a hard deadline. At 48 kHz with a 128-sample buffer, each buffer must finish in under 2.67 ms, every time. Anything with unpredictable duration on that thread can cause a dropout.

| ID | Requirement | Priority | Rationale |
|---|---|---|---|
| NFR-RT-01 | The audio thread never allocates or frees heap memory, takes a lock, waits on another thread, or makes a system call (including logging and file I/O). | Must | Each of these can take an unbounded amount of time. |
| NFR-RT-02 | Memory for new modules (delay lines, tables) is allocated on a control thread and handed to the audio thread through lock-free queues. | Must | Follows from NFR-RT-01. |
| NFR-RT-03 | Memory from removed modules returns to a control thread for freeing. | Must | Freeing on the audio thread is as risky as allocating. |
| NFR-RT-04 | Control-to-audio and audio-to-control messages use bounded single-producer, single-consumer lock-free queues. | Must | Predictable, wait-free communication. See ADR-0001. |
| NFR-RT-05 | Graph changes are prepared (sorted, flattened, allocated) on a control thread and swapped in atomically at a buffer boundary. | Must | Keeps expensive work off the audio thread. |
| NFR-RT-06 | CI runs the engine under an allocation detector (for example `assert_no_alloc`) in debug builds. Any allocation on the audio path fails the test. | Must | Real-time rules are easy to break by accident. Automatic checks catch it. |
| NFR-RT-07 | If a queue is full, the newest non-critical messages (meters, scopes) are dropped. Structural and parameter messages are never dropped silently. | Must | Visual data can be lost safely. Edits cannot. |
| NFR-RT-08 | Denormal numbers are flushed to zero on the audio thread. | Must | Denormals can make filters and reverbs 10 to 100 times slower as they decay. |
| NFR-RT-09 | A NaN or infinity in a module's output is caught and replaced, and the module is flagged in the UI. | Should | One bad module should not silence or damage the whole output. |

## Performance (`PERF`)

**Reference machine.** The maintainer's laptop, an Apple M1 Pro (MacBookPro18,1, 10 cores, 32 GB), with the built-in Retina display, measured at full window size. Why a laptop: it is the most likely machine on stage, and its Retina display needs four times the pixels of a 1x monitor at the same window size, so it is the hardest target. Record the exact model in benchmark results.

| ID | Requirement | Priority | Rationale |
|---|---|---|---|
| NFR-PERF-01 | Each reference patch, at 48 kHz with 128-sample buffers, uses under 25% of one core on the reference machine *(proposal)*. The first reference patch is `patch-library/patches/polysynth.ron`, an 8-voice polysynth built from primitives, with 8 notes held. The second is `patch-library/patches/polysynth-large.ron`, a layered 8-voice synth of about 100 modules in the patch file, with 8 notes held ([#787](https://github.com/brylie/LoomDSP/issues/787)). | Must | Leaves headroom for the host and other plugins. Reworded on 2026-11-14 ([#677](https://github.com/brylie/LoomDSP/issues/677)), because "about 100 modules" named no patch to measure; the polysynth is the patch of the M2 polyphony exit criterion ([roadmap](roadmap.md#m2-encapsulation-and-polyphony)), and its front panel is an M3 exit criterion. The second patch was named on 2026-11-15 ([#787](https://github.com/brylie/LoomDSP/issues/787)). It is a realistic instrument, not 100 copies of one module. It has several sound layers per voice and shared effects after the voices merge, so its cost is the cost a player meets. "About 100 modules" counts the modules in the patch file. It does not count the module runs per block. The polysynth's benchmark record counts the same way. Method: [polyphony](../design/polyphony.md#cost), rule 29; check: Manual QA: M2 ([#643](https://github.com/brylie/LoomDSP/issues/643)). The engine's time per block, with no UI, settles the budget; an app run stays a sanity check. |
| NFR-PERF-02 | Per-module overhead (scheduling, port handling) is under 1% of a simple module's own DSP cost at 128 samples *(proposal)*. | Should | Modular designs fail when overhead dominates small modules. |
| NFR-PERF-03 | Polyphonic voices are processed with SIMD where possible (for example 4 voices per f32x4). | Should | Voices are naturally parallel. This gives large throughput gains on native and WASM SIMD. |
| NFR-PERF-04 | The patch canvas holds 60 fps while panning and zooming, at full window size on the reference laptop, with 100 modules visible and 300 in the patch *(proposal)*. The canvas redraws only when something visible changes: a patch with nothing changing on screen does not redraw, and a display redraws only while it is on screen. | Must | Smooth canvas interaction is part of the product feel. The laptop's Retina display is the hardest target we have measured: rendering cost follows physical pixels (ADR-0009). |
| NFR-PERF-05 | Applying a graph edit (add module or cable) takes under 20 ms from user action to audible result *(proposal)*. | Must | Patching should feel immediate. |
| NFR-PERF-06 | Benchmarks run in CI and report regressions. | Should | Performance is a feature and needs protection. |
| NFR-PERF-07 | Incoming MIDI events are applied in the next audio buffer, with timestamps preserved inside the buffer where the driver provides them. | Must | Controller response must feel immediate and timing must stay tight. |
| NFR-PERF-08 | Benchmark per-sample feedback regions (ADR-0002) in M0 with patches of 1, 10, and 50 modules inside a loop. | Must | Confirms the hybrid execution model before the UI depends on it. |
| NFR-PERF-09 | 64 voices of one acoustic instrument (FR-LIB-32), with its body, use under 16% of one core at 48 kHz on the reference machine, measured in the instrument lab, and one voice uses under 64 KB of memory *(proposal)*. | Should | An orchestra is many players at once, and the rest of the patch needs room too. |

## Sound quality and determinism (`SND`)

| ID | Requirement | Priority | Rationale |
|---|---|---|---|
| NFR-SND-01 | Oscillators that produce hard edges are band-limited. Aliasing stays below a documented level. | Must | Aliasing is the most common quality complaint in digital synths. |
| NFR-SND-02 | The same patch, inputs, and settings render the same output on every run on the same platform. | Must | Required for regression tests and reproducible bugs. |
| NFR-SND-03 | Output from the desktop app and exported plugins matches within a documented tolerance. | Must | The same engine runs everywhere. A patch must not change sound after export. |
| NFR-SND-04 | Random sources use a seedable generator. The seed is stored in the patch. | Should | Supports determinism and reproducible patches. |

## Portability (`PORT`)

| ID | Requirement | Priority | Rationale |
|---|---|---|---|
| NFR-PORT-01 | The engine core compiles to `wasm32-unknown-unknown`. CI checks this on every change. | Should | Cheap to keep from the start, expensive to retrofit. Keeps the web target, which is first class, possible. |
| NFR-PORT-02 | The engine core does not depend on threads, the file system, or a specific audio API. Those live in host adapters. | Must | Same core for the desktop app, plugins, and any future target. |
| NFR-PORT-03 | Desktop targets: macOS (Apple Silicon), Windows 10+, Linux (x86_64, with ALSA/PipeWire/JACK). | Must | Covers the main music production platforms. |
| NFR-PORT-04 | Browser targets: current Chrome, Firefox, and Safari with WebGPU. | Must | Must since Brylie's decision of 2026-11-19, beside FR-WAM-01. The web is a first-class target (Brylie's decision, 2026-11-19; [UI design goal 3](../design/ui-layer.md#design-goals)). When a web build ships is the roadmap's. |
| NFR-PORT-05 | ARM Linux (for example Raspberry Pi) for standalone performance rigs. | Could | Interesting for hardware builders. |

## Web runtime (`WEB`)

These apply to the web target, which is first class: the design must serve it (Brylie's decision, 2026-11-19; [UI design goal 3](../design/ui-layer.md#design-goals)). When a web build ships is the roadmap's, and the requirements below hold for it.

| ID | Requirement | Priority | Rationale |
|---|---|---|---|
| NFR-WEB-01 | With cross-origin isolation, control and telemetry use SharedArrayBuffer ring buffers. | Must | Lowest latency and no per-message allocation. |
| NFR-WEB-02 | Without cross-origin isolation, the runtime falls back to `postMessage`. Audio must stay glitch-free; only UI update rate may drop. | Must | Many hosts cannot set COOP/COEP headers. Sound must never depend on hosting setup. |
| NFR-WEB-03 | The WASM engine binary for an exported plugin is under 2 MB compressed *(proposal)*. | Should | Fast loading in web hosts. |
| NFR-WEB-04 | The audio path does not depend on worker threads inside the AudioWorklet. | Must | AudioWorklet scope cannot reliably host a thread pool, and waiting on workers breaks NFR-RT-01. Parallelism is a later, optional optimisation. |

## Reliability (`REL`)

| ID | Requirement | Priority | Rationale |
|---|---|---|---|
| NFR-REL-01 | The app autosaves and recovers after a crash. | Must | Losing an hour of patching ends trust. |
| NFR-REL-02 | A panic in UI code does not stop audio. A panic in a module silences that module, not the process, where the platform allows. | Should | Live performance needs graceful failure. |
| NFR-REL-03 | One-hour soak test with random graph edits and parameter changes shows zero dropouts and no memory growth. | Must | Catches leaks and rare timing bugs. |
| NFR-REL-04 | The patch loader is fuzz-tested. Malformed files produce an error, never a crash. | Must | Patches will be shared from untrusted sources. |

## Security (`SEC`)

| ID | Requirement | Priority | Rationale |
|---|---|---|---|
| NFR-SEC-01 | Loading a patch never executes code. Patches contain only data. | Must | Safe sharing. See principle 7 in the vision. |
| NFR-SEC-02 | Resource limits on patches (maximum modules, delay length, voices) prevent a patch from exhausting memory. | Should | A shared patch should not crash a host. |

## Usability and accessibility (`UX`)

| ID | Requirement | Priority | Rationale |
|---|---|---|---|
| NFR-UX-01 | Every panel widget, on tiles and on front panels, is operable by keyboard, with visible focus. | Should | Accessibility and fast workflows. |
| NFR-UX-02 | Exported panels expose widget names and values to screen readers where the host platform allows. | Could | Blind musicians use DAWs with screen readers. Most plugin UIs ignore them. |
| NFR-UX-03 | Colour is never the only way to show meaning. A port's signal type also shows by its jack's shape; a state (patched, carrying signal, selected, focused, a warning) by a fill, a ring, an outline, or a word; and a module's family by an icon and its name. | Should | Colour vision deficiency is common, and stage light changes colours. Widened on 2026-11-29 from signal type alone, with [#943](https://github.com/brylie/LoomDSP/issues/943) and [#944](https://github.com/brylie/LoomDSP/issues/944): ADR-0052 takes colour away from families and gives each state a colour of its own, so each needs its second cue. |
| NFR-UX-04 | UI text is translatable. English is the source language. | Could | Wider community reach. |
| NFR-UX-05 | Error messages say what happened and what the user can do next, in plain language. | Must | Learners are a key audience. |
| NFR-UX-06 | The desktop app exposes its toolbar, inspector, module browser, and canvas controls to the platform accessibility API, with names, values with their units ("800 Hz", not "800"), and states, so a screen reader and keyboard users can work it. A module's face is readable too: its accessible name is stable (its module, its kind of face, and its mode), its settings and live values are its description and update at most every 250 ms and only when they change, never through a live region, and one key puts its whole state in the status line as a status message, once per press, which a screen reader speaks. | Should | Blind and low-vision musicians, and people who cannot use a mouse. Built on our own UI layer through AccessKit (ADR-0041, [UI layer spec](../design/ui-layer.md#7-the-accessibility-tree)). Faces were added on 2026-11-29 with [#946](https://github.com/brylie/LoomDSP/issues/946) and [#947](https://github.com/brylie/LoomDSP/issues/947) ([module faces](../design/module-faces.md)): a picture that tells a sighted player how a module works must say the same in words. |
| NFR-UX-07 | A screen reader user can get an overview of a whole patch, or of one sub-patch level, and trace a signal from module to module, without passing through each module's controls: a one-line summary, the modules in signal-flow order with what feeds them and what they feed, feedback loops and modulation marked, and keys to jump to the module upstream or downstream and back. | Should | A sighted user scans the graph before looking at details. Without an overview, a screen reader user must visit every control to learn what connects to what. Spec: [canvas accessibility](../design/canvas-accessibility.md). |
| NFR-UX-08 | Accessibility floors hold whatever the style. At 100% zoom: no text in the app or on a tile is under 11 px; a port row is at least 26 px high and is its pointer target; a handle's pointer target is at least 24 px; each jack, measured at its outside edge, is at least its shape's floor (the circle 12 px across, the diamond 13 px tip to tip, the pill 8 × 14 px, the square 11 px on a side), with its activity ring at least 2 px away; a mark is at least 1.5 px wide; and a face draws its picture only at its kind's minimum size or larger. Text is at least 4.5:1 and a mark at least 3:1 against what it is drawn on. Every pair of role colours is at least ΔE 14 apart in normal vision and in three colour-vision simulations. The focus ring is 2 px wide with a 2 px gap. Each floor is a test over the style definition, so a restyle that breaks one fails CI. | Should | Low-vision players and players on a dark stage must keep these sizes and contrasts through every restyle. A test that reads the style definition catches a change no reviewer sees (WCAG 2.2, SC 1.4.3, 1.4.11, 2.5.8). The sizes hold at 100% zoom. A patch opens at a default zoom of about 82%, below them, so that tiles look as large on screen as before they grew (ADR-0053); Cmd+0 (Ctrl+0) gives 100%. At every zoom below 100%, SC 2.5.8's equivalent exception applies: every port, control, and handle is also reached by the keyboard and a screen reader ([visual system, Default zoom](../design/visual-system.md#default-zoom), which names the keys). Added on 2026-11-29 with [#942](https://github.com/brylie/LoomDSP/issues/942), [#943](https://github.com/brylie/LoomDSP/issues/943), [#945](https://github.com/brylie/LoomDSP/issues/945), [#946](https://github.com/brylie/LoomDSP/issues/946) (the handle target and the face sizes), and [#949](https://github.com/brylie/LoomDSP/issues/949). |
| NFR-UX-09 | Reduced motion follows the system's setting where the system has one, and Preferences offers Follow system, On, and Off. With it on, nothing that moves on its own sweeps, scrolls, or flashes. That covers six things, and the marks that follow modulation: a module face's moving marks step, and so do a modulated knob's live dot and a modulated preview's dashed live shape, every 250 ms; a trigger light holds for 250 ms, at any tempo and with the transport stopped; and the scope, the Level Meter's level history, the XY Scope, and the Spectrum widget and face each show a still snapshot, refreshed once a second and labelled with its age, whose reason a screen reader hears too. Level meters keep their ballistics. It changes motion only, never the sound, and never what a player can learn: every value still shows, as a still picture or as text. | Should | Motion can make some players unwell or unable to follow the screen, and a moving face competes with the music for attention. WCAG 2.2, SC 2.2.2 (Pause, Stop, Hide, level A) asks for a way to stop moving content that starts on its own, and this setting is that way; SC 2.3.3 (Animation from Interactions, level AAA) is a goal beyond AA that it also serves. A player who set it once for their computer should not set it again for Kudelma. Spec: [module faces](../design/module-faces.md), [preferences](../design/preferences.md#reduced-motion). Added on 2026-11-29 with [#946](https://github.com/brylie/LoomDSP/issues/946). Widened on 2026-11-30 (Brylie) from faces, lights, and the scope to every built display that moves on its own, with a light's hold fixed at 250 ms, because a beat has no length with the transport stopped. |

## Maintainability and openness (`OSS`)

| ID | Requirement | Priority | Rationale |
|---|---|---|---|
| NFR-OSS-01 | Only permissively licensed dependencies (allow list in ADR-0006). No GPL, LGPL, AGPL, SSPL, or similar. CI enforces this with `cargo-deny`. | Must | Users must be able to ship exported plugins without licence surprises. Copyleft terms would pass to every exported plugin. |
| NFR-OSS-02 | Exported plugins carry the Apache-2.0 licence and NOTICE for the runtime and its dependencies. | Must | Meets Apache-2.0 attribution terms. Plugin authors need to know their obligations. |
| NFR-OSS-03 | Public APIs are documented. `cargo doc` builds without warnings. | Should | Module developers depend on it. |
| NFR-OSS-04 | Major decisions are recorded as ADRs in `docs/adr`. | Must | Contributors need to know why things are the way they are. |
| NFR-OSS-05 | Test coverage includes unit tests per module, golden-audio tests per example patch, and integration tests per host target. | Must | Audio bugs are hard to spot by reading code. Tests are also the main safety net for AI-generated code. |
| NFR-OSS-06 | When choosing between comparable dependencies, prefer projects whose contribution policy welcomes AI-assisted work. Record the policy in the dependency review. | Should | We want to contribute fixes upstream. A project that rejects AI-assisted pull requests cannot receive them. |
| NFR-OSS-07 | The repository includes an AI policy that sets quality rules for the project's AI-assisted work (tests, review, clear descriptions). | Must | Sets clear expectations for the project's own AI-assisted workflow. The project accepts no outside pull requests (since 2026-12-19). |
| NFR-OSS-08 | Agent context files (for example `CLAUDE.md` or `AGENTS.md`) describe the architecture, the rules, and the everyday commands. They link to these docs, the full command list included. | Should | AI agents work better with stable, explicit context. So do people reading the code. |
| NFR-OSS-09 | One style definition holds every colour, text size, spacing, radius, stroke width, and tile metric that the app and the canvas draw. Code that lays out and draws only reads it. A test over the app's, the canvas's, and the UI layer's sources refuses a colour built anywhere else, a number in a call that takes a size, and a number constant, as the visual system's literal rule lists them; a number inside arithmetic is left to review. So a restyle changes the definition, not the code. | Should | A designer can restyle the app, and a new module or view gets the design system by default, without a refactor. Added on 2026-11-29 with [#942](https://github.com/brylie/LoomDSP/issues/942), [#948](https://github.com/brylie/LoomDSP/issues/948), and [#949](https://github.com/brylie/LoomDSP/issues/949). |
| NFR-OSS-10 | The style definition is written to a token export that a design tool reads, and a gallery shows every widget, jack state, button role, and each built face kind. CI checks that the export is current and compares what each gallery view draws with a stored reference. | Should | A designer works from the real values, not a copy that drifts, and a change in what is drawn shows in review. Spec: [visual system](../design/visual-system.md#token-export-and-gallery). For M2.5 the gallery compares each view's recorded paint list and, for the canvas, the frame's instance data (its tiles, jacks, cables, knobs, and traces), with no GPU and the same on every system (Brylie, 2026-11-29, extended on 2026-11-30); [#213](https://github.com/brylie/LoomDSP/issues/213) stays open for screenshot comparison in general. Added on 2026-11-29 with [#949](https://github.com/brylie/LoomDSP/issues/949). |
