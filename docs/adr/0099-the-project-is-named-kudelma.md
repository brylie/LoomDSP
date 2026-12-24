# ADR-0099: The project is named Kudelma

- **Status:** Accepted
- **Date:** 2026-12-24
- **Related requirements:** FR-FILE-02, NFR-OSS-03
- **Specification:** [Open questions, OQ-10](../product/open-questions.md#resolved), [Release downloads](../design/releases.md)

## Context

The project began as LoomDSP. "Loom" is a common name for music and audio software, so players could easily confuse the project with something else. "DSP" only describes the product, so it does little to set the name apart. The plan is a family of apps and plug-ins under one brand, which makes a weak name cost more over time.

Nothing is released or published to crates.io yet. No player has to move files, and no other project depends on the crates, so this is the cheapest time to change the name.

## Options considered

1. **Keep LoomDSP.** No work now. The name stays easy to confuse with others, and "Loom" alone is too common a name for the plug-ins.
2. **Kutomo,** Finnish for a weaving mill. It keeps the picture of the loom, but it is easy to mishear as another name in music.
3. **Tonecloth.** Easy to spell, but it looks too much like other names in music.
4. **Kudelma,** Finnish for something woven. It keeps the picture of cables woven through modules, it is easy to say in English, and it stands apart from other names in music software.

## Decision

The project, its apps, and its crates are named Kudelma: `Kudelma` in text, `kudelma` for the command-line tool and in identifiers, `kudelma-*` for the crates, and `KUDELMA_*` for environment variables.

## Consequences

- Every crate, setting, folder, and document takes the new name in one change. Decision records, research, plans, and benchmarks keep the old name in their text, because they say what was true on their date. Only their links to renamed files change.
- The app reads its preferences and recovery files from new folders. Files in the old folders must be moved by hand.
- The development telemetry keeps its `loom.*` attribute names, so its views still read the history recorded before the rename.
- The addresses of the repository and the website change only when the repository itself is renamed on GitHub. GitHub redirects the old repository links, but not the website's.
