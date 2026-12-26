# Roadmap

The roadmap is split into phases. Each phase ends with something usable and has clear exit criteria. No dates yet. We should estimate after Phase 0 shows how fast the core comes together.

## Overview

Phases are numbered M0 to M5, to match the GitHub milestones, with two short phases: M2.5 between M2 and M3, and M3.5 between M3 and M4. P0 to P2 are issue priorities, so they are kept for that. Accepted ADRs, research snapshots, and benchmark reports are frozen records, so they still say P0 to P4 for the same phases.

| Phase | Name | Main outcome |
|---|---|---|
| M0 | Engine foundations | Headless engine that plays a patch file with live MIDI |
| M1 | Desktop patcher and live basics | Build and play a synth from primitives, with MIDI controllers |
| M2 | Encapsulation and polyphony | Sub-patches, polyphony, roles and slots, patch metadata, our own UI layer |
| M2.5 | Design system | One style definition that CI enforces, applied to the app and the built modules: jacks, tiles, family icons, and the first faces |
| M3 | Living systems | A module baseline to play and build example patches with, ready for the stage (front panels and controller mappings), then loopers, groups and next actions, counters and logic, scenes, sequencers, note effects, and the rest of the module catalogue |
| M3.5 | Studio and polish | Performance mode, presets, and set lists, the patch library inside the app, studio processing modules (pitch, spectral, convolution, dynamics), readable and findable patches, the measuring that keeps the app fast, and feedback from the first players |
| M4 | Sharing and ecosystem | Self-contained shareable patches, module SDK, community modules, and higher-order tools built on the module foundation |
| M5 | Connected to the world | Patches take in live data from outside, such as the weather, and send their own signals out |
| Later | Not scheduled | Plugin and standalone export (CLAP, VST3), web target. Revisit after M3. |

Why this order:

