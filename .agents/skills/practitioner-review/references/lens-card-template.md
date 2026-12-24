# Lens card template

Copy this into `docs/research/YYYY-MM-DD-lens-<short-name>.md` and fill it in. The pilot card, `docs/research/2026-12-12-lens-generative-voice-by-voice.md`, is a filled-in example. [making-a-lens.md](making-a-lens.md) says how to write the snapshot this card comes from, and how to write each part below.

The card's name describes the practice, never a person: "Generative, voice by voice", not a name. Everything in angle brackets is to be replaced. Delete these first two paragraphs.

---

# Lens Card: <What the practice does, in a few words>

- **Kind:** Research snapshot (lens card). Non-normative.
- **Date:** <YYYY-MM-DD>, on `main` after #<last merged PR>.
- **Derived from:** [Practitioner snapshot: <practice, in words>](<snapshot file>.md). Every line below points to a numbered item or section there. A line with no pointer does not belong on this card.
- **Persona and use cases:** <persona>; <UC numbers>. Live questions also use <persona, UC3 if live performance matters>.
- **Agreed:** <who agreed the card, and the date>. A card with no Agreed line is not run.

A lens is a way of looking, not a person. Reviewers use this card to ask whether Kudelma lets someone with this practice make what they make, quickly and live, and teach it. Reviewers never speak as the practitioner or guess what they would say. The card uses Kudelma's own words for modules; the snapshot holds the names.

## The practice in one paragraph

<One line that names the practice.>

<One paragraph, in Kudelma's words: what is made, how a piece grows, which few ideas carry it, how it ends, and how it is taught. No names, no third-party modules. End with links to the snapshot's sections it draws from.>

## Questions for the patch challenges

Answer each with yes, no, or "yes, but" and the evidence: the patch line, the step count, or the render.

| # | Question | Snapshot |
|---|---|---|
| Q1 | <A question a build can answer: "can X", "how many steps to X", "does X without Y"> | <Technique N; or a section> |
| Q2 | <...> | <...> |

<Rules for questions:

- One question tests one technique or one habit. Two parts are fine when they belong together.
- A question that needs a measurement names the command and the numbers: `kudelma render` for how long, `kudelma analyze` with which limits, and what counts as a failure. Where the command-line tool cannot measure it, the question says to log the missing check as a finding.
- A listening judgement says so: "The reviewer says so and Brylie confirms it."
- A question that touches a hard rule (determinism, real-time safety) says how it stays inside the rule.>

## Questions for the live run

Drive the build through the control channel and add one voice at a time, as the practice does. <Say where these come from: the snapshot, or the persona when the snapshot has no evidence on live performance.>

| # | Question | Source |
|---|---|---|
| L1 | Does each added voice, cable, or module change join without a click or dropout while the piece plays? | <persona, UC> |
| L2 | How many steps does each voice take to add, and which step costs the most? | <section> |
| L3 | <A question about reading the canvas while playing> | <section> |

## Questions for the teaching check

| # | Question | Snapshot |
|---|---|---|
| T1 | <Do the help pages for <modules the practice leans on> say what each is *for* musically?> | <Teach: section> |
| T2 | <...> | <...> |

## Challenge patches

Two or three patches, each built from techniques on this card, never from one source's build. Each logs where it got stuck: a missing module, a default that fights the idiom, an awkward way to combine modules, an unpatched input that does not do what was expected, a polyphony surprise, or state and persistence (what the instrument keeps or forgets across Panic, reopening, undo, and swaps, and what a player can save).

1. **<Challenge name, describing the technique>.** <What it holds, in one or two sentences.> Answers <Q numbers>.
2. **<...>.** <...> Answers <Q numbers>.
3. **<...>.** <...> Answers <Q numbers>. <Optional, if it is.>

<Every Q question is answered by at least one challenge.>

## Not on this card

- <Anything in the snapshot marked †.>
- Any third-party module, product, or patch name.
- The practitioner's name, or "in the style of". Challenge patches and their docs describe the technique.
- <Anything else left out on purpose, and why.>
