---
name: review-dsp
description: Review one change to Kudelma's signal code for whether the signal is right and safe on the audio thread. Checks fit with published theory (with sources the reviewer opened), aliasing and band-limiting, numeric range, denormals, NaN and Inf, parameter smoothing and reported glide, block-size invariance, determinism and seeded randomness, the real-time rules, state handover on a schedule swap, portability of the engine crates, tests that would fail on a named plausible mutation, departures from usual DSP practice, each named and explained, and whether the change's claims in its docs hold. Returns a verdict of ready, revise or rethink with numbered findings (file:line, severity, the concrete failure). Use whenever the user asks for a DSP, signal, audio-thread, real-time, aliasing, or "is this filter right" review of a branch, a pull request, a plan, or a merged commit, or a change touches crates/kudelma-dsp, module process code in crates/kudelma-modules, the engine in crates/kudelma-core or crates/kudelma-rt, or an example or built-in patch that forms a signal path. Not for a whole-workspace audit (review-architecture), the test suite's health (review-tests), or how a module looks (ux-review).
argument-hint: "[a pull request, branch, commit range, or plan]"
---

# DSP and real-time review

Most signal bugs still build and still pass the shared checks. A curve that clicks at the end of every stage, a test whose expected value comes from the code under test, a smoother that steps on the first modulation: each needs someone who reads the signal, not the types. This review is that reader, for one change.

The maintainer is not a DSP expert. So a departure from usual practice is always named, with what the usual practice is and why the change differs, even when the departure is fine.

## Scope

$ARGUMENTS

(If the line above is empty or a placeholder, the scope is in the request.)

- **A pull request, branch, or commit range:** review its diff. Read files at the reviewed commit (`git show <sha>:<path>`), so line numbers match. If a squashed commit holds several pieces of work, say which you reviewed and which you did not.
- **A plan:** review the design against the same checklist, and say which items can only be checked once code exists.
- **It runs when** the change touches `crates/kudelma-dsp`, `crates/kudelma-rt`, `process`, `tick`, `reset`, `copy_state_from`, or `param_glide` code in `crates/kudelma-modules`, the engine and compiler in `crates/kudelma-core`, or a patch that forms a signal path: an example in `patch-library/patches` or a built-in in `crates/kudelma-app/library`. In a patch, the graph is the algorithm, so review it as code. For any other change, say that it is out of scope and stop.

## Ground rules

- **Clean room** ([ADR-0018](../../../docs/adr/0018-clean-room-module-development.md)). Judge against papers, textbooks, and standards. Never open another audio project's source code, even when a search leads there. Never copy another product's control names, layouts, or text into a finding.
- **Open what you cite.** Name the source, the section, and what it says. A claim from memory is marked "from memory, not checked", as the reviewer has no other way to tell the two apart.
- **Say what you ran and what you did not.** Read-only commands and scratch programs outside the repository are fine. Build or test only when a finding depends on it.
- **Review only.** Do not edit files, commit, or comment on GitHub.

## Checklist

Read the linked section before you judge an item. Each is the living rule; this list only says what to look for.

