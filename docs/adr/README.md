# Architecture Decision Records

An ADR records one important technical decision: the context, the choice, and its consequences. ADRs are short and never deleted. If a decision changes, write a new ADR that supersedes the old one.

Why we use them: contributors (human and AI) need to know *why* the code looks the way it does, not just *what* it does. Without a record, old debates restart and good reasons get lost.

## What belongs in an ADR

An ADR holds **one decision**: the problem, the options considered, what we chose, and what follows from it. A page or two is enough.

It does not hold specifications (module ports, parameters, data formats in detail), worked examples, use cases, or task lists. Those change as the work goes on, so they live in [design specifications](../design/README.md), [use cases](../product/personas-and-use-cases.md), [requirements](../product/requirements.md), and issues. The ADR links to them.

A useful test: if a detail could change without changing the decision, it belongs in a specification.

## Editing rules

- **Proposed:** edit freely while it is discussed, on its own branch. A Proposed ADR does not merge into `main`. Decide it first: it merges with a decided status (Accepted, Deferred, or Rejected), or as Superseded by an ADR that merges with it. A Rejected ADR still merges, so the choice and its reasons stay on record. CI enforces this: `mise run adr-status` (`scripts/check-adr-status.sh`) fails while any ADR is Proposed, or its status line holds anything but one allowed value, or the index row disagrees with it.
- **Accepted:** frozen. Only fix typos and broken links, or update the status line. To change the decision, write a new ADR. Mark the old one "Superseded by ADR-NNNN" only when the new one replaces all of it ([When a new ADR changes an old one](#when-a-new-adr-changes-an-old-one)). In the same change, update the agent instruction files that cite the old ADR: `mise run adr-status` (`scripts/check-adr-citations.sh`) fails while `AGENTS.md`, a `CLAUDE.md`, or a skill under `.claude/` cites it, unless that line says it was superseded. The check looks only at ADRs whose status is Superseded, so it covers a whole replacement. For a partial one, read the lines that cite the old ADR yourself. Why: agents follow those files as written, and nothing else rereads them when a decision changes.

Why merge only decided ADRs: a Proposed ADR on `main` looks like a decision but is not one, so work that depends on it waits with no clear owner. Several features were blocked this way. Keeping it on its branch, with its pull request open, keeps the open question visible until someone decides it.

Why freeze accepted ADRs: an ADR is a record of why things are the way they are. If it is rewritten after the fact, it can no longer explain the history it was written to explain.

## Status values

- **Proposed**: under discussion.
- **Accepted**: in effect.
- **Deferred**: valid, but only applies to work we have postponed.
- **Superseded by ADR-NNNN**: replaced.
- **Rejected**: considered and declined (kept for the record).

The status line holds one of these values and nothing else. The date line is the day the ADR got its current status: the day it was accepted, or deferred, superseded, or rejected. Why: a reader, or a script, can then read both at a glance, and the reasons stay in the ADR's own sections.

## When a new ADR changes an old one

Three cases look alike. Pick by asking whether the old ADR's words are still true.

| Case | The new ADR has | The old ADR |
|---|---|---|
| **It adds to the old decision, or fills a gap it left open.** The old words stay true. | `- **Refines:** [ADR-NNNN](...)`, and what it adds | Stays Accepted. Nothing in it changes. |
| **It replaces part of the old decision.** One sentence or line in it is no longer true, and the rest is. | `- **Supersedes:** [ADR-NNNN](...) in part:`, then the exact words that no longer hold, and "Everything else in it still holds" | Stays Accepted. Its title in the index below says in brackets which part is superseded, and by which ADR. |
| **It replaces the whole decision.** | `- **Supersedes:** [ADR-NNNN](...)` | Its status becomes "Superseded by ADR-NNNN", in the file and in the index. |

Why not mark every changed ADR "Superseded": the status line holds one value, so "Superseded" says the whole decision is dead. That would be false for a decision that mostly stands, and the reader would lose the part that still applies. Why name the exact words: an accepted ADR is frozen, so the new ADR is the only place to say what stopped being true. Why the bracket in the index: someone reading only the old ADR's row still learns that part of it is gone.

Some older ADRs use `Refines` where a sentence stopped holding, such as ADR-0041, ADR-0042, and ADR-0046. ADR-0052 replaces part of ADR-0029 without quoting the exact words. They are frozen, so they stay as they are. Use the rule above for new ones.

## Index

| ADR | Title | Status |
|---|---|---|
| [0000](0000-template.md) | Template | n/a |
| [0001](0001-lock-free-control-audio-boundary.md) | Lock-free boundary between control and audio threads | Accepted |
| [0002](0002-graph-execution-and-feedback.md) | Graph execution model and sample-accurate feedback | Accepted |
| [0003](0003-single-worklet-web-runtime.md) | One WASM instance per patch in a single AudioWorklet | Deferred |
| [0004](0004-export-as-runtime-plus-patch-data.md) | Export plugins as a prebuilt runtime plus patch data | Deferred |
| [0005](0005-rust-end-to-end.md) | Rust end to end | Accepted |
| [0006](0006-dependency-and-licence-policy.md) | Dependency and licence policy | Accepted |
| [0007](0007-polymorphic-signal-model.md) | Polymorphic signal model (the 0.5 gate threshold and "No hysteresis" superseded by ADR-0068) | Accepted |
| [0008](0008-patch-format-ron.md) | Patch format in RON | Accepted |
| [0009](0009-ui-stack-iced.md) | UI stack: Iced (canvas decided in ADR-0010) | Superseded by ADR-0041 |
| [0010](0010-own-patch-canvas.md) | Our own patch canvas, built as an Iced widget | Accepted |
| [0011](0011-everything-is-a-module.md) | Everything is a module | Accepted |
| [0012](0012-arrangement-from-phase-driven-primitives.md) | Arrangement from phase-driven primitives | Accepted |
| [0013](0013-modules-carry-their-own-panel.md) | Modules carry their own panel | Accepted |
| [0014](0014-modulation-without-cables.md) | Modulation without cables | Accepted |
| [0015](0015-one-transport-per-patch.md) | One transport per patch, read by modules without cables | Accepted |
| [0016](0016-ports-and-parameters-carry-their-own-text.md) | Ports and parameters carry a label and a description | Accepted |
| [0017](0017-primitives-traits-and-abstractions.md) | A module library of primitives, traits, and open abstractions | Accepted |
| [0018](0018-clean-room-module-development.md) | Clean-room module development | Accepted |
| [0019](0019-output-safety-stage.md) | A safety stage on the final output | Accepted |
| [0020](0020-inferred-channel-count.md) | Channel count inferred per cable, with per-channel copies | Accepted |
| [0021](0021-plain-data-view-models-and-keyed-identity.md) | Plain-data view models and keyed widget identity | Accepted |
| [0022](0022-copies-take-state-from-the-running-instance.md) | A new channel copy takes its state from the running instance | Accepted |
| [0023](0023-patch-licences-spdx-and-creative-commons.md) | Patch licences as SPDX expressions, chosen through Creative Commons questions | Accepted |
| [0024](0024-widgets-follow-the-kind-of-value.md) | Widgets follow the kind of value, and structured data has shared kinds | Accepted |
| [0025](0025-one-design-language-and-derived-panels.md) | One design language, and panels derived from the declaration | Accepted |
| [0026](0026-browser-demo-feasibility.md) | A browser demo waits for a spike; pre-rendered audio examples come first | Accepted |
| [0027](0027-prebuilt-release-downloads.md) | Prebuilt release downloads from a tagged GitHub Actions build | Accepted |
| [0028](0028-app-accessibility-waits-for-iced.md) | App accessibility waits for AccessKit support in Iced | Superseded by ADR-0041 |
| [0029](0029-module-families-and-a-shared-palette.md) | Module families and a shared palette (family header colours superseded by ADR-0052) | Accepted |
| [0030](0030-panels-hide-controls-a-mode-does-not-use.md) | Panels hide the controls a mode does not use | Accepted |
| [0031](0031-sub-patches-stored-as-definitions-and-flattened.md) | Sub-patches are stored as definitions and flattened before compiling | Accepted |
| [0032](0032-module-data-in-typed-slots.md) | Module data lives in typed slots, with audio in a sidecar folder (the storage of buffers that are only loaded superseded by ADR-0060; WAV by ADR-0063) | Accepted |
| [0033](0033-one-scale-and-tuning-per-patch.md) | One scale and tuning per patch, read by modules without cables | Accepted |
| [0034](0034-controller-flat-api-typed-parts.md) | The controller keeps a flat API over typed internal parts | Accepted |
| [0035](0035-pure-dsp-algorithms-in-loom-dsp.md) | Pure DSP algorithms live in `loom-dsp`, and modules wrap them | Accepted |
| [0036](0036-a-seeded-route-keeps-both-sides-together.md) | A seeded module that chooses a route makes the same picks on both sides | Accepted |
| [0037](0037-finite-inputs-hold-at-the-largest-finite-value.md) | When finite inputs overflow, a module's result holds at the largest finite value | Accepted |
| [0038](0038-notes-travel-as-per-voice-signals.md) | Notes travel as per-voice signals in a polyphonic bundle, which is an inferred cable width | Accepted |
| [0039](0039-editor-keeps-the-hierarchy-as-an-overlay.md) | The editor keeps the sub-patch hierarchy as an overlay on the flat graph | Accepted |
| [0040](0040-stack-copies-and-mode-modules-are-implied.md) | Stack copies and the modules a mode adds are implied by the flattener | Accepted |
| [0041](0041-own-ui-layer.md) | Our own UI layer on winit, wgpu, and AccessKit | Accepted |
| [0042](0042-unpatched-phase-inputs-are-wired-for-the-player.md) | Unpatched phase inputs are wired for the player (a sentence of Prior art superseded by ADR-0066; a sentence of the Decision superseded by ADR-0071) | Accepted |
| [0043](0043-unpatched-means-normalled.md) | Unpatched means normalled | Accepted |
| [0044](0044-swap-fades-are-transient-at-every-copy.md) | Swap fades are transient at every copy | Accepted |
| [0045](0045-a-seeded-value-of-a-voice-is-the-same-on-both-sides.md) | A seeded value that belongs to a voice is the same on both of its sides | Accepted |
| [0046](0046-empty-slot-swaps-fade-at-every-copy.md) | Empty-slot swaps fade at every copy, from each copy's own thru ends | Accepted |
| [0047](0047-portable-midi-protocol.md) | Portable MIDI protocol code lives in `loom-midi` | Accepted |
| [0048](0048-local-development-telemetry-in-files.md) | Local development telemetry as OpenTelemetry spans in files | Accepted |
| [0049](0049-git-hooks-reuse-a-pass-on-the-same-tree.md) | Git hooks reuse a check that passed on the same tree | Accepted |
| [0050](0050-a-machine-wide-queue-for-test-runs.md) | A machine-wide queue for the test runs of the local check | Accepted |
| [0051](0051-the-local-check-tests-only-what-a-change-can-reach.md) | The local check tests only the crates a change can reach | Accepted |
| [0052](0052-signal-colour-and-shape.md) | Signal colour and shape (one Consequences line superseded by ADR-0054) | Accepted |
| [0053](0053-module-anatomy-and-face-archetypes.md) | Module anatomy and face archetypes (the sentence on a handle's arrow step superseded by ADR-0055; the header's family word by ADR-0056) | Accepted |
| [0054](0054-one-style-definition-in-its-own-crate.md) | One style definition in its own crate (the canvas's layout read from the model superseded by ADR-0057) | Accepted |
| [0055](0055-a-face-handle-steps-as-its-knob-twin.md) | A face handle steps as its knob twin | Accepted |
| [0056](0056-the-header-shows-no-family-word.md) | The header shows no family word | Accepted |
| [0057](0057-tile-geometry-is-fixed-by-the-dark-style.md) | Tile geometry is fixed by the dark style | Accepted |
| [0058](0058-the-front-panel-is-a-reserved-tile-id.md) | The front panel is a reserved tile id | Accepted |
| [0059](0059-the-panel-pane-hosts-a-second-canvas.md) | The Panel pane hosts a second canvas | Accepted |
| [0060](0060-loaded-audio-keeps-its-original.md) | Loaded audio keeps its original, and reserves only what it holds | Accepted |
| [0061](0061-our-own-audio-codecs.md) | Our own audio codecs, in `loom-codecs` | Accepted |
| [0062](0062-a-port-can-show-the-type-it-carries.md) | A port can show the type of the signal it carries | Accepted |
| [0063](0063-audio-in-a-patch-is-flac.md) | Audio in a patch is FLAC, 16 or 24 bits for now | Accepted |
| [0064](0064-audio-in-a-patch-has-hard-limits.md) | Audio in a patch has hard limits | Accepted |
| [0065](0065-wavetables-are-band-limited-by-levels-built-at-load.md) | Wavetables are band-limited by levels built at load | Accepted |
| [0066](0066-a-patched-phase-cable-always-wins.md) | A patched phase cable always wins (decision 5 refined by ADR-0078) | Accepted |
| [0067](0067-music-theory-lives-in-loom-theory.md) | Music theory lives in `loom-theory` | Accepted |
| [0068](0068-gate-inputs-switch-with-hysteresis.md) | Gate inputs switch with hysteresis | Accepted |
| [0069](0069-a-buffer-reader-owns-its-audio.md) | A buffer reader owns its audio | Accepted |
| [0070](0070-a-module-can-widen-by-its-audio.md) | A module can widen by its audio | Accepted |
| [0071](0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md) | Phase modulation in cycles, added after the phase is chosen | Accepted |
| [0072](0072-math-modules-are-single-purpose.md) | Math modules are single-purpose | Accepted |
| [0073](0073-a-ui-kind-lives-in-one-module.md) | A UI kind lives in one module, and the order between kinds lives in one table | Accepted |
| [0074](0074-quality-standard-is-todays-sound.md) | Quality has two levels, Standard is today's sound, and no level adds latency | Accepted |
| [0075](0075-one-set-of-rules-for-module-ids-categories-and-names.md) | One set of rules for module IDs, categories, and names | Accepted |
| [0076](0076-level-names-saved-values-and-parameter-jacks.md) | Level names, saved values, and parameter jacks | Accepted |
| [0077](0077-a-modules-lanes-over-song-time-edited-in-a-bottom-dock.md) | A module's lanes over song time, edited in a dock along the bottom | Accepted |
| [0078](0078-a-parameter-with-no-choices-can-say-what-an-input-plays-unplugged.md) | A parameter with no choices can say what an input plays unplugged | Accepted |
