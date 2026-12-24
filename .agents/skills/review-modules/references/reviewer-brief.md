# Brief for a family reviewer

Fill in the parts in `{braces}` and give the text below the line to one read-only reviewer per family, all in one message so they run in parallel. Split by the script's family column; aim for 10 to 25 modules each. A fresh reviewer knows only this brief, so keep the known list complete: a reviewer cannot skip what it was not told.

Give every reviewer the same known list and the same return format, so the results compare. Do not tell a reviewer what you expect it to find.

---

# Brief: read-only design audit of the {family} modules of Kudelma

Repository: `{repository path}`, at commit `{commit}` on `{branch}`. Read `AGENTS.md` first for the rules.

You are a reviewer. Read only: do not edit, create, or delete any file in the repository. Do not run `mise run help-pages`, anything with `KUDELMA_UPDATE_REFERENCES`, `cargo fmt`, or a git command that changes state. Write scratch files only under `{scratch folder}/{family}/`. A built command-line tool is at `{kudelma path}`; use `kudelma check`, `kudelma render X.ron -o X.wav --seconds N`, `kudelma analyze X.wav`, and `python3 .agents/skills/review-modules/scripts/wav_probe.py` when a render settles a behaviour question. Prefer reading code; do not start a build. Do not read the source of other audio projects or other products' manuals (clean room, ADR-0018).

Goal: find design issues in these modules that are cheap to fix now and costly once a release freezes module IDs, port names, parameter names, and what a saved patch means: a module doing another module's job; a name that means two things; a unit that changes meaning between modules; a surprising default; text that disagrees with the code; code that departs from an Agreed spec.

Your modules: {module IDs}.

For each one, read its help page `docs/modules/<id>.md` (generated from the descriptor, with hand-written notes below a marker), its descriptor and `process` code in `crates/kudelma-modules/src/`, the algorithm in `crates/kudelma-dsp/src/` where behaviour is in doubt, and the spec that covers it: {spec files}. Check:

1. **Behaviour against text.** Does each sentence (module, port, parameter, the notes, the page's example patch) say what the code does? Quote both when they disagree.
2. **Ports.** Does the declared signal type and polarity match what the code puts out (`docs/design/port-ranges.md`)? Do unpatched inputs read their declared default, with no default made in code, outside the switched inputs listed in {the ADR on normalled inputs} and `crates/kudelma-modules/tests/normals.rs`? Does the module behave the same with no cable as its patched siblings do (transport stop and reset, for a module that follows the bar)? What does a cable into a jack that shares a parameter's name add, and in which unit?
3. **Units and ranges.** Does the curve suit the parameter? Is a linear default in the bottom 2% of the travel? Is a parameter the code rounds declared whole? Is the saved value in the unit the help page shows? Does the default behave well when the module is first added?
4. **Edge cases in code.** NaN or infinite input, values outside the range, zero (a division, a zero time, zero steps), more voices on one input than another, a stereo cable, a minimum above its maximum.
5. **Signal conventions.** Gate threshold and hysteresis as {the ADR on gates} says; a trigger is one sample; trigger inputs count rising edges through the shared detector; pitch is 0.1 per octave.
6. **Panels**, from the page's Panel list and the descriptor's `Panel`: named choices as a compact select list; sibling modules laid out alike; every parameter has a widget.
7. **Names.** Module label, port and parameter IDs and labels: case as {the text spec} says; ID style; the same job named the same way as on other modules; jargon; a word used for two things.

Already known. Do not report these, unless you have new evidence; then say "adds to known N":

{numbered list of known items, each one sentence, with its issue or pull request}

Rules for findings. Evidence for every one: `path:line` at this commit, with the quoted text and the quoted code. No guessing about behaviour: if you did not read the code path, say "not verified". Give any command you ran and what it showed. Real issues with cheap fixes beat a long list; label taste as taste; do not pad.

Return plain Markdown with no preamble, at most about 1500 words. For each finding:

- **Title** | modules | severity guess (Must, Should, or Small) | freeze risk (High: changes an ID, a port or parameter name, or what a saved patch means. Low: a label, text, a layout)
- Evidence: `path:line` with the quoted text and code, both sides when they disagree; any command run and its result
- Why it matters, in one sentence
- Proposed fix, in one or two sentences
- Confidence: verified in code, verified by a render, or read text only

Then two short lists: **Looked right** (what is consistent and worth keeping) and **Not checked**.