1. **Theory.** Does the algorithm match its cited sources, and does the code's doc comment cite them, or say that it is built from first principles and show the working? Is there a test against the theory itself (a closed form, a known response, a value worked out apart from the code), not against the code's own output? A pinned value taken from the code's own output is a fine check across machines, but it is not the theory test. ([Adding an algorithm](../../../docs/design/dsp-algorithms.md#adding-an-algorithm), [explainers](../../../docs/learn/README.md))
2. **Aliasing.** Does anything make edges, jumps, or new harmonics: a shaper, a hard sync, a reset, audio-rate modulation, a nonlinearity in a feedback path? Is it band-limited, and measured? ([Two layers for band-limited shapes](../../../docs/design/dsp-algorithms.md#two-layers-for-band-limited-shapes), [Distortion and aliasing](../../../docs/learn/distortion-and-aliasing.md))
3. **Numbers.** The input range is stated and `debug_assert!`ed. Huge finite inputs hold at the largest finite value. A non-finite input does not stay in the state. Denormals are flushed where a filter can run on silence for a long time. `f32` state that adds small steps to a large value stalls; `f64` is the fix. ([Guards](../../../docs/design/dsp-algorithms.md#guards), [What a caller must do](../../../docs/design/dsp-algorithms.md#what-a-caller-must-do), [Huge finite inputs](../../../docs/design/module-test-harness.md#huge-finite-inputs), harness rule 8)
4. **Smoothing, glide, and gain.** Every continuous parameter that would click is smoothed. A gain applied after a state that it is meant to normalise, such as a makeup gain after a feedback loop, jumps when its control moves while the state rings: check where each gain sits against the state it scales. A value used in two places is clamped the same way in both. A level meant to stay even stays even across the whole range of each control, not only at the default. A module that smooths reports its glide in `param_glide`, and `reset()` snaps smoothing to its targets. ([Live patching](../../../docs/design/live-patching.md#rules), rules 2 and 7; [modulation rule 9](../../../docs/design/modulation.md#rules))
5. **Block size.** Nothing is computed once per block that should be computed per frame. The transport position is read per frame, never added up. ([Block-size invariance](../../../docs/learn/block-size-invariance.md), [Adding a module](../../../CONTRIBUTING.md#adding-a-module), step 7)
6. **Determinism.** Random sources take a seed and declared streams. Values that must match on every machine use `exact`, not the platform's `sin`, `exp`, `log`, or `powf`, and so do the values fed into `exact`. No iteration over a hash map changes an output. ([What a caller must do](../../../docs/design/dsp-algorithms.md#what-a-caller-must-do), [Repeatable randomness](../../../docs/learn/repeatable-randomness.md))
7. **Real time.** Nothing reachable from `process` or `tick` allocates, frees, locks, waits, prints, or does I/O. Look for hidden allocation: `collect`, `format!`, `to_vec`, `clone` of a `Vec`, a `Box`, a derived `clone_from`. ([Rules for audio code](../../../CONTRIBUTING.md#rules-for-audio-code), [Real-time safety](../../../docs/learn/real-time-safety.md))
8. **State handover.** `copy_state_from` hands over all of the state, including wrap and edge detectors and smoother positions, and never allocates. The one exception is a seeded random generator: a copy re-derives it from its seed and channel, so the two sides do not play the same numbers ([stereo](../../../docs/design/stereo.md#state-of-copy-1), rule 27). `reset()` returns to a new instance. ([Live patching](../../../docs/design/live-patching.md#rules), rules 1 and 6; [Reset returns a module to its start](../../../docs/design/module-test-harness.md#reset-returns-a-module-to-its-start))
9. **Portability.** No threads, files, clocks, environment, or audio APIs in the portable crates, and no new dependency in `kudelma-dsp`. ([Portable crates](../../../docs/dev/architecture.md#portable-crates), [Checks](../../../docs/design/dsp-algorithms.md#checks))
10. **Tests that catch a mutation.** For each new test, name one plausible wrong build it would fail, such as a flipped sign, an off-by-one frame, a dropped term, a skipped wrap, or a swapped pair of inputs. Then name a plausible wrong build that no test fails. Watch for tests that read only `abs`, RMS, or a magnitude (a sign flip passes) and bands measured from the build's own output. Check that a shared check over every module really reaches the new state. A reference render the change moves needs a reason: check that the move fits the paths the change touched and the test's own tolerance. ([Blind spots in the shared checks](../../../docs/design/module-test-harness.md#blind-spots-in-the-shared-checks), [Adding an algorithm](../../../docs/design/dsp-algorithms.md#adding-an-algorithm), step 7)
11. **Departures.** List each choice that differs from usual DSP practice: a mapping, a curve, a range, a filter type, a delay, a quality level. Give the usual practice, the change's reason, and whether the spec states it. A departure with no stated reason is a finding.
12. **Claims.** Each claim the change makes in a spec, explainer, or doc comment holds everywhere it says. If it says "every machine" or "every level", search for code that does the same thing another way (`git grep`) and for the inputs it depends on. Names in a spec refer to things that exist.

## Output

First line, exactly one of `Verdict: ready`, `Verdict: revise`, or `Verdict: rethink`. Then one line on how you read "DSP" for this change, and one on what you ran.

Then numbered findings, most severe first, under **Must change**, **Should change**, **Small items**, and **Ask the maintainer**. Each finding gives:

- `path:line` at the reviewed commit;
- the concrete failure: the input or setting, and the wrong output, with a number where you measured one;
- the fix, with one recommendation.

Close with **What holds up**: the checklist items you checked and found sound, so a clean area reads as checked, not skipped.

## In Claude Code

Any coding agent can follow the checklist and output above. This part is for Claude Code only. There the user can run it as `/review-dsp`, and it can run in Foundry as an extra perspective named `dsp`. The oversight agent spawns `foundry:reviewer` with the stage, the diff, and the instruction to read this file and review from its checklist, then records the verdict with `review_record` under the perspective `dsp`. An extra perspective is shown but not counted, so this review gates nothing. Keep it that way until it has proved itself over several batches; only then may the maintainer add it to the `reviewers` setting. Other planned skills, and where skill files live, are in [review skills](../../../docs/dev/review-skills.md).
