# Test redundancy review: whole suite

- **Kind:** Research snapshot. Non-normative.
- **Date:** 2026-12-08, on `main` at `1f06ecef5` (after #1119).
- **Follows:** [2026-11 test health review](2026-11-test-health-review.md).
- **Used by:** the maintainer's choice of cuts. Nothing is cut yet.

A review of the `review-tests` kind with one question: which tests prove a claim that another test already proves? For each candidate it gives the measured cost, the claim, the test that already covers it, and what would go uncaught if it went. The maintainer decides from this list.

## Method

- **Times:** CI run 48130795236 (#1119), its Coverage job on Linux, with coverage instrumentation, before the four-shard split. The log holds 8,794 tests (17 skipped). Their times add up to 2,301 s; nextest's wall time was 575.8 s. Coverage runs 3 to 10 times slower than a plain local run.
- **Measured and estimated:** the swept tests run in parts (`in_part`, index modulo 6), and the log has one time per part. A part covers about 14 modules, so the log cannot split a part's time by module. Delay (index 22) falls in part 5 of each sweep and Reverb (index 23) in part 6, and those two parts take most of each sweep's time. A saving marked "est." is an estimate from that.
- **Search:** the slowest 150 tests, and `git grep` for loops over the registry (`browsable()`, `registry(true)`, `loom_modules::ALL`, `for descriptor in`, `for kind in`), `EVERY_MODE`, `BLOCK_SIZES`, `examples/patches`, and `read_dir`. Each overlap was checked by reading both tests and the code they reach.
- A subagent did the search; the coordinating session checked the transport readers (below) by hand.

## Summary

| # | Test (family) | CI s | Est. s saved | Covered by | Confidence |
|---|---|---|---|---|---|
| 1 | extreme `*_when_playing` (4 sweeps x 6 parts) | 67.5 | ~60 | the matching `*_when_stopped` sweeps, for modules that do not read the transport | medium |
| 2 | non_finite `*_when_playing` (2) and `on_the_bar_wrap` (3 sweeps x 6 parts) | 86.9 | ~50 | the stopped sweeps, for modules that do not read the transport | medium |
| 3 | copy_state `every_playing_module_hands_over_its_state_after_the_wrap` (6 parts) | 31.0 | ~28 | `..._on_the_wrap`, one frame earlier on the same render, for modules with no wrap detector | medium |
| 4 | pane::edit values: keys and screen reader (12 parts), pointer (6 parts) | 68.3 | ~25 to 30 | the same tests on module 2 of the same patch (modules 1 and 2 are both `test.panel`) | medium |
| 5 | reset `*_when_playing` (2 sweeps x 6 parts) | 29.6 | ~27 | the matching stopped sweeps, for modules that do not read the transport | medium |
| 6 | gallery `every_gallery_view_records_the_same_twice` (4 parts) | 16.8 | 16.8 | `no_gallery_view_reads_a_font`, which also draws every view twice and compares exactly | high (overlap), medium (cut) |
| 7 | inspector walk, `large_part_1..6` | 24.5 | ~16 | the same check on one tile per module kind | low to medium |
| 8 | `transport_stays_in_step_for_an_hour` | 10.6 | 10.6 | `bar_phase_after_one_hour_is_within_one_sample` (0.007 s), for the arithmetic only | low to medium |
| 9 | modules `match_keeps_a_minus_6_db_sine_at_its_level` | 10.5 | ~7 | `loom-dsp` `the_match_keeps_a_minus_6_db_sine_at_its_level` | medium |
| S | style scan: three tests that run the full scan but use only its file list | 31.4 | ~30 | the same claims, cheaper; not a redundancy | high |

Rows 1 to 9 save about 240 s of test time, about 10% of 2,301 s. Row S saves about 30 s more and drops no claim.

Rows 1, 2, 3, and 5 are **narrowings, not cuts**. Each keeps the playing run for the modules that read the transport and drops it for the rest. `module-test-harness.md` names every one of them, so each needs a spec change.

## The fact behind rows 1, 2, 3, and 5

A stopped run and a playing run of one module give bit-identical renders when all three hold:

1. The module never calls `ctx.transport()`.
2. No input with a transport port default (`BarPhase`, `BeatPhase`, `Playing`) is left unpatched in the run.
3. The two harnesses differ only in whether the transport runs.

**Who reads the transport.** `ProcessContext::transport()` (`crates/loom-core/src/module.rs:299`) is the only way in. In `crates/loom-modules/src`, seven modules call it:

- Transport (`transport.rs:344`), Clock (`clock.rs:456`), and Chord (`note/chord.rs:547`) read its position.
- Phase (`phase.rs:247`, `:517`) and Gate (`gate.rs:251`) read whether it plays, and only when their phase input is on its port default.
- Delay (`fx/delay.rs:698`) and Gate Shaper (`gate/shaper.rs:378`) read only its tempo and bar length.

Transport port defaults are on the Phase family, Warp, LFO, Gate, Step Select, and Chord. Harness rule 3 fills them from the transport (`loom-test/src/lib.rs:1351`). The default harness transport is stopped, at 120 BPM in 4/4 (`loom-test/src/lib.rs:222`).

**Condition 3 per file:**

- `extreme.rs:342` and `reset.rs:18` change only whether the transport runs, at the same tempo. So Delay and Gate Shaper render the same stopped and playing there. That matters: Delay and Reverb are the costly modules of parts 5 and 6.
- `non_finite.rs:23` uses `playing_short_bar()`, at 260 BPM in 1/4, with a different length and, for the wrap run, another start frame. So Delay and Gate Shaper must stay in its playing runs.
- `copy_state.rs` has no stopped run on port defaults. So `mid_cycle` duplicates nothing; only `on_the_wrap` and `after_the_wrap`, one frame apart on the same render, overlap.

**What goes uncaught after any of these narrowings:** a future module that calls `ctx.transport()` and has no transport port default. The narrowed sweep would skip its playing run unless someone adds it to the list. The [2026-11 review](2026-11-test-health-review.md) records these sweeps as deliberate for that reason: they cover modules not yet written.

**A safe form of the narrowing:**

- A follower predicate from the descriptor: any input with a transport port default, or the Transport role.
- A short list of the direct readers above.
- A source-scan test that fails when a file under `loom-modules/src` calls `ctx.transport()` and its module is not on the list, in the way the style scan works.

With that test, the uncaught case above is caught.

## Details

### 1. extreme: the four playing sweeps (est. ~60 s of 67.5 s)

- **Tests:** `loom-modules::integration extreme::` `every_module_survives_with_default_inputs_when_playing` (9.2 s, `extreme.rs:394`), `every_module_survives_with_busy_inputs_when_playing` (9.0 s, `:406`), `every_module_survives_every_input_huge_with_default_inputs_when_playing` (26.2 s, `:441`), `every_module_survives_every_input_huge_with_busy_inputs_when_playing` (23.1 s, `:453`). Six parts each. The extreme family has 76 tests and 184.5 s in all.
- **Claim:** every DSP module survives huge finite inputs, each input alone and all at once, on a playing transport.
- **Covered by:** the stopped twins at `extreme.rs:388`, `:400`, `:435`, and `:447`, for every module that does not read the transport. In the busy runs every input is connected, so no port default is read.
- **Uncaught if narrowed:** the future direct reader. Nothing else found.
- **Spec:** `module-test-harness.md`, rules on extreme inputs ("with the transport stopped and running"). A spec change is needed.

### 2. non_finite: two playing sweeps and the bar wrap (est. ~50 s of 86.9 s)

- **Tests:** `non_finite::every_module_recovers_with_default_inputs_when_playing` (28.7 s, `non_finite.rs:90`), `every_module_recovers_with_busy_inputs_when_playing` (29.7 s, `:98`), `every_module_recovers_on_the_bar_wrap` (28.5 s, `:68`). Six parts each. The family has 34 tests and 141.0 s in all.
- **Claim:** every module recovers from NaN or infinity on a playing transport, and when the bad frames span the bar wrap.
- **Covered by:** the stopped sweeps (`non_finite.rs:76`, `:82`), for modules that read neither the transport nor its tempo. Their playing renders equal the stopped ones up to frame 12,000.
- **Keep in the playing runs:** Delay and Gate Shaper, whose synced times differ at 260 BPM, and the followers. **Keep in the bar wrap run:** only the bar followers. Delay and Gate Shaper see no wrap, and their 260 BPM case stays in the default-inputs playing run.
- **Est. saving:** about 26 s from the wrap run, and 13 to 14 s from each playing sweep, since Delay stays.
- **Uncaught if narrowed:** the future direct reader. The negative test `non_finite/wrap.rs` reads `BarPhase` on its port default, so it still runs.
- **Spec:** `module-test-harness.md` rule 8 ("stopped and playing") and the bar wrap line. A spec change is needed.

### 3. copy_state after the wrap (est. ~28 s of 31.0 s)

- **Test:** `copy_state::every_playing_module_hands_over_its_state_after_the_wrap` (31.0 s, `copy_state.rs:189`, six parts). The family has 36 tests and 117.3 s in all.
- **Claim:** a copy on the frame after the bar wrap keeps the pending trigger and flash state.
- **Covered by:** `..._on_the_wrap` (31.2 s, `copy_state.rs:183`), on the same render, copied one frame earlier. MIDI events end at frame 6,000, so nothing else happens near the wrap. The spec's reason for the second frame ("a wrap detector looks back only one frame") applies only to wrap followers.
- **Keep:** `on_the_wrap` for every module (the only copy after every note-off, so it covers release state) and `mid_cycle` (the only copy run on port defaults).
- **Uncaught if narrowed:** the future direct reader, and a non-follower whose state differs between frames 11,077 and 11,078 in a way a copy loses. None was found.
- **Spec:** `module-test-harness.md`, "Copies on the wrap". A spec change is needed.

### 4. pane::edit values: one module listed twice (est. ~25 to 30 s of 68.3 s)

- **Tests:** `loom-app pane::edit::tests::values::keys_and_a_screen_reader_change_no_value` (49.4 s, 12 parts, `values.rs:209`) and `the_pointer_changes_no_value` (18.9 s, 6 parts, `:100`).
- **Claim:** in Edit mode, no key, screen-reader action, or pointer gesture changes a value, for every kind of control (`panels.md`).
- **Overlap:** `every_kind()` (`values.rs:8`) takes every parameter of every module in `examples/dev/test-widgets.ron`. Modules 1 and 2 are both `test.panel@1`, with 22 parameters each, so every control kind appears twice. Module 2 holds a modulation assignment on each kind of control; module 1 holds none.
- **Change:** take only modules 2, 3, and 4 in `every_kind()`. Setup is about 0.45 s per part, so most of the cost is per item.
- **Uncaught:** a control that changes value in Edit only when it has no assignment, if module 2 has no unassigned control of that kind. Module 2 has several unassigned knobs, but not every kind was checked.
- **Spec:** `panels.md` names both tests; the claim survives, so no spec change.

### 5. reset: the two playing sweeps (est. ~27 s of 29.6 s)

- **Tests:** `reset::reset_clears_every_module_on_busy_inputs_when_playing` (15.5 s, `reset.rs:66`) and `..._on_default_inputs_when_playing` (14.1 s, `:78`), six parts each. The family has 26 tests and 59.0 s in all.
- **Claim:** `reset()` returns each module to its start on a running transport.
- **Covered by:** the stopped sweeps (`reset.rs:60`, `:72`), for modules that do not read the transport.
- **Uncaught if narrowed:** the future direct reader.
- **Spec:** `module-test-harness.md`, reset ("stopped and running"). A spec change is needed.

### 6. gallery: drawn twice by two tests (16.8 s)

- **Test:** `loom-app gallery_tests::every_gallery_view_records_the_same_twice::part_1..4` (16.8 s). The gallery family has 24 tests and 52.9 s in all.
- **Claim:** each view records the same lines twice in one process: no wall clock, thread timing, or map order.
- **Covered by:** `no_gallery_view_reads_a_font` (16.9 s), which also draws every view twice in one process, with the interface font and then the system monospace font, and requires the two line lists to be equal. A view that depends on the clock, a thread, or a map's order differs between those draws too.
- **Uncaught:** nothing in detection, but the failure would wrongly say "reads a font". To keep a clear message at no cost on a pass: when the two draws differ, draw the interface version once more and say which it is. `views_match_their_references` and `role_coloured_text_takes_a_text_role` could share the same draws too; today all four tests draw every view again.
- **Spec:** `visual-system.md` names `every_gallery_view_records_the_same_twice`. A spec change is needed.

### 7. inspector walk: the large patch per tile (est. ~16 s of 24.5 s)

- **Test:** `loom-app inspector::panel::tests::every_inspector_node_is_named_placed_and_acts::large_part_1..6` (24.5 s, `inspector/panel/tests.rs:1068`).
- **Claim:** every inspector node has an allowed role, a name, a value, and acts (`ui-layer.md`).
- **Overlap:** `polysynth-large.ron`, the only example over 16 KB, has 97 modules of 31 kinds. The walk selects every tile, so each kind's inspector is checked about three times. Ten of its kinds are in no other example, so the patch must stay.
- **Change:** visit one tile per module kind in the large patch, plus the empty, two-tile, and sub-patch selections.
- **Uncaught:** an inspector row that breaks only for some instances of a kind, for example one about a tile's connections or assignments. `check_column` reads the whole column, connections included.
- **Spec:** the claim survives, so no spec change.

### 8. transport for an hour (10.6 s)

- **Test:** `loom-core::integration transport::transport_stays_in_step_for_an_hour` (`crates/loom-core/tests/transport.rs:188`).
- **Claim:** after one hour at 120 BPM and 48 kHz, the bar phase at the last sample is within one sample of exact (`clock.md`).
- **Covered by:** `bar_phase_after_one_hour_is_within_one_sample` (0.007 s, `crates/loom-core/src/transport/tests.rs:6`), for the arithmetic alone.
- **Uncaught:** a fault in how the engine counts frames over many buffers, such as an `f32` frame counter or a step added per block. AGENTS.md's rule "read the transport's position per frame" has this test as its end-to-end guard. A cheaper form is a way to start the engine's frame counter near the hour; that is a rework, not a cut.

### 9. shaper match through the module (est. ~7 s of 10.5 s)

- **Test:** `loom-modules distort::shaper::tests::match_keeps_a_minus_6_db_sine_at_its_level` (`distort/shaper/tests.rs:246`).
- **Claim:** through the whole module, Match keeps a -6 dBFS sine within 0.5 dB (2.6 dB for Harmonic) over the drive range.
- **Covered by:** `loom-dsp shaper::tests::the_match_keeps_a_minus_6_db_sine_at_its_level` (6.0 s, `loom-dsp/src/shaper/tests.rs:464`), at every step and half-step, through the same `match_table::gain` the module calls. The module test adds the wrapper (smoothing, DC blocker, tone, mix, output) and runs 17 drive steps per curve and frequency, each on a 1.2 s render.
- **Change:** keep the module test at 3 to 5 drive values.
- **Uncaught:** a wrapper fault that shows only at some drive steps in between. The wrapper does not depend on the step.
- **Spec:** neither test is named in `docs/`.

### S. The style scan: same claims, cheaper (est. ~30 s)

- **Tests:** in `crates/loom-app/src/style/tests.rs`: `the_scan_reads_each_crates_sources_and_no_tests` (10.3 s, `:722`), `the_canvas_mixes_live_in_the_definition` (10.5 s, `:743`), `the_arc_shape_is_built_only_as_arc_shape` (10.6 s, `:767`).
- **Cause:** each calls `scanned()`, the full literal scan of every source file, and uses only its file list. The two canvas tests then read each file again. `no_style_is_written_outside_the_definition` (10.7 s) needs the full scan and keeps it.
- **Change:** a `scanned_paths()` that lists the files without scanning them, for the three tests. Every claim stays.

## Looked at, not redundant

- **extreme, each input alone against all at once:** different claims. An overflow needs two huge inputs together, and the all-at-once runs go through every choice option.
- **extreme `every_module_stays_finite_turned_up_*`** (19.5 s): the only sweep with parameters at their maximum.
- **extreme `every_all_input_exception_is_needed`** (27.0 s): the reverse check, proving each exception is still needed. Costly, not a duplicate.
- **non_finite, default against busy inputs:** busy edges line up with the bad frames, so the claims differ.
- **copy_state `every_module_hands_over_its_state`** (busy, 10.8 s): the only copy run on busy inputs.
- **`every_example_patch_matches_its_reference`** (17.7 s): guards block-size invariance (hard rule 2) and the reference renders; the spec names all four block sizes.
- **Other example-patch walks** in `loom-patch` and `loom-app`: each makes its own claim, and all but `changed_example_patches_load_safely` (5.7 s) take under 0.7 s.
- **Reverb** (211.6 s in all): the output bound and fall time (integration) and the peak inside the lines (unit) are different claims; held and swept Size differ.
- **Delay effect** (87.8 s): bounds per mode differ, and holding at full feedback is its own claim.
- **Module sheets, gallery references, role-coloured text, inspector coverage guard, scripted keys per overlay, audio data counts, the Tab walk:** each the only test of its claim.
- **`no_alloc` tests:** guard hard rules 1 and 2.

## Fixed beside this review

`module-test-harness.md` said "Only Clock and Transport read the transport directly". Seven modules do (above). Fixed in #1120, with the bar wrap numbers (260 BPM, frame 11,077, bad frames from 11,073).
