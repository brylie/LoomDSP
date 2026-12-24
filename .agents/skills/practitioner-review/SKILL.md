---
name: practitioner-review
description: Run a practitioner review of Kudelma on a lens card a person has agreed. Builds the card's challenge patches as Kudelma RON patches, checks, renders, and measures them with the command-line tool, answers every card question yes, no, or "yes, but" with evidence, keeps a stuck log sorted into the card's six kinds, drives the first build live in the app one voice at a time, and checks whether the help pages, explainers, and example patches teach the practice. Writes a dated research snapshot per challenge, and lands small fixes in the same pull request. Use whenever the user runs /practitioner-review, or asks to "run the lens card", "build the challenge patches", "do a practitioner review", "can someone who makes X make it in Kudelma", "test the modules against a real practice", or to repeat the generative pilot for another practice, even if they don't say "practitioner". Accepts a lens card path and the steps to run. Not for writing the practitioner snapshot or the lens card (a person does that, with references/making-a-lens.md), for one module's design (review-modules), or for the app's look and feel on its own (ux-review).
argument-hint: "LENS_CARD [--steps patches,live,teach]"
---

# Practitioner review

The goal: see whether we can make a similar patch with our own primitives, while drawing inspiration from practitioners. Each challenge asks one question: can our modules make a patch with the same kind of musical result as the practice (the same roles, motion, and form), quickly?

"Similar" means similar in what you hear and how it grows. It never means the same wiring. So the goal stays clean-room:

- The aim is the result, heard and described in our own words.
- Build it from the card's techniques, with our own modules and our own choices.
- Never copy a source's chain module by module, and never copy its settings, layout, or names.

Module reviews ask whether each module is right. A practitioner review asks whether the module collection lets someone with a real practice make what they make, quickly and live, and teach it. A module can pass every test and still take nine modules to do what a practice does in one breath. Only building the music shows that.

A review has five steps. A person does the first two; this skill runs steps 3 to 5.

1. **The snapshot.** A dated research snapshot of one practice, from public sources, in our own words.
2. **The lens card.** The practice turned into questions in Kudelma's words, with no names.
3. **Challenge patches.** Two or three patches built from the card's techniques, each measured and each with a stuck log.
4. **The live run.** The first challenge built in the running app, one voice at a time.
5. **The teaching check.** Whether our help pages, explainers, and example patches carry the practice's ideas.

Steps 1 and 2 need a person's judgement on sources, so nothing here automates them. If the user asks for a new lens, point them to [references/making-a-lens.md](references/making-a-lens.md) and [references/lens-card-template.md](references/lens-card-template.md), and stop.

The pilot is the model for everything below: the lens card `docs/research/2026-12-12-lens-generative-voice-by-voice.md` and its first challenge, `docs/research/2026-12-12-practitioner-review-drifting-bed.md`, with `patch-library/patches/drifting-bed.ron`. Read both before you start.

## Scope

$ARGUMENTS

(If the line above is empty or reads as a placeholder, the scope is in the request.)

- **A lens card path:** run steps 3 to 5 on it. `--steps` picks a subset, for example `--steps patches` for step 3 only.
- **A card with no "Agreed" from a person:** stop. Ask the user whether Brylie agreed the card. A card nobody agreed turns a guess into a build.
- **No card named:** list the lens cards in `docs/research/` (`ls docs/research | grep lens-`) and ask which one.

## Ground rules

- **Clean room (ADR-0018).** Work from the card, never from the practitioner's material. Do not open the snapshot's sources, and do not copy a recipe, a patch layout, or a module list from them. A challenge patch starts from the card's techniques, never from one video or one piece. Never describe anything as "in the style of" a person.
- **Never role-play the practitioner.** No reviewer speaks as them, guesses what they would say, or judges by what they would like. A lens is a way of looking, not a person.
- **Names stay in the snapshot.** The practitioner's name, and the names of products and third-party modules, appear only in the snapshot. Patches, reports, commits, issues, and this skill's output use Kudelma's words and describe the technique ("a slowly drifting generative bed").
- **Evidence for every answer.** A patch line, a step count, a render with its command, or a measured number. "Yes" with no evidence is not an answer.
- **This skill writes.** Unlike review-modules and ux-review, it builds things: challenge patches, their reference renders and test entries, the report, and small fixes. Everything goes on one branch and into one pull request.
- **Sub-agents only review.** You may give each step, or each challenge, to a read-only reviewer sub-agent in parallel. The coordinating session makes every edit, runs every render it cites, and writes every report.
- **Fix, don't file.** A small fix the review finds (a help line, a default, a missing latch) lands in the same pull request, with a spec change first if it changes behaviour (AGENTS.md, Spec first). Nothing is filed as an issue without Brylie: draft the issue text and show it to Brylie first.
- **The report never changes after it merges.** It is a dated research snapshot. A later run writes a new one and compares.
- **Shared machine.** Build at low priority, in this worktree's own target folder. Stop only your own processes, by ID.