1. The engine and its real-time rules are the hardest part to change later, so they come first.
2. Live performance is the main purpose of the app. MIDI controller support starts in M1, not after export.
3. Living systems (M3) are what Kudelma is for: patches that play, evolve, and arrange themselves on stage.
4. Sharing comes next (M4), following VCV Rack: people swap patches and modules, and the ecosystem grows around the core. Higher-order tools come in M4 too, because they stand on the single-purpose modules that M3 finishes ([product principle 17](vision.md#product-principles)).
5. Connecting to the outside world (M5) comes after sharing, because a patch that reaches the internet needs clear rules before people swap such patches.
6. **Scope is kept tight on purpose.** Generative live performance and plugin export pull in different directions: plugins bring host integration, parameter automation, many formats, and per-platform builds and signing. Doing both at once risks doing neither well. So plugin and standalone export, and the web target, come later ("Later"). They are first class and will ship (Brylie's decision, 2026-11-19; [UI design goal 3](../design/ui-layer.md#design-goals)): after M3 the roadmap sets when, not whether.
7. The engine core stays portable and WASM-compatible (NFR-PORT-01, NFR-PORT-02), and ADR-0004 records how export would work, so the option stays open at low cost.

**Module types per phase.** The [module catalogue](module-catalogue.md) gives every planned module type a stable ID (such as `MT-FILTER-02`) and a phase. Each phase below builds the catalogue entries marked with that phase, except ideas: an idea is built only once its design is settled and it is Planned. A type's phase follows the use case it unblocks: the subtractive synth in M1, sub-patches and polyphony in M2, and panels, live play, self-arranging sets, and the rest of the catalogue in M3. A phase is not a design: before a module is built, its behaviour is agreed ([Ready to build](../design/README.md#ready-to-build)) and its tile is designed ([checklist](../design/visual-system.md#checklist-for-a-new-module)).

---

## M0. Engine foundations

**Goal:** prove the core architecture with no UI.

Scope:
- Cargo workspace layout, for example `kudelma-core` (engine), `kudelma-modules`, `kudelma-patch` (RON format), `kudelma-rt` (real-time queues, a candidate for its own crate), `kudelma-host-desktop` (audio and MIDI I/O), `kudelma-cli`.
- Module trait with block and per-sample entry points (FR-SDK-01).
- Runtime graph with atomic schedule swap (FR-GRAPH-01, 02, NFR-RT-05).
- Feedback regions run per sample (ADR-0002), with benchmarks (NFR-PERF-08).
- SPSC queues for control and telemetry (NFR-RT-04).
- Patch format v0 in RON, with version field (FR-FILE-01, 02, 04).
- About 10 modules: phase generator, sine, saw, Multimode Filter, ADSR, add, multiply, one-sample delay, MIDI note in, audio out.
- Offline renderer (FR-GRAPH-06).
- CLI: `kudelma play patch.ron`, `kudelma render patch.ron out.wav`.
- CI: tests, `assert_no_alloc`, WASM build check, `cargo-deny` licence check.
- UI spike (OQ-02): GUI toolkits with node-editor crates, 100 nodes, cables, pan and zoom, a live scope. (Done without the scope, which needs the M1 telemetry path.)
- Repository basics: `CONTRIBUTING.md`, AI contribution policy, agent context file, issue templates.

Exit criteria:
- [x] A patch file plays through the default audio device with live MIDI input. (`kudelma play`.)
- [x] Adding and removing modules from a test script while audio plays causes zero dropouts over 10 minutes. (`kudelma stress --seconds 600`: 11,026 edits, 0 overruns, max load 4.1%. See [p0-engine.md](../benchmarks/p0-engine.md).)
- [x] Feedback benchmark results recorded. ADR-0002 confirmed ([p0-engine.md](../benchmarks/p0-engine.md)).
- [x] Offline renders are bit-identical across runs, and across host buffer sizes.
- [x] UI spike results recorded. ADR-0009 decided the app's first GUI toolkit; both node-editor crates rejected for the canvas, which becomes our own widget (ADR-0010).
- [x] NFR *(proposal)* numbers reviewed against real benchmarks. Engine numbers are well inside NFR-PERF-01. NFR-PERF-04 restated for the reference laptop (Retina display, full window).

## M1. Desktop patcher and live basics

**Goal:** a musician can build a synth from primitives and play it with a MIDI controller.

Scope:
- Our own patch canvas (ADR-0010, FR-CANVAS-09 to 11): compact tiles on a snap grid, inspector panel, level of detail.
- Module panels on tiles (ADR-0013): built-in modules declare controls and displays, edited in place. First widgets: knob, toggle, radio buttons, light, scope (FR-CANVAS-10, FR-LIB-18).
- Scope module and "Add scope" on a cable (FR-LIB-17, FR-VIS-02).
- Desktop app with canvas, module browser, cables, undo/redo (FR-CANVAS-01 to 06).
- Polymorphic signals and colours, inferred channel count (FR-SIG-01 to 07).
- Feedback with automatic single-sample delay (FR-GRAPH-03, 04).
- Built-in modulation on parameters, without cables: assignments, depth arcs, and the modulation matrix (ADR-0014, FR-MOD-01, 03 to 08).
- Transport, default inputs that follow it, and the Clock, Clock Divide, and Phase Ratio modules, and a trigger on each phase module (ADR-0015, FR-LIB-25 to 27).
- Phase 1 module library (FR-LIB-01 to 07, 11).
- Signal activity on ports, without animating cables (FR-VIS-01).
- Audio and MIDI device setup, hot-plugging, audio input (FR-APP-01, 03, 04, FR-MIDI-08).
- MIDI learn, panic, CPU meter (FR-MIDI-02, FR-PERF-04, 05).

Progress:
Issues for this phase are in the [M1 milestone](https://github.com/brylie/LoomDSP/milestone/1).

- [x] Canvas prototype: `kudelma-canvas` and `kudelma-app`, with tiles, typed ports, cables, level of detail, inspector, live audio, every MIDI input connected, and a stats bar. 120 fps (the display maximum) with 300 modules and the camera moving on the reference laptop ([p1-canvas.md](../benchmarks/p1-canvas.md)). The zoomed-in and idle measurements are still open ([#4](https://github.com/brylie/LoomDSP/issues/4)).
- [x] Engine-to-UI telemetry ([#6](https://github.com/brylie/LoomDSP/issues/6)).
- [x] Module panels on tiles and the scope module (ADR-0013) ([#6](https://github.com/brylie/LoomDSP/issues/6) to [#10](https://github.com/brylie/LoomDSP/issues/10)).
- [x] Module browser, undo/redo, copy and paste, open and save ([#11](https://github.com/brylie/LoomDSP/issues/11) to [#15](https://github.com/brylie/LoomDSP/issues/15)).
- [x] Modulation on parameters, MIDI learn, panic, device selection and hot-plugging ([#19](https://github.com/brylie/LoomDSP/issues/19) to [#29](https://github.com/brylie/LoomDSP/issues/29)).
- [x] Phase 1 module library, test harness, and help pages ([#30](https://github.com/brylie/LoomDSP/issues/30) to [#44](https://github.com/brylie/LoomDSP/issues/44)). The tutorial moved to M3, then to M4 ([#45](https://github.com/brylie/LoomDSP/issues/45)).

Exit criteria:
- [ ] A subtractive synth can be built from primitives in the app, with the module browser, inspector, and cables, and played from MIDI. (The written tutorial, tested with newcomers, is an M4 exit criterion: it is written once the foundation has settled, so it is written once.)
- [ ] Play that synth with a MIDI keyboard and map 4 knobs with MIDI learn.
- [x] An FM feedback patch sounds the same at buffer sizes 32 and 1024. (Already true in the M0 engine; covered by tests.)
- [ ] Unplugging and replugging the MIDI controller during playback works without a restart.
- [ ] Canvas holds 60 fps at full window size on the reference laptop, with 100 modules visible and 300 in the patch, including 4 live scopes (NFR-PERF-04).

## M2. Encapsulation and polyphony

**Goal:** complex instruments stay manageable.

M2 ends with what is built (Brylie's decision, 2026-11-27). The work that makes Kudelma ready for the stage (front panels, performance mode, presets, and set lists) moved to the top of M3, with the exit criteria that need it. Performance mode, presets, and set lists moved on to M3.5 on 2026-12-24. Every scope line below is built.

Scope:
- Sub-patches, nesting, exposed parameters, and a user library with linked and copied items (FR-ENCAP-01 to 07, [specification](../design/sub-patches.md)).
- Polyphony and voice allocation, with MPE (FR-SIG-08, FR-VOICE-*, FR-MIDI-03, [specification](../design/polyphony.md)).
- MIDI clock in and out, and mapping modes for pickup and relative encoders (FR-MIDI-07, 09).
- Roles, slots, and sub-patch modes (ADR-0017): slots in abstractions, surface controls bound to role parameters, and roles checked by the registry (FR-ENCAP-08 to 10, FR-SDK-08). The first abstractions: a synth voice and an effect chain with swappable slots.
- Panel widgets on tiles: fader, number, select list, XY pad, range, readout, level history, spectrum, and XY scope (part of FR-PANEL-02, and FR-PANEL-04).
- Cable styles for stereo, polyphony, and inserted delays (FR-CANVAS-12), and a patch map (FR-CANVAS-13).
- How notes travel on cables (OQ-16): decided as per-voice signals in [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md), so M3 builds note effects on a settled model. No spike was needed.
- The catalogue's built M2 module types, among them Dynamics, EQ, Crossover, Euclidean rhythm, Random, Chance, Selector, and the voice modules, with their algorithms in `kudelma-dsp` ([ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md)).
- Patch authors, tags, and licence, and a browser for the user's own patches that filters by them (FR-FILE-08 to 10, FR-SHARE-06, ADR-0023, [specification](../design/patch-metadata.md)).
- Our own UI layer on winit, wgpu, and AccessKit ([ADR-0041](../adr/0041-own-ui-layer.md), [#683](https://github.com/brylie/LoomDSP/issues/683)). The app runs on it alone; the final checks (P8) closed #683.

Exit criteria:
- [x] A selection collapses into a sub-patch that nests, exposes parameters, and saves to the user library ([sub-patches specification](../design/sub-patches.md), [#51](https://github.com/brylie/LoomDSP/issues/51)).
- [x] An 8-voice polysynth built from primitives plays, matches its reference render, and has its NFR-PERF-01 benchmark ([`patch-library/patches/polysynth.ron`](../../patch-library/patches/polysynth.ron), [#677](https://github.com/brylie/LoomDSP/issues/677), [#787](https://github.com/brylie/LoomDSP/issues/787)).
- [x] Swapping the part in a slot of the built-in Synth voice or Effect chain keeps its cables and values, with no click ([#700](https://github.com/brylie/LoomDSP/issues/700), [#768](https://github.com/brylie/LoomDSP/issues/768)).
- [x] The Your patches browser finds the user's patches by author, tag, and licence (FR-SHARE-06, [patch metadata specification](../design/patch-metadata.md)).
- [x] The app runs on our own UI layer alone, with no other GUI toolkit left ([#683](https://github.com/brylie/LoomDSP/issues/683) closed).

## M2.5. Design system

**Goal:** apply the design system of [ADR-0052](../adr/0052-signal-colour-and-shape.md) and [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md) to the app and the built modules, and make it one style definition that CI enforces, so M3's modules inherit it.

A short phase, added on 2026-11-28. Started on 2026-11-29, when the UI layer migration ([#683](https://github.com/brylie/LoomDSP/issues/683)) closed, because every part of it draws through that layer. Issues are in the [M2.5 milestone](https://github.com/brylie/LoomDSP/milestone/6). Specifications: [visual system](../design/visual-system.md) and [module faces](../design/module-faces.md).

Scope:
- One style definition for every colour, size, spacing, radius, stroke width, and tile metric, with the twelve role colours of ADR-0052 under their role names, and a test that keeps literals out of the app, the canvas, and the UI layer (NFR-OSS-09, FR-PANEL-06, [#942](https://github.com/brylie/LoomDSP/issues/942)).
- Jacks: a shape for each signal type, hollow when unpatched and filled when patched, a ring when a patched port carries signal, and a white selection outline that stays apart from the focus ring (FR-SIG-02, NFR-UX-03, [#943](https://github.com/brylie/LoomDSP/issues/943)).
- Neutral tile headers, with an icon of our own for each family, and the warning and error triangles of the status bar and the inspector, drawn with the same icon element (NFR-UX-03, [#944](https://github.com/brylie/LoomDSP/issues/944)).
- One tile anatomy, with text at least 11 px and port rows at least 26 px at 100% zoom, and a default zoom that keeps tiles about as large on screen as before (NFR-UX-08, FR-CANVAS-09, FR-CANVAS-11, [#945](https://github.com/brylie/LoomDSP/issues/945)).
- The first faces: the response curve, then the number line and the phase ring, each readable by a screen reader and with a reduced-motion form, and the reduced-motion preference (FR-CANVAS-14, NFR-UX-06, NFR-UX-09, [#946](https://github.com/brylie/LoomDSP/issues/946), [#947](https://github.com/brylie/LoomDSP/issues/947)).
- The app's chrome on the style definition: toolbar, breadcrumb, inspector, browser, help, overlays, and status bar ([#948](https://github.com/brylie/LoomDSP/issues/948)).
- The design system written down and kept true: one reference page, a token export, a gallery that CI compares, and a checklist for a new module (NFR-OSS-10, [#949](https://github.com/brylie/LoomDSP/issues/949)).

Not in this phase: per-voice display data ([#950](https://github.com/brylie/LoomDSP/issues/950)), the other nine faces ([#951](https://github.com/brylie/LoomDSP/issues/951)), the Curve module's docked editor, a light theme (FR-PANEL-06, M3), and interface scale ([#525](https://github.com/brylie/LoomDSP/issues/525)).

Exit criteria:
- [x] Outside the style definition, the sources of the app, the canvas, and the UI layer hold none of what the visual system's literal rule refuses: a colour built anywhere, a number in a call that takes a size, or a number constant not on its behaviour list (NFR-OSS-09). A test fails on one; a number inside arithmetic is left to review.
- [x] Every accessibility floor of NFR-UX-08 is a test over the style definition.
- [x] Ports draw their type's shape, hollow or filled, with the activity ring; headers are neutral, with a family icon on tiles, in the browser, and in the app's help overlay; a warning shows an outline triangle and an error a filled one, in the status bar and the inspector.
- [x] A selected tile or cable shows a 2 px white edge, and a focused tile a blue focus ring 2 px outside it, so selection and focus differ by place as well as colour. (No gesture selects a cable in M2.5; the canvas draws the edge for the cables the app names.)
- [x] At 100% zoom no text on a tile is under 11 px and every port row is at least 26 px; every example patch opens with no overlapping tiles.
- [ ] The response curve face passes every criterion of [module faces](../design/module-faces.md#acceptance-criteria), and so do the number line and phase ring (one manual check left: S with a screen reader, in [#643](https://github.com/brylie/LoomDSP/issues/643)).
- [ ] Reduced motion follows the system's setting, Preferences offers Follow system, On, and Off, and with it on nothing on the canvas sweeps, scrolls, or flashes: the faces built and the marks that follow modulation step, trigger lights hold for 250 ms, and the scope, the Level Meter's level history, the XY Scope, and the Spectrum widget and face show still snapshots labelled with their age (NFR-UX-09).
- [x] The chrome reads the style definition and #495's Part 3 is done: spacing and radius tokens, the severity colours and the right column's width as tokens, a minimum window size at which the whole toolbar fits with Panic in it, the Envelope light beside what it reports, and one modulation button per module in the inspector ([#948](https://github.com/brylie/LoomDSP/issues/948)).
- [x] The token export and the gallery run in CI, and the visual system holds the whole design system, with no part only in an ADR or a research note.
- [x] The new-module issue form and CONTRIBUTING.md ask every question of the visual system's checklist for a new module, so a new module starts from its anatomy, face, traits and family, spoken line, keys, reduced-motion form, and tokens ([#949](https://github.com/brylie/LoomDSP/issues/949)).

## M3. Living systems

**Goal:** patches that play, evolve, and arrange themselves. Arrangement happens inside the grid, through loopers, groups, logic, and scenes, not on an arranger of clips or tracks (ADR-0011). The module baseline comes first, so people can try Kudelma and build example patches. The stage work follows.

Scope:
- **Ready for the stage** (moved from M2, 2026-11-27). The stage exit criteria below need it.
  - One panel editor for patches and sub-patches. A sub-patch's front panel is its tile, and panels can be embedded (FR-PANEL-01, 03, 05, 08 to 11, [#76](https://github.com/brylie/LoomDSP/issues/76)). A 6-knob front panel for the polysynth example ([#795](https://github.com/brylie/LoomDSP/issues/795)).
  - The rest of the widget set (curve, step grid, waveform, and label), on module data beyond parameters, for patterns and samples (FR-PANEL-02, FR-LIB-19, OQ-17, [#50](https://github.com/brylie/LoomDSP/issues/50), [#281](https://github.com/brylie/LoomDSP/issues/281), [#287](https://github.com/brylie/LoomDSP/issues/287), [#288](https://github.com/brylie/LoomDSP/issues/288)).
  - Controller mappings saved per device, and MIDI note and controller output (FR-MIDI-04, 06, [#166](https://github.com/brylie/LoomDSP/issues/166), [#510](https://github.com/brylie/LoomDSP/issues/510)).
- **Library and editing** (moved from M2, 2026-11-27):
  - Effects and sequencing still to build: reverb, chorus, a waveshaper, and the multi-lane step sequencer (FR-LIB-08, 09, [#307](https://github.com/brylie/LoomDSP/issues/307)).
  - Modulators as modules, including drawn modulation curves and the segment envelope (FR-LIB-12).
  - Traits defined once in the SDK (FR-SDK-07). Only the shared seed parameter exists today.
  - Patch-wide scale and tuning, and the pitch quantiser (FR-LIB-29, [#309](https://github.com/brylie/LoomDSP/issues/309), [#308](https://github.com/brylie/LoomDSP/issues/308)).
  - Modulated modulation depth (FR-MOD-02). Comments and colour groups on the canvas (FR-CANVAS-07). A light theme (FR-PANEL-06).
  - The rest of the catalogue's former M2 module types, now marked M3.
- Arrangement from phase-driven primitives (ADR-0012, [specification](../design/arrangement.md)):
  - Note and audio cycles that follow the clock and output an end trigger (FR-LIB-20), and a Phrase Sequencer for phrases that take turns (FR-LIB-21, [ADR-0111](../adr/0111-a-note-cycle-plays-one-phrase.md)).
  - Counter (with phase output) and Step Select (FR-LIB-22), with Clock Divide from M1 (FR-LIB-27). These small logic modules can be built as early as M1.
  - Built-in abstractions made from them: Looper Group, Part, Song Sequencer (FR-LIB-21, FR-LIB-24).
- Scenes: snapshots of module states, switched by triggers, with morph time (FR-LIB-23).
- Sequencers, including polymetric multi-output step sequencers (FR-LIB-14).
- Note effects, on per-voice signals ([ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md), FR-LIB-13).
- Modulation curves over bars and sections (FR-LIB-16), on the M1 transport and clock modules.
- Record the live output to an audio file while performing (FR-SHARE-03).
- Seeded melody and rhythm generators (FR-LIB-28).
- **The rest of the module catalogue** (moved from M4 and Later, 2026-12-03):
  - The types that were M3 already ([#989](https://github.com/brylie/LoomDSP/issues/989) to [#1004](https://github.com/brylie/LoomDSP/issues/1004), [#1026](https://github.com/brylie/LoomDSP/issues/1026), and others with issues of their own).
  - Library breadth (FR-LIB-12 to 15, [#1005](https://github.com/brylie/LoomDSP/issues/1005) to [#1009](https://github.com/brylie/LoomDSP/issues/1009), [#1015](https://github.com/brylie/LoomDSP/issues/1015), and [#520](https://github.com/brylie/LoomDSP/issues/520)). The studio modules, [#1010](https://github.com/brylie/LoomDSP/issues/1010) to [#1014](https://github.com/brylie/LoomDSP/issues/1014), moved to M3.5, and OSC ([#1016](https://github.com/brylie/LoomDSP/issues/1016)) to M4 (2026-12-04).
  - The missing parts of modules that are built in part ([#1027](https://github.com/brylie/LoomDSP/issues/1027)).
  - Ideas moved to Later on 2026-12-04 ([#1017](https://github.com/brylie/LoomDSP/issues/1017) to [#1025](https://github.com/brylie/LoomDSP/issues/1025), [#1040](https://github.com/brylie/LoomDSP/issues/1040), [#1039](https://github.com/brylie/LoomDSP/issues/1039)).

Exit criteria:
- [ ] Manual QA for M2 is done ([#643](https://github.com/brylie/LoomDSP/issues/643)), including the sign-off that the polysynth runs within the CPU budget. Moved from M2.
- [x] The 8-voice polysynth from M2 has a 6-knob front panel (Detune, Cutoff, Resonance, LFO rate, LFO depth, Release) ([#795](https://github.com/brylie/LoomDSP/issues/795); the CPU budget is the [#643](https://github.com/brylie/LoomDSP/issues/643) box above). Moved from M2.
- [ ] One-hour live soak test with edits during playback: zero dropouts, no memory growth. Moved from M2.
- [ ] First real live performance with Kudelma. Moved from M2.
- [ ] A patch plays group A round robin, each loop twice; after two rounds it plays group B the same way, then returns to A, with no manual action (the [worked example](../design/arrangement.md#worked-example)).
- [ ] A polymetric step sequencer with lanes of different lengths drives notes and modulation in the same patch.
- [ ] A 30-minute self-arranging set runs live with zero dropouts.

## M3.5. Studio and polish

**Goal:** after the living-systems modules are built and people start playing, finish the tools for playing a set on stage, add the studio processing modules, make patches readable and findable, and measure what keeps the app fast. Feedback from the first players lands here.

A short phase, added on 2026-12-04, so M3 can stay on its module baseline. Issues are in the [M3.5 milestone](https://github.com/brylie/LoomDSP/milestone/7).

Scope:
- **Ready for the stage, part two** (moved from M3, 2026-12-24). Players can use Kudelma live before the sharing work of M4 starts.
  - Performance mode (FR-PERF-01, [#492](https://github.com/brylie/LoomDSP/issues/492)).
  - Presets, set lists, and layers (FR-PERF-02, 06, 07, [#667](https://github.com/brylie/LoomDSP/issues/667)).
- **Studio modules** (moved from M3; FR-LIB-10, part of FR-LIB-15):
  - Pitch tracker, tuner, note file player, and style generator ([#1010](https://github.com/brylie/LoomDSP/issues/1010)).
  - Frequency shifter, pitch shifter, harmoniser, pitch correction, varispeed, and freeze ([#1011](https://github.com/brylie/LoomDSP/issues/1011)).
  - Convolution, spatialiser, rotary speaker, and amp and cabinet ([#1012](https://github.com/brylie/LoomDSP/issues/1012)).
  - Transient shaper, de-esser, level split, multiband dynamics, and split processors ([#1013](https://github.com/brylie/LoomDSP/issues/1013)).
  - Spectral filter, freeze and blur, split, and vocoder ([#1014](https://github.com/brylie/LoomDSP/issues/1014)).
- **The patch library inside the app** (moved from M4, 2026-12-25). Players browse the library of the website from the File menu, see each patch's picture and credits, and open a copy to save as their own, with filters by author, tag, and licence (FR-SHARE-04, 07 to 09, [#247](https://github.com/brylie/LoomDSP/issues/247), [spec](../design/patch-library.md#in-the-app)). *Why now:* the first players get good patches to open and learn from.
- **Automation lanes** (FR-LIB-31, UC12): the Automation module, its Lanes data, the dock along the bottom of the window, and Locate on the transport ([spec](../design/automation-lanes.md), ADR-0077).
- **Measuring:** matrix model cost during live play ([#436](https://github.com/brylie/LoomDSP/issues/436)), result-shape sampling ([#439](https://github.com/brylie/LoomDSP/issues/439)), Your patches with thousands of files ([#584](https://github.com/brylie/LoomDSP/issues/584)), render-speed regressions caught without timing by hand ([#549](https://github.com/brylie/LoomDSP/issues/549)), and research on running voice copies in lockstep for SIMD (NFR-PERF-03, [#682](https://github.com/brylie/LoomDSP/issues/682)).
- **Tooling:** how to compare canvas screenshots with stored references ([#213](https://github.com/brylie/LoomDSP/issues/213)), and the AccessKit gaps on macOS reported upstream ([#960](https://github.com/brylie/LoomDSP/issues/960)).
- **Engine:** a patch-level seed for a new piece each run ([#509](https://github.com/brylie/LoomDSP/issues/509)), latency reporting that keeps parallel paths aligned ([#538](https://github.com/brylie/LoomDSP/issues/538)), how far cables may change a patch's behaviour ([#529](https://github.com/brylie/LoomDSP/issues/529)), no phase replug fade when the phase does not jump ([#786](https://github.com/brylie/LoomDSP/issues/786)), and per-voice display data for faces ([#950](https://github.com/brylie/LoomDSP/issues/950)).
- **UI and crates:**
  - The range each port receives, and suggested control ranges (FR-VIS-05, FR-MOD-10, [#146](https://github.com/brylie/LoomDSP/issues/146), [#147](https://github.com/brylie/LoomDSP/issues/147)).
  - One canvas context menu ([#330](https://github.com/brylie/LoomDSP/issues/330)), finding a module, framing the selection, and a readable overview ([#527](https://github.com/brylie/LoomDSP/issues/527)).
  - Patch description and notes on the canvas that survive a save ([#512](https://github.com/brylie/LoomDSP/issues/512)), and an image export of the patch or the selection ([#514](https://github.com/brylie/LoomDSP/issues/514)).
  - Limiter activity in the stats bar ([#590](https://github.com/brylie/LoomDSP/issues/590)).
  - Control channel fixes: a named target for a knob's range ring ([#396](https://github.com/brylie/LoomDSP/issues/396)), and a true answer to a `key` command ([#585](https://github.com/brylie/LoomDSP/issues/585)).
  - Loudness measurement in `kudelma analyze` and a meter ([#539](https://github.com/brylie/LoomDSP/issues/539)), and `kudelma render --input` on an audio file ([#540](https://github.com/brylie/LoomDSP/issues/540)).

Exit criteria:
- [ ] A 30-minute test set with 4 patches, preset changes, and external MIDI clock runs with zero dropouts. Moved from M2 to M3, then here with presets.
- [ ] Every studio module from [#1010](https://github.com/brylie/LoomDSP/issues/1010) to [#1014](https://github.com/brylie/LoomDSP/issues/1014) passes the module test harness and has a help page.
- [ ] A player opens a library patch from inside the app and saves it as their own, and a patch they already looked at opens with no network.
- [ ] The measuring issues [#436](https://github.com/brylie/LoomDSP/issues/436), [#439](https://github.com/brylie/LoomDSP/issues/439), and [#584](https://github.com/brylie/LoomDSP/issues/584) each record a number in `docs/benchmarks/`.

## M4. Sharing and ecosystem

**Goal:** people share living systems and extend Kudelma, as with VCV Rack, and Kudelma gains higher-order tools: instruments and processors that join many capabilities behind one designed panel.

**Principle: everyone's modular environment.** Every tool is free for everyone. Higher-order tools are built on the single-purpose modules, and a player can often open one to see how it works. We learn what a kind of tool does by trying it and describing its purpose in plain terms, then design our own from that and from published theory, never from another tool's code, text, layout, or presets ([product principle 17](vision.md#product-principles), ADR-0018).

Scope:
- Higher-order tools and the designed panels they need ([#1167](https://github.com/brylie/LoomDSP/issues/1167), [#1168](https://github.com/brylie/LoomDSP/issues/1168)), chosen and broken down from the design board ([#1169](https://github.com/brylie/LoomDSP/issues/1169)).
- Acoustic instruments, calculated with no recordings (FR-LIB-32, UC13). The [specification](../design/physical-instruments.md) gives the goal, the limits, and the gate of each step. The [instrument catalogue](instrument-catalogue.md#the-order) gives the order, in five stages that each end with instruments that play together. The work runs beside the other phases and may start early, because it happens in the [instrument lab](../design/instrument-lab.md) and touches neither the engine nor the app until an instrument is ready.
- Self-contained patch files with embedded assets (FR-SHARE-01, FR-FILE-06).
- Missing-module handling for shared patches (FR-SHARE-02).
- Decide how third-party modules are distributed: compile-in or sandboxed WebAssembly (OQ-18, FR-SHARE-05).
- Module SDK release, templates, contributor guide (FR-SDK-02 to 05).
- Publish stable crates to crates.io (FR-SDK-06).
- Patch format documentation (FR-FILE-03).
- Preset morphing (FR-PERF-03).
- The tutorial: build a subtractive synth from primitives ([#45](https://github.com/brylie/LoomDSP/issues/45)). Moved from M3 on 2026-12-03, and written once panels have settled.
- OSC input and output (FR-MIDI-05, MT-IO-09, [#1016](https://github.com/brylie/LoomDSP/issues/1016)).
- Output pairs on Audio Out, for stems and separate DAW tracks ([#506](https://github.com/brylie/LoomDSP/issues/506)).
- The credit question asked in the app, and what to do about crash recovery's native box ([#583](https://github.com/brylie/LoomDSP/issues/583)).

Exit criteria:
- [ ] Tutorial: build a subtractive synth from primitives in under 20 minutes (tested with 3 people who did not write the tutorial) ([#45](https://github.com/brylie/LoomDSP/issues/45)). Moved from M3.

## M5. Connected to the world

**Goal:** a patch can listen to the world outside the computer and answer it. Live data moves the music, and the music can move things outside.

This phase is a direction, not a design. Nothing here has a specification yet, so nothing here is ready to build ([Ready to build](../design/README.md#ready-to-build)). Its GitHub milestone is made with its first issues.

Scope:
- **Sources:** modules that turn outside data into modulation, for example the weather, random number stations, or the answer of a web API.
- **Sinks:** modules that send a patch's signals out, for example as API calls.
- **Connected devices:** sensors, lights, and other devices of the Internet of Things, as sources and as sinks.

OSC input and output stays in M4 ([#1016](https://github.com/brylie/LoomDSP/issues/1016)). It is a first step in this direction.

Security rules, which bind every design in this phase:
1. **A patch is data, never code.** Neither a patch nor anything that arrives from outside can run code on a player's computer. Outside data only becomes numbers and gates. *Why:* players open patches from people they do not know.
2. **Closed by default.** A patch reaches nothing outside until the player allows it. When a permission is missing, unclear, or cannot be checked, the answer is no, and the patch keeps playing without the connection. *Why:* a fault must leave the player safe, not exposed.
3. **An exception is made on purpose.** It needs its own ADR, which names the risk, covers as little as possible, and says when the exception ends. It is never a side effect of another change. *Why:* an exception with no end becomes the rule.

Third-party modules are code, so rule 1 does not cover them. How to distribute them safely is a question of M4 (OQ-18).

Questions to answer in the specification:
- How does a slow or missing answer behave? Outside data arrives late, rarely, or not at all, and a live set must keep playing. The audio thread never waits for it (NFR-RT-01).
- How does a render stay repeatable? The same patch and the same input must give the same sound, so outside data has to count as an input that can be recorded and played back.
- How does a player allow a connection? They must see which address or device a patch wants to reach, and be able to take the permission back. How long a permission lasts is open.
- Where do access keys live? A key must never be saved in a patch file, because patches are shared.

Exit criteria are written with the specification.

---

## Later (not scheduled)

These are part of the long-term vision but not on the roadmap. Revisit after M3, when living systems are proven.

The [Later milestone](https://github.com/brylie/LoomDSP/milestone/5) also holds the module ideas: named and described, but not designed, and nothing is promised ([#1017](https://github.com/brylie/LoomDSP/issues/1017) to [#1025](https://github.com/brylie/LoomDSP/issues/1025)). The music theory ideas ([#1040](https://github.com/brylie/LoomDSP/issues/1040)) and the Tonnetz ([#1039](https://github.com/brylie/LoomDSP/issues/1039)) are there too.

### Plugin and standalone export

**Goal:** patches leave Kudelma as plugins and standalone apps. Not scheduled. See ADR-0004 for the planned approach.

Scope:
- Prebuilt runtime that loads embedded patch data (ADR-0004).
- CLAP export on top of `clack` (FR-NATIVE-01).
- Our own VST3 adapter on top of the MIT-licensed SDK bindings, as a separate crate (FR-NATIVE-02, FR-SDK-06).
- Plugin GUI embedding: a `kudelma-ui` driver on the host's window (OQ-13).
- Standalone app export (FR-NATIVE-08).
- Kudelma host plugin (FR-NATIVE-06).
- Latency reporting, licence notices (FR-GRAPH-08, FR-NATIVE-09).
- macOS code signing and notarisation guidance.

Exit criteria:
- [ ] Exported CLAP passes `clap-validator`. Loads, automates, and restores state in Bitwig and REAPER.
- [ ] Exported VST3 passes the Steinberg validator. Loads in at least two DAWs.
- [ ] Sound parity test between the app and both plugin formats passes.

### Web target

**Goal:** run in the browser, only if it can match the desktop experience. The main driver is education: students open a link and start patching with no install (Sanna, the educator).

Go/no-go check before starting:
- Does our UI layer (`kudelma-ui` on wgpu/WebGPU, with a web driver) run the canvas at 60 fps in current browsers?
- Is the WASM engine fast enough for the reference patch inside an AudioWorklet? The [web player](../design/web-player.md) on the website plays one patch this way ([ADR-0089](../adr/0089-the-website-plays-a-patch-with-the-real-engine.md)), which answers it for a patch of 36 modules and not yet for the reference patch.
- Does someone in the community want to own this work?

Scope if yes: browser app and open-from-URL (FR-APP-02, 05), WAM2 export (FR-WAM-*), web runtime rules (NFR-WEB-*), ADR-0003.

---

## Project operations

How we keep the work visible:

- **GitHub Project board** with one milestone per phase (M0 to M5, M2.5, and M3.5), plus a "Later" milestone for deferred work.
- **Issues reference requirement IDs** (for example "Implements FR-MIDI-02"). This links code to the reason it exists.
- **Labels:**
  - Type: `bug`, `feature`, `docs`, `research`, `adr`.
  - Area: `area:engine`, `area:ui`, `area:modules`, `area:midi`, `area:export`, `area:crates`.
  - Priority: `must`, `should`, `could`, matching the requirement priority.
- **No outside pull requests.** The maintainer and the agents they direct do the work. Issues from anyone are welcome ([CONTRIBUTING.md](../../CONTRIBUTING.md)).
