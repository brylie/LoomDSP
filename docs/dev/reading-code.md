# Reading code

Read code in stages, so you keep only what you need in context: find the files, outline them, then read just the lines that answer the question. This matters most for AI agents, whose context is small next to the workspace, but it also saves a person time.

`ast-grep` (installed by mise; in Claude Code sessions and their subagents, a SessionStart hook, `scripts/claude/session-env.sh`, puts mise's shims on `PATH`, so it and the other mise tools run by name) understands Rust syntax, so it finds code by its shape and skips hits in comments and strings. Use grep for plain text: messages, names in docs, configuration.

```sh
ast-grep outline crates/kudelma-app/src/undo.rs --view expanded                  # every item and member, each with its line number
ast-grep outline crates/kudelma-app/src/undo.rs --match '^impl Snapshot' --view expanded   # one impl's methods, each with its first line
ast-grep outline crates/kudelma-core/src --items exports                         # a crate's public surface: about 1% of its source
ast-grep outline crates/kudelma-modules/src --items structure --match '^impl Module for' --view signatures   # every module type, one line each (a folder lists only exports by default, and an impl is not one)
ast-grep run -l rust -p 'io.split::<$$$N>($$$)' crates/kudelma-modules/src       # calls, by shape
git diff --stat main...HEAD && git diff -W main...HEAD -- FILE                # what changed, then each changed function whole
```

## Rules

- To read one function, outline its file, then read from its first line to the next item's line. Do not guess with `grep -A 60`: it reads too much or too little.
- Use `ast-grep run` patterns for calls and expressions, not to fetch a definition. A pattern such as `fn name($$$) { $$$ }` matches only that exact signature shape, so it misses a function that is `pub` or returns a value.
- `run` prints each match whole, so a pattern that matches large items (every `impl` block) can print hundreds of kilobytes. Add `--files-with-matches` there.

In Claude Code, the project also turns on the ast-grep skills (`.claude/settings.json`), with the full pattern and rule syntax. A subagent with no Skill tool has only this page and the short version in [AGENTS.md](../../AGENTS.md#reading-code).
