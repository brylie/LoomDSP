# Design Specifications

Living specifications: how a feature works in detail. What the user sees and does, rules and their reasons, acceptance criteria, what is out of scope, and open points.

The decision behind each one is recorded in an [ADR](../adr/README.md), which does not change. The specification does change, as the work teaches us.

## Spec first

We write the specification before the code, and keep it true as the code is built.

1. **Write or update the spec first.** A feature issue links to its spec, or to the section that covers it. If there is none, the first step is a spec pull request, not code.
2. **Agree on it.** A spec, or a section of one, is ready to build when its status is **Agreed**. Review is cheap at this point: changing a paragraph costs minutes, changing code costs days.
3. **Build to it.** The code does what the spec says, no more. Behaviour the spec does not mention is a question for the spec, not a guess in the code. Things under "Out of scope" are not built.
4. **Let it evolve.** Building teaches things the spec missed. When the code shows the spec is wrong or incomplete, change the spec in the same pull request, and say so in the description. The spec and the code never disagree on the main branch.
5. **Check against it.** Each acceptance criterion becomes a test, or a manual check listed in the pull request.

**Why:** a clear spec keeps people and AI agents building the same thing. Without one, a code agent fills every gap with its own guess, and the result can be well made but not what was wanted. A spec turns those guesses into questions, asked before the work starts.