## 3. Challenge patches

The card lists two or three challenges, each with the questions it answers. Build them one at a time.

### Build

1. Read the card's techniques for this challenge, and the questions it answers. Write down, before building, which module you expect to use for each technique. That list is what the stuck log is measured against.
2. Write the patch as RON in `patch-library/patches/<challenge-name>.ron`, with Kudelma modules only. The name describes the technique, never a person. Start the file with comments that say, row by row, what each voice is and why, and end them with tasks for the learner, as the pilot patch does. The patch is a teaching example, not only a test.
3. Lay tiles out by rows, one voice a row. Tile positions are in pixels and tile sizes in grid units plus a frame, so hand-written positions overlap easily. Open the patch with `--screenshot` to see it.
4. Check it: `kudelma check patch-library/patches/<name>.ron`. A warning counts. An old module version loads with only a warning and then makes no sound in a render.

Build the release `kudelma` first, in the background: `nice -n 10 cargo build --release -p kudelma-cli`. [The command list](../../../docs/dev/commands.md#the-command-line-tool) has the forms used below.

### Measure

- **Render** the patch: `kudelma render PATCH -o OUT.wav --seconds N`, into your scratchpad, never the repository.
- **Analyze** it: `kudelma analyze OUT.wav --max-peak 0.8913 --max-dc 0.001`, plus any check the card names. Read `kudelma analyze --help` first. The card may ask for a long run (the pilot asked for an hour). Do that render in the background. A check for silence is `--max-silence SECONDS --silence-below DBFS`, which fails when every channel stays below the level for longer than that.
- **Read a control signal** by copying the patch to the scratchpad, routing that signal to the output, and rendering it at a low sample rate (`--sample-rate 1000`). That is how the pilot read chord changes and rest gates.
- **A measure the command-line tool lacks** (a stuck set of pitches, for example) is itself a finding, for the command-line tool. Measure it once in the patch itself (route the signal to the output in a copy, add a probe, or write a test), say how, and log the gap. Do not add the check to `kudelma analyze` in the review's pull request unless Brylie asks.
- **Give every number its command,** and the seeds saved in the patch, so the next run can repeat it. Same patch, same seeds, same output (hard rule 3).

### Answer the card

Answer each of the challenge's questions with **Yes**, **No**, or **Yes, but**, plus the evidence. "Yes, but" says what the but is, in one line. Count modules and cables where the question asks "how many". A question this challenge cannot answer says which challenge will.

A listening judgement (is the reverb smooth enough, does the bed breathe) is never answered by the reviewer alone. Say what you measured, mark it "listening: waits for Brylie", and ask Brylie to listen to the patch in the app.

### Stuck log

Every time the build needed more than you expected, or did something you did not expect, log it. Sort each item into one of the card's six kinds:

| Kind | It means |
|---|---|
| Missing module | No module does the job, or the catalogue lists it as an Idea |
| Default fights the idiom | A default, range, or first value works against the practice |
| Awkward combination | The job needs several modules, or a non-obvious route, where the practice needs one step |
| Unpatched input surprise | An input with no cable does something other than what a player expects (ADR-0043) |
| Polyphony surprise | Voices, channels, or a poly cable behave unexpectedly |
| State and persistence | What the instrument keeps or forgets across Panic, reopening, undo, and swaps, and what a player can save |

An item that fits none of the six (a missing patch-level feature, a hard-to-find route, a tool warning) goes under "Other", with one line on what kind it is. Never force it into a kind that does not fit, so new kinds can show up. If several items land in "Other", say so in the report: the card's kinds may need another, and that is a question for Brylie, not for this run.

For each item give: a number, a short title, the question it blocks, the kind, what happened, and the evidence. Then sort it:

| It is | Then |
|---|---|
| A small fix (help text, a default, a mode) | Fix it in this pull request, with a spec change first if behaviour changes. Rebuild the patch with the fix and measure again. The report gives both builds |
| A catalogue gap | Add or update the entry in `docs/product/module-catalogue/` |
| A module's design | Run the review-modules skill on that module, so it gets the usual audit, not a second checklist here |
| A module's look | Use ux-review's "Review one module's look" scope |
| Already filed or in flight | Link the issue or the batch. Add this review as one more case |
| Larger work | Draft the issue text in the report's "Where the findings go", and show it to Brylie. File nothing yourself |
| Minor | Keep it in the report as a note |

### Keep the patch

A working challenge patch stays in `patch-library/patches` as a teaching example, with its reference render. Register it in `crates/kudelma-modules/tests/patches.rs` with a short render length and a comment that says what the short render holds and where the long run was checked. Then write its reference with `KUDELMA_UPDATE_REFERENCES=1 cargo test -p kudelma-modules --test integration patches::` (see [the command list](../../../docs/dev/commands.md)), and check that only the new reference changed.

## 4. The live run

Build the first challenge again, in the running app, one voice at a time, as the practice does. This answers the card's L questions.

Use ux-review's "Drive the app yourself" section for how to drive the app over the [control channel](../../../docs/design/control-channel.md), and its "Traps that give false findings" before you trust any step. Always pass `--fake-audio`, `--no-recovery`, and `--preferences FILE`, and `--record OUT.wav` so every live change can be measured. Read that section; do not copy its commands here.

- **Start from the card's prepared start,** or say there is none and what you started from instead.
- **Add one voice at a time.** After each voice, wait, then note the time, so the recording can be cut at each change.
- **Count the user's steps, not the script's.** `add` places a module the way no person does, and `ok:true` means a command arrived, not that it worked. Count what a person would do: open the browser, find the module, place it, each cable, each setting. Use the browser path (Add module, or A, then `type`) for at least one voice, so the count is real.
- **Catch clicks:** after the run, measure a quiet stretch before each change (`kudelma analyze OUT.wav --from A --to B`) for the music's own largest step, then the stretch around the change with `--max-step` set just above it. A step past that, at a change, is a click. Give the time and the size.
- **Canvas questions** (can a listener find which module makes which part) are answered from screenshots, with ux-review's lenses as the method and the card as its persona. Never answer them from the patch file.

If the checkout cannot open a window, or the run fails, say so under Limits and answer the L questions "not checked".

## 5. The teaching check

Read what the card's T questions name: help pages in `docs/modules/`, explainers in `docs/learn/`, and example patches in `patch-library/patches/`. Ask of each whether it carries the idea (what the module is for, musically, and when to reach for it), not only the computation. Cite the line. An idea with no explainer is a finding, and a short explainer is often a small fix that lands in this pull request.

Check the challenge patch you kept against the same questions: can a learner tell its voices apart from labels and layout alone, and does it end with tasks?

## 6. Report

One research snapshot per challenge, `docs/research/YYYY-MM-DD-practitioner-review-<challenge-name>.md`, shaped as the pilot's. Short, direct sentences, plain words, no em dashes, no practitioner name. In this order:

1. **Header.** Kind (Research snapshot. Non-normative.), Date with the commit, Lens (a link to the card), Patch (a link). One paragraph on what this challenge tests, ending "Do not update this snapshot after it merges; write a new one."
2. **Method.** What was built (module and cable counts, before and after fixes), what was run, and how each signal was read.
3. **Limits.** Steps not run, questions not answered, what no person listened to, and what a measure could not see.
4. **Summary.** Two or three sentences on how well the practice fits, then a table: question, answer (Yes, No, Yes, but), evidence.
5. **Stuck log.** Numbered items, each with its question and kind, what happened, and whether it was fixed here.
6. **Where the findings go.** Each stuck item's destination from the table above: fixed in this pull request, a catalogue entry, an issue or batch, an issue draft for Brylie, or a note.

The live run and the teaching check go in the first challenge's report as their own sections, or in their own snapshot if they are large.

## 7. After the report

- Run `mise run check` once, on the exact tree, in the background with `nice`, saving the log and recording `$?` (no `tail`).
- Show Brylie the issue drafts and the listening questions. File nothing until Brylie says which.
- Ask whether the lens card's shape held. If a kind or a question did not fit, that is a change for the template, in [references/lens-card-template.md](references/lens-card-template.md), in its own pull request.
