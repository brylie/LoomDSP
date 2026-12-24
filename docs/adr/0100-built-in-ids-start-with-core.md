# ADR-0100: Built-in IDs start with core

- **Status:** Accepted
- **Date:** 2026-12-24
- **Related requirements:** FR-FILE-02, FR-SDK-01
- **Supersedes:** [ADR-0075](0075-one-set-of-rules-for-module-ids-categories-and-names.md) in part: "A built-in module ID is `loom.<slug>.<name>`." and "**Outside this rule:** `loom.role.*` (roles are not modules), `loom.internal.*`, and IDs outside `loom.`, such as the `test.*` modules, which never reach a player." Everything else in it still holds, with `core.` where it writes the prefix `loom.`.
- **Related:** [ADR-0099](0099-the-project-is-named-kudelma.md) (the project's name)
- **Specification:** [Port and parameter text](../design/port-and-parameter-text.md#module-ids-and-categories), [P2 modules, rule 1](../design/p2-modules.md)
- **Decided by:** Brylie, 2026-12-24.

## Context

Every built-in module ID began with `loom.`, the project's old name (ADR-0099). Patches store these IDs, and from 1.0.0 they never change. The prefix must be chosen before then.

A module that draws random numbers takes its streams from a hash of its ID. A new prefix would change that hash, and so the sound of every random module and the reference renders that check them.

## Options considered

1. **Keep `loom.`** No patch changes. The old name stays in every patch for good.
2. **`kudelma.`** It follows the project. The prefix is long, and it would be wrong again after another change of name.
3. **`core.`** It says what the modules are: the set that comes with the program. It does not depend on the project's name, and it leaves other prefixes free for modules from other people.

## Decision

- A built-in module ID is `core.<slug>.<name>`. Roles are `core.role.*`, and internal modules are `core.internal.*`.
- The random streams stay as they were. The hash of an ID leaves out `core.` and starts from a fixed number: the state that the hash had after the bytes `loom.`.

## Consequences

- No built-in module changes its sound, and no reference render changes.
- There is no alias and no migration, since nothing is released. A patch saved outside the repository opens again after replacing `"loom.` with `"core.` in its file.
- The fixed number looks odd without its history, so the code says where it comes from.
