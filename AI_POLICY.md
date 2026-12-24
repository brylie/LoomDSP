# AI Policy

Kudelma is planned and built with heavy AI assistance. The maintainer directs AI agent sessions, and the agents write most of the code and docs. Since 2026-12-19, the project accepts no pull requests from outside ([CONTRIBUTING.md](CONTRIBUTING.md)), so this policy describes how the project's own work uses AI.

AI is a tool. The same quality rules apply to every change, however it was made.

## The rules

1. **Someone answers for every change.** The maintainer merges each pull request and is responsible for it. A review session reads it first.
2. **Tests are required.** AI-written code can look right and be wrong. Tests are how we tell. Audio code also needs to pass the real-time checks (see [CONTRIBUTING.md](CONTRIBUTING.md)).
3. **Say that AI was used.** Commits made by an agent carry a `Co-Authored-By` line, and pull requests say which tool wrote them.
4. **Keep pull requests focused.** One feature or fix at a time, reviewed as it grows ([how work becomes pull requests](docs/dev/pull-requests.md)).
5. **Respect licences.** Never ask an AI tool to reproduce code from copyleft projects (GPL, AGPL, and similar), and never paste such code. Kudelma must stay permissively licensed (ADR-0006).
6. **Work in a clean room.** Never ask an AI tool to reproduce code, manual text, panel designs, or presets from other audio software, whatever its licence. Ask it to work from the module's purpose and from published theory, and check that what it writes is new (ADR-0018).
7. **Write descriptions people can read.** Pull request descriptions are accurate and short.