**Not every change needs a spec.** Bug fixes, refactoring, tests, and small changes that do not change behaviour go straight to code. A new module follows the [module checklist](../../CONTRIBUTING.md#adding-a-module) and its help page. It needs a spec only when it brings new rules, as the arrangement modules do.

## Ready to build

An issue is ready to build when all of these hold:

1. **Behaviour is agreed.** The issue links to a spec section marked Agreed. A new module names its catalogue ID instead, and the issue lists its ports, parameters (with ranges and defaults), and panel, agreed in the issue and matching the catalogue entry. A module that brings new rules (a new widget, a new gesture, new engine behaviour) needs a spec section as well.
2. **The phase matches.** The milestone is the phase the catalogue or the requirement gives.
3. **Done when.** The issue lists its checks. Each is a test or a named manual check.
4. **Open questions are listed,** or the issue says "None".
5. **The issue links to rules and does not copy them.** It names the spec section, or the catalogue entry for a module that brings no new rules, and says what is in and out of this issue's scope.

Until all five hold, the issue carries `needs spec agreed`.

When a spec section becomes Agreed, the same pull request updates every issue that links to it: cut any rules the issue still copies, and remove `needs spec agreed` only when all five checks hold.

If an issue and its spec disagree, the spec wins. Say so in the pull request, and fix the issue.

**Why:** an AI agent reads the issue first. A rule copied into an issue goes stale when the spec changes, and the reader builds the old rule. An agent new to the area is the least able to tell a stale issue from a ready one.

## Status

| Status | Meaning |
|---|---|
| **Draft** | Being written or discussed. Do not build from it yet. |
| **Agreed** | Ready to build. Changes still happen, but through review. |
| **Implemented** | The code matches it. Keep both in step. |

A spec can give sections their own status when parts move at different speeds.

## Writing one

Copy [template.md](template.md). For anything the player sees, read the [design guidelines](../dev/design-guidelines.md) first. Keep it to one feature. Link the ADR, requirements, use case, and issues. Give every rule its reason, so later readers can judge when it should change. When a rule rests on theory a newcomer would not know, explain the theory in an [explainer](../learn/README.md) and link it from the spec's header.

### Write what is, in the present tense

A spec describes the design as it is now, so a reader who never saw how it was built can follow it.

- **Use the simple present tense:** "The runtime routes the key to the focused element", not "will route", "now routes", or "is routing". Use "must" or "never" for a rule's force: "A module never allocates in `process`".
- **No build history in the rules.** Leave out when or in which step something was built: "plan 3.2, row 4b", "from P6", "phase 2", "until the cut-over", "*History:*" notes, "Changed from row 1", "as the old toolkit did". The plan, the pull request, and git keep that story.
- **Keep the record of decisions.** Who decided and when stays beside the rule ("Brylie's decision, 2026-11-19"), and so does the decisions table and every acceptance criterion's evidence.
- **Keep the reason, not the past.** When a rule exists because of something that happened, state the reason as it holds now. "*Why:* a frame drawn for nothing costs CPU the audio thread may need" stands alone; "because the old toolkit redrew after every update" needs the history to make sense.
- **Say what is not built yet, in the present tense:** "Not built yet: the plugin driver." Remove the line when it is built.

*Why:* a spec is a living document. Each migration note is true for a few weeks and then makes every later reader work out which parts still hold. Present-tense text stays true as long as the code does, and the code is checked against it.

## Index

One row per specification, sorted by the whole row with case ignored, which is by name except where one name starts another: "Delay line and all-pass" comes before "Delay", because the space sorts before the "]" that ends the shorter name. A new one goes in its place in the order, so two pull requests that each add a spec change different lines (CONTRIBUTING.md, Lists Git can merge).

<!-- keep-sorted start skip_lines=2 case=no -->
| Specification | Decision | Status |
|---|---|---|
| [App preferences](preferences.md) | None (builds on [ADR-0019](../adr/0019-output-safety-stage.md)) | Implemented, M1; reduced motion Implemented, M2.5 ([#946](https://github.com/brylie/LoomDSP/issues/946)) |
| [Arrangement](arrangement.md) | [ADR-0012](../adr/0012-arrangement-from-phase-driven-primitives.md) | Counter ([#175](https://github.com/brylie/Kudelma/issues/175)) and Step Select ([#49](https://github.com/brylie/Kudelma/issues/49)) and the Fade built-in Implemented (M3); [Note Cycle](note-cycle.md) and [Phrase Sequencer](phrase-sequencer.md) Agreed; rest Draft, M3 |
| [Audio codecs](audio-codecs.md) | [ADR-0061](../adr/0061-our-own-audio-codecs.md) | Implemented, M3 |
| [Audio input](audio-input.md) | None (builds on [ADR-0020](../adr/0020-inferred-channel-count.md)) | Agreed, M1 |
| [Audio QA harness](audio-qa.md) | None (builds on [ADR-0019](../adr/0019-output-safety-stage.md)) | Implemented, developer tooling |
| [Automatic placement](auto-placement.md) | None (builds on [ADR-0010](../adr/0010-own-patch-canvas.md)) | Implemented, M1 |
| [Automation lanes](automation-lanes.md) | [ADR-0077](../adr/0077-a-modules-lanes-over-song-time-edited-in-a-bottom-dock.md) | Agreed, 2026-12-08; not built (M3.5) |
| [Autosave and crash recovery](autosave.md) | None (builds on [ADR-0008](../adr/0008-patch-format-ron.md) and [files](files.md)) | Implemented, M1 |
| [Bars and Bells](bars-and-bells.md) | None (builds on [Physical instruments](physical-instruments.md)) | Implemented |
| [Bowed String and String Section](bowed-string.md) | None (builds on [Physical instruments](physical-instruments.md)) | Implemented |
| [Buffer Reader](buffer-reader.md) | [ADR-0069](../adr/0069-a-buffer-reader-owns-its-audio.md), [ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md) | Agreed, M3 |
| [Canvas accessibility](canvas-accessibility.md) | None (builds on [ADR-0041](../adr/0041-own-ui-layer.md) and [ADR-0021](../adr/0021-plain-data-view-models-and-keyed-identity.md)) | Implemented, M2 ([#849](https://github.com/brylie/LoomDSP/pull/849)); native screen-reader playtests pending |
| [Changing a running patch](live-patching.md) | [ADR-0002](../adr/0002-graph-execution-and-feedback.md), [ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md) | Rules 1 to 5, 7, 8, and 9 (cable fades) Implemented; rule 9's assignment changes Implemented ([#762](https://github.com/brylie/LoomDSP/issues/762)); phase cable changes Implemented ([#763](https://github.com/brylie/LoomDSP/issues/763)); empty-slot swaps inside a stack Implemented ([#768](https://github.com/brylie/LoomDSP/issues/768)); rule 6 Agreed, M1; rule 10 (staged retry) Agreed, M2 |
| [Clock and transport](clock.md) | [ADR-0015](../adr/0015-one-transport-per-patch.md) | Engine sections, Clock Divide, and the trigger of a phase module Implemented (M1); Transport, Clock, Phase Ratio, and rules 10 and 11 Agreed (M1); MIDI clock Implemented (M2, [#77](https://github.com/brylie/LoomDSP/issues/77)); Clock to phase Implemented (M3, [#116](https://github.com/brylie/LoomDSP/issues/116)); rest Draft |
| [Control channel](control-channel.md) | None (builds on [ADR-0021](../adr/0021-plain-data-view-models-and-keyed-identity.md)) | Implemented, developer tooling, with `stats.telemetry_dropped` after a `--frames` run counting only real drops and lead-in clips lighting (M2, [#637](https://github.com/brylie/LoomDSP/issues/637)) |
| [Control modules](control-modules.md) | None (builds on [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) and [ADR-0072](../adr/0072-math-modules-are-single-purpose.md)) | Agreed, M3 |
| [Control ranges](control-ranges.md) | None (extends parameter mapping) | Agreed, M1 |
| [Copy, paste, and duplicate](clipboard.md) | None (builds on [ADR-0008](../adr/0008-patch-format-ron.md)) | Implemented, M1 |
| [Delay line and all-pass](delay.md) | [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md), [ADR-0002](../adr/0002-graph-execution-and-feedback.md), [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md), [ADR-0020](../adr/0020-inferred-channel-count.md) | Implemented, M1 |
| [Delay](delay-effect.md) | None (builds on [ADR-0020](../adr/0020-inferred-channel-count.md), [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md), and [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md)) | Agreed, M3 |
| [Designer brief](designer-brief.md) | None (links the tokens, decisions, and measuring rules a UI designer needs) | Agreed; the M2.5 token homes, floors, zoom, and motion lines Agreed at the M2.5 plan sign-off |
| [Devices plugged in and out](device-changes.md) | None (builds on [preferences](preferences.md)) | Agreed, M1 |
| [Drum](drum.md) | None (builds on [Physical instruments](physical-instruments.md)) | Implemented |
| [DSP algorithms](dsp-algorithms.md) | [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) | Implemented |
| [Dynamics, EQ, and Crossover](dynamics-eq-crossover.md) | [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) | Implemented, M2 |
| [Effect built-ins](effect-built-ins.md) | None (builds on [ADR-0043](../adr/0043-unpatched-means-normalled.md)) | Envelope filter, Tremolo, Harmonic tremolo, and Auto-pan Implemented, M3 |
| [Filters](filters.md) | None (builds on [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md)) | Agreed, M3 |
| [Frame meter](frame-meter.md) | None (extends the [M1 canvas benchmarks](../benchmarks/p1-canvas.md)) | Implemented, developer tooling, with the `lights` cause (M2, [#730](https://github.com/brylie/LoomDSP/issues/730)) |
| [Free places](free-places.md) | None (builds on [ADR-0010](../adr/0010-own-patch-canvas.md)) | Agreed and Implemented |
| [Generators](generators.md) | None (builds on [ADR-0081](../adr/0081-a-module-does-its-job-once.md)) | Growing Pattern, Melody Chain (a prototype that learns), Scale melody, and Changing melody Implemented, M3; Fugue waits for the Note cycle, M4 |
| [Instrument lab](instrument-lab.md) | None | Implemented, developer tooling |
| [Living systems](living-systems.md) | None (builds on [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md), [ADR-0037](../adr/0037-finite-inputs-hold-at-the-largest-finite-value.md), and [ADR-0043](../adr/0043-unpatched-means-normalled.md)) | Agreed, M3 |
| [M1 module ports and parameters](p1-modules.md) | None (builds on [ADR-0007](../adr/0007-polymorphic-signal-model.md)) | Agreed, M1 |
| [M2 module ports and parameters](p2-modules.md) | None (builds on [ADR-0007](../adr/0007-polymorphic-signal-model.md)) | Random, Chance, Phase reset, Euclidean rhythm, Selector, Phase shift and reverse, Macro, Spectrum Implemented, M2; Gate shaper ([#521](https://github.com/brylie/LoomDSP/issues/521)), Phase warp and mirror ([#576](https://github.com/brylie/LoomDSP/issues/576)) Implemented, M3; Pitch quantiser and Multi-lane sequencer Agreed, M3 |
| [MIDI learn](midi-learn.md) | None (builds on [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md) and [ADR-0013](../adr/0013-modules-carry-their-own-panel.md)) | Implemented, with mapping modes; device mappings Agreed, M3 |
| [Modulated delay](modulated-delay.md) | None (builds on [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) and [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)) | Implemented, M3 |
| [Modulation sources](modulation-sources.md) | None (builds on [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md), [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md), and [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)) | Implemented, M3 |
| [Modulation](modulation.md) | [ADR-0014](../adr/0014-modulation-without-cables.md) | Engine, parameter mapping, and editing slices 1 to 3 Agreed (M1); slice 2 built; decibel mapping Agreed (M2); assignment changes glide Agreed and built ([#762](https://github.com/brylie/LoomDSP/issues/762)); one Add modulation button per module in the inspector Agreed at the M2.5 plan sign-off ([#948](https://github.com/brylie/LoomDSP/issues/948)) |
| [Module browser](module-browser.md) | None (builds on [ADR-0010](../adr/0010-own-patch-canvas.md)) | Implemented, M1; the family icon in each row Agreed at the M2.5 plan sign-off ([#944](https://github.com/brylie/LoomDSP/issues/944)) |
| [Module data](module-data.md) | [ADR-0032](../adr/0032-module-data-in-typed-slots.md), [ADR-0024](../adr/0024-widgets-follow-the-kind-of-value.md), [ADR-0060](../adr/0060-loaded-audio-keeps-its-original.md), [ADR-0063](../adr/0063-audio-in-a-patch-is-flac.md), [ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md) | Agreed; built, but for recording, and limits and opening |
| [Module faces](module-faces.md) | [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md), [ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md) | Agreed; the response curve Implemented, M2.5 ([#946](https://github.com/brylie/LoomDSP/issues/946)), the number line and phase ring built in M2.5 ([#947](https://github.com/brylie/LoomDSP/issues/947)), with their M2.5 sections Agreed at the plan sign-off; the other nine faces M3 ([#951](https://github.com/brylie/LoomDSP/issues/951)); the Curve module's docked editor M3 ([#952](https://github.com/brylie/LoomDSP/issues/952)) |
| [Module help pages](help-pages.md) | None (builds on [ADR-0016](../adr/0016-ports-and-parameters-carry-their-own-text.md)) | Agreed and Implemented, M1; the family icon in the help overlay Agreed at the M2.5 plan sign-off ([#944](https://github.com/brylie/LoomDSP/issues/944)) |
| [Module test harness](module-test-harness.md) | [ADR-0002](../adr/0002-graph-execution-and-feedback.md) | Implemented, M1; reset check, shared check blind spots, all inputs at once, and changes during a render Implemented, M2 |
| [Note Cycle](note-cycle.md) | [ADR-0111](../adr/0111-a-note-cycle-plays-one-phrase.md) | Agreed, M3; not built |
| [Note editor](note-editor.md) | [ADR-0111](../adr/0111-a-note-cycle-plays-one-phrase.md), [ADR-0079](../adr/0079-data-editors-live-in-an-editor-host-with-two-placements.md) | Agreed, M3; not built |
| [Note effects and players](note-effects.md) | None (builds on [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md)) | Implemented, M3: shared rules, Pitch math, Note filter, Note variation, Note hold, Strum, Arpeggiator, Note repeat ([#997](https://github.com/brylie/LoomDSP/issues/997)) |
| [Note Join](note-join.md) | None (builds on [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md)) | Agreed, M3; not built |
| [Open, Save, and Save As](files.md) | None (builds on [ADR-0008](../adr/0008-patch-format-ron.md)) | Implemented, M1; recent files and dropping a file Implemented, M2 |
| [Oscillators](oscillators.md) | None (builds on [ADR-0007](../adr/0007-polymorphic-signal-model.md) and [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md)) | Implemented, M1; rule 2's phase replug fade Implemented ([#763](https://github.com/brylie/LoomDSP/issues/763)), 2026-11-15; the Phase Generator's purpose Implemented ([#712](https://github.com/brylie/LoomDSP/issues/712)), M3; hard sync Implemented ([#547](https://github.com/brylie/LoomDSP/issues/547)), M3 |
| [Output safety](output-safety.md) | [ADR-0019](../adr/0019-output-safety-stage.md) | Implemented, M1; rule 15 (fade in on restart) Agreed |
| [Panel widgets](panel-widgets.md) | [ADR-0024](../adr/0024-widgets-follow-the-kind-of-value.md) | Agreed, M2 and M3 (curve editing, step grid, waveform, and label are M3); fader, number, select list, XY pad, range, readout, meter on a display value, XY scope, level history, spectrum, and shape preview Implemented; the face widget and the three level-of-detail steps Agreed at the M2.5 plan sign-off ([#945](https://github.com/brylie/LoomDSP/issues/945) to [#947](https://github.com/brylie/LoomDSP/issues/947)) |
| [Panels](panels.md) | [ADR-0013](../adr/0013-modules-carry-their-own-panel.md), [ADR-0025](../adr/0025-one-design-language-and-derived-panels.md) | Module panels on tiles, level meters, and audio load Implemented (M1); labels and hover text Implemented; M1 additions: choice names, display value text, trigger lights, clock mark, and activity Implemented, load colour and keyboard Agreed; scope trace and resizable tiles Implemented; exposed parameters, scope slope, meter clip and hold, and output warnings Implemented (M2); exposed displays, a panel's saved format, the front panel, and the Panel pane in Play and Edit, a widget's inspector rows, exposing by drag, and the context menu's Expose items Implemented (M3, [#76](https://github.com/brylie/LoomDSP/issues/76)), the rest of the canvas context menu Agreed (M3.5); the light watcher's one thread and a trigger light starting dark, a running transport is not idle, the scope's wake rule and drawn size, the scope's non-finite samples, two meters on one output, and the far-edge growth rule with its meter rule Implemented (M2, [#619](https://github.com/brylie/LoomDSP/issues/619), [#730](https://github.com/brylie/LoomDSP/issues/730), [#637](https://github.com/brylie/LoomDSP/issues/637)); the M2.5 changes to level of detail, the tile layout, signal activity on ports, and the clock mark Agreed at the M2.5 plan sign-off ([#943](https://github.com/brylie/LoomDSP/issues/943) to [#945](https://github.com/brylie/LoomDSP/issues/945)); rest Draft |
| [Panic](panic.md) | None (builds on [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md) and [ADR-0019](../adr/0019-output-safety-stage.md)) | Agreed, M1 |
| [Patch library](patch-library.md) | [ADR-0084](../adr/0084-the-patch-library-is-served-as-static-files-from-the-project-site.md), [ADR-0085](../adr/0085-a-patch-credits-where-its-idea-came-from-never-as-author.md), [ADR-0088](../adr/0088-each-module-has-an-icon-in-a-file-of-its-own.md) | Agreed, M3.5 |
| [Patch metadata](patch-metadata.md) | [ADR-0023](../adr/0023-patch-licences-spdx-and-creative-commons.md) | Implemented, M2; the library browser's filters M3.5 |
| [Phaser](phaser.md) | None (builds on [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md), [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md), and [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)) | Agreed, M3 |
| [Phrase Sequencer](phrase-sequencer.md) | [ADR-0111](../adr/0111-a-note-cycle-plays-one-phrase.md) | Agreed, M3; not built |
| [Physical instruments](physical-instruments.md) | [ADR-0087](../adr/0087-build-from-published-methods-free-of-known-patents.md) | Outcome, limits, and way of working Agreed, 2026-12-15; the recipes and the architecture are open on purpose. The struck, plucked, shaken, and bowed families are built; the blown ones are not (M4) |
| [Plucked String](plucked-string.md) | None (builds on [Physical instruments](physical-instruments.md)) | Implemented |
| [Polyphony and voice allocation](polyphony.md) | [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md), refining [ADR-0020](../adr/0020-inferred-channel-count.md); [ADR-0045](../adr/0045-a-seeded-value-of-a-voice-is-the-same-on-both-sides.md) | Agreed, M2; the M3 sources are followed as checks only |
| [Port and parameter text](port-and-parameter-text.md) | [ADR-0016](../adr/0016-ports-and-parameters-carry-their-own-text.md) | Implemented, M1 |
| [Port ranges](port-ranges.md) | None (builds on [ADR-0007](../adr/0007-polymorphic-signal-model.md)) | Tier 1 Agreed (M1), Tiers 2 and 3 Agreed (M3.5) |
| [Release downloads](releases.md) | [ADR-0027](../adr/0027-prebuilt-release-downloads.md) | Agreed, M1 |
| [Reverb](reverb.md) | None (builds on [ADR-0020](../adr/0020-inferred-channel-count.md), [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md), and [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md)) | Agreed, M3 |
| [Routing modules](routing.md) | None (builds on [ADR-0036](../adr/0036-a-seeded-route-keeps-both-sides-together.md) and [ADR-0043](../adr/0043-unpatched-means-normalled.md)) | Agreed, M3 |
| [Sampling](sampling.md) | None (builds on [ADR-0069](../adr/0069-a-buffer-reader-owns-its-audio.md) and [ADR-0081](../adr/0081-a-module-does-its-job-once.md)) | Slice Map: Agreed, M3 |
| [Scale and tuning](scale-and-tuning.md) | [ADR-0033](../adr/0033-one-scale-and-tuning-per-patch.md) | Agreed, M3 |
| [Shaker](shaker.md) | None (builds on [Physical instruments](physical-instruments.md)) | Implemented |
| [Shapers and Drive](shapers.md) | None (builds on [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md), and [ADR-0043](../adr/0043-unpatched-means-normalled.md)) | Agreed, M3 |
| [Sound source built-ins](sound-source-built-ins.md) | None (built-ins are sub-patches, [built-in abstractions](sub-patches.md#built-in-abstractions-agreed-2026-11-14)) | Implemented, M3 |
| [Stereo cables](stereo.md) | [ADR-0020](../adr/0020-inferred-channel-count.md), [ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md), [ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md) | Agreed, M1 |
| [Stutter](buffer-repeat.md) | None (builds on [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) and [ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md)) | Implemented, M3 |
| [Sub-patches](sub-patches.md) | [ADR-0031](../adr/0031-sub-patches-stored-as-definitions-and-flattened.md), [ADR-0039](../adr/0039-editor-keeps-the-hierarchy-as-an-overlay.md), [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md) | Agreed, M2; the file, flattening, the editor, exposing, the library, and linking Implemented; roles, slots, and modes Implemented; empty-slot swaps inside a stack Implemented ([#768](https://github.com/brylie/LoomDSP/issues/768)) |
| [Subharmonic](subharmonic.md) | None | Agreed, M3 |
| [Tape](tape.md) | None (builds on [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) and [ADR-0043](../adr/0043-unpatched-means-normalled.md)) | Implemented, M3 |
| [Telemetry](telemetry.md) | [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md) | Implemented, M1; the scope's wake rule at its drawn size, the early drain when the watch list changes, clip news by meter, and non-finite samples on a scope Implemented (M2, [#730](https://github.com/brylie/LoomDSP/issues/730), [#619](https://github.com/brylie/LoomDSP/issues/619), [#637](https://github.com/brylie/LoomDSP/issues/637)) |
| [Transient parameters](transient-params.md) | None (builds on [ADR-0008](../adr/0008-patch-format-ron.md)) | Agreed, M1 |
| [UI layer](ui-layer.md) | [ADR-0041](../adr/0041-own-ui-layer.md) | Agreed and implemented, M2. The open by-hand criteria are checked in Manual QA (#643, #961, and the AccessKit listening check in #960); the idle criterion read with the transport stopped, or no light it drives on screen, Agreed (M2, [#730](https://github.com/brylie/LoomDSP/issues/730)); the `kudelma-style` crate, the system's motion setting, selection with focus, and the face's IDs and nodes Agreed at the M2.5 plan sign-off ([#942](https://github.com/brylie/LoomDSP/issues/942), [#943](https://github.com/brylie/LoomDSP/issues/943), [#946](https://github.com/brylie/LoomDSP/issues/946)) |
| [Undo and redo](undo.md) | None (builds on [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md)) | Implemented, M1 |
| [Unknown modules](unknown-modules.md) | None (builds on [ADR-0008](../adr/0008-patch-format-ron.md)) | Agreed, M1 |
| [Visual system](visual-system.md) | [ADR-0025](../adr/0025-one-design-language-and-derived-panels.md), [ADR-0052](../adr/0052-signal-colour-and-shape.md), [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md), [ADR-0054](../adr/0054-one-style-definition-in-its-own-crate.md), [ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md), [ADR-0088](../adr/0088-each-module-has-an-icon-in-a-file-of-its-own.md) | Implemented, M1; signal colours and shapes, and module anatomy, Agreed, built in M2.5 ([#942](https://github.com/brylie/LoomDSP/issues/942) to [#945](https://github.com/brylie/LoomDSP/issues/945)); the style definition, surfaces, jacks, selection and focus, marks on controls, level of detail, default zoom, family icons, the inspector, and the token export and gallery Agreed at the M2.5 plan sign-off ([#942](https://github.com/brylie/LoomDSP/issues/942) to [#945](https://github.com/brylie/LoomDSP/issues/945), [#948](https://github.com/brylie/LoomDSP/issues/948), [#949](https://github.com/brylie/LoomDSP/issues/949)); the token export, the gallery, one reference, and the checklist for a new module Implemented with #949; one module at a time Implemented (2026-12-03) |
| [Wavetables](wavetables.md) | [ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md) | Agreed, M3 |
| [Web player](web-player.md) | [ADR-0089](../adr/0089-the-website-plays-a-patch-with-the-real-engine.md) | Implemented |
| [Zoom to icons](zoom-to-icons.md) | None (builds on [ADR-0088](../adr/0088-each-module-has-an-icon-in-a-file-of-its-own.md)) | Agreed, M3 |
<!-- keep-sorted end -->
