# Making a lens

Steps 1 and 2 of a practitioner review: the snapshot and the lens card. A person writes both, because choosing sources and deciding what a practice rests on needs judgement. An agent may help draft, but a person reads every source claim and agrees the card before the skill runs on it.

The pilot is the model: the practitioner snapshot dated 2026-12-12 in `docs/research/`, and the lens card it fed, `docs/research/2026-12-12-lens-generative-voice-by-voice.md`.

## Choosing a practice

- Choose a practice that a Kudelma use case or persona needs (`docs/product/personas-and-use-cases.md`). Say which in the snapshot's header.
- Choose a practice with public, substantial sources: interviews, the practitioner's own pages, long videos with chapter lists. A practice known only from short clips gives a card of guesses.
- One practitioner per snapshot. Two practices that look alike still differ in what they rest on.

## The snapshot

File: `docs/research/YYYY-MM-DD-practitioner-<name>.md`. It is a research snapshot: dated, non-normative, and never updated after it merges.

### Names

The practitioner is named only here, in the snapshot: in its title, and as a fact in its text. Only research snapshots may name people, products, and third-party modules (ADR-0018). The lens card, the challenge patches, the reports, commit messages, issues, and pull request titles use Kudelma's words and describe the technique.

Refer to the practitioner as "they", or as "the teacher" or "the musician". Use they/them for the practitioner and for anyone else the snapshot mentions, whatever name they have. A name does not tell you someone's pronouns.

### Source marks

Every claim carries one of three marks, with the source's tag:

- **[S] Stated:** a source says it in words. For a video, the video's transcript says it. `[S V2]`, `[S S1, V4]`.
- **[O] Observed:** read from the order and titles of a video's chapters only. It can be checked, but it is our reading. `[O V3]`.
- **† Unverified:** from a search summary or a page that could not be read. It needs a check before anything rests on it, and it never reaches the lens card.

A claim with several sources lists them all. A claim one source states and another only shows is marked by its strongest source.

### Videos and transcripts

The agent cannot fetch video transcripts itself, so the person and the agent share this step:

1. **The agent finds the candidate videos** and gives the person a list of them, each with its title, date, uploader, and full URL. It reads each video's page, description, and chapter list.
2. **The person gets the transcripts** for the videos worth reading, and hands them to the agent, in a notes folder outside the repository.
3. **The agent uses them as evidence only.** A claim a transcript backs gets [S]. A claim read only from a chapter list gets [O].

Transcripts are evidence only:

- Say in Method which videos had their transcripts read.
- Never commit them to the repository, in any folder. Keep them outside it, in a notes folder.
- Never quote them, not even a short phrase. Write what the source says in our own words. A transcript is someone's teaching; quoting it copies it.
- Automatic captions mishear names. Take module and product names from the video page, not the transcript, and say so under Limits.

### Shape

In this order, as the pilot does:

1. **Header.** Kind (Research snapshot. Non-normative.), Date with the last merged pull request, Used by (the lens card), and Persona and use cases.
2. **Why this practice.** One paragraph: what the practice is, and which Kudelma use case it tests.
3. **How to use this document.** That it names people and products as facts; that it records techniques and habits, never a recipe; and the three source marks.
4. **Method.** What was read, how much of each, and how claims were sorted.
5. **Limits.** What could not be read, what is only [O] or †, sources left out and why, and what no source covers (often live performance).
6. **What they make.** In a few lines.
7. **Techniques they return to.** Numbered, grouped by theme (harmony, time and form, control, sound and space). Each technique is a habit seen in several sources where possible, described as an idea, not a wiring. "One quantiser keeps every voice in key" is a technique. A list of the modules in one video, in order, is a recipe: leave it out.
8. **How a piece grows over a session.** The order of work: what comes first, when a voice counts as done, when variation is added.
9. **How they teach.** The teaching habits: how ideas are sequenced, what is explained when, what the learner is left to do.
10. **Tools.** What they use, as facts.
11. **What this means for Kudelma.** Pointers for the lens card, not findings: which catalogue families the practice rests on, and which of our decisions it will test.
12. **Sources.** Tagged [S1], [V1], with the title, the date, the link, and whether the transcript was read. Say the date the sources were read.

### Clean room

The snapshot records techniques, never a recipe. Do not write down a patch's modules and cables in order, a panel layout, settings, or a preset. Do not reproduce a signature patch. If a technique is named after someone else, the snapshot may say so as a fact, and the card describes it in our words.

## The lens card

File: `docs/research/YYYY-MM-DD-lens-<short-name>.md`. Start from [lens-card-template.md](lens-card-template.md).

- **Every line points to the snapshot.** A technique number or a section. A line with no pointer does not belong on the card.
- **No names.** No person, product, or third-party module. The card's name describes the practice.
- **Questions a build can answer.** Each Q question is something a challenge patch shows: can it be done, in how many steps, without what. Avoid questions only the practitioner could answer, and never ask what they would think.
- **Measured where it can be.** A question about long runs, levels, or clicks names the command, the limits, and what counts as a failure.
- **Listening judgements are marked.** The reviewer says what they measured, and Brylie confirms by ear.
- **Live questions** come from the persona when the snapshot has no evidence on live performance. Say so in the section's opening line.
- **Teaching questions** come from the snapshot's "How they teach".
- **Two or three challenges**, each built from several techniques and never from one source's build. Every Q question is answered by at least one challenge.
- **Not on this card** lists what was left out: every † claim, all names, and anything else held back on purpose.

## Agreeing the card

Show the snapshot and the card to Brylie together. The card is ready when Brylie agrees it, and that is recorded in its Agreed line. Then run the skill on it. A card that changes after a run gets a new date and a new file, as any research snapshot does.
