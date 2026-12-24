#!/usr/bin/env python3
"""Write each choice a patch saves as a number by its name (ADR-0092).

Usage:
    python3 scripts/name_choices.py                 # dry run over the tracked files
    python3 scripts/name_choices.py --apply         # rewrite them
    python3 scripts/name_choices.py --apply FILE... # rewrite these files instead

`scripts/name-choices.json` holds every list as it was when the numbers were
written, keyed by `kind|parameter`: the number of the first choice, and the
names. A patch from a branch that puts a list in another order needs that
branch's list there first: edit the list's line by hand.

It edits the text in place, so comments and layout stay. It names the values
of a module, of a part a slot holds, and of a sub-patch instance, whose
parameters it follows through what the definition exposes. A slot's own
`values` need nothing: they are its role's, and no role has a list. A second run
changes nothing, because a name is not a number. It lists each number that is
no choice, and leaves it.

Exit status: 0, or 1 when it listed something to fix by hand.
"""

import json
import os
import re
import sys

from rename_keys import ROOT, Edits, Reader, RonError, slot_role, tracked_files, walk

TABLE = os.path.join(ROOT, "scripts", "name-choices.json")
NUMBER = r"-?\d[\d_]*(?:\.\d*)?"
MODULE = re.compile(r'kind: (\\?")(core\.[\w.-]+@\d+)\1')


def name_of(table, key, text):
    """The name of the number `text` on a list, `None` for no list, `False` for no such choice."""
    entry = table.get(key)
    if entry is None:
        return None
    first, names = entry
    # As the engine reads a choice: to the nearest, with halves away from 0.
    at = int(float(text.replace("_", "")) - first + 0.5)
    return names[at] if 0 <= at < len(names) else False


def slot_of(module):
    """The `Slot(...)` of a slot module, or None."""
    return module.field("slot").items[0] if slot_role(module) else None


def key_behind(table, definitions, modules, module, param, depth=0):
    """`kind|parameter` behind `param` of `module`, through slots and sub-patches, or None."""
    if depth > 20:
        return None
    slot = slot_of(module)
    if slot is not None:
        part = slot.field("part")
        if part is None or not part.items:
            return None
        part = next((m for m in modules if m.field("id").value == part.items[0].value), None)
        # A role names its parameter; no role has one with choices, so a name
        # that a module's own list has is that module's.
        return key_behind(table, definitions, modules, part, param, depth + 1) if part else None
    sub = module.field("subpatch")
    if sub is None or not sub.items:
        kind = module.field("kind")
        return f"{kind.value}|{param}" if kind is not None else None
    level = definitions.get(sub.items[0].value)
    exposed = level.field("exposed") if level else None
    for item in exposed.items if exposed else []:
        name, inner = item.field("name"), item.field("param")
        if name is None or inner is None or name.value != param:
            continue
        members = level.field("modules").items
        for member in members:
            if member.field("id").value == item.field("module").value:
                return key_behind(table, definitions, members, member, inner.value, depth + 1)
    return None


def name_values(params, key_of, table, edits, notes):
    """Names the numbers of one RON map, `key_of` giving `kind|parameter` for a name."""
    for key, value in params.items if params else []:
        if value.kind != "num":
            continue
        behind = key_of(key.value)
        name = name_of(table, behind, value.value)
        if name:
            edits.put(value.start, value.end, f'"{name}"')
        elif name is False:
            notes.append(f"{behind} {value.value}")


def part_key(table, definitions, part, param):
    """`kind|parameter` behind `param` of a part a slot holds: `Module("…")` or `SubPatch("…")`."""
    if part.name == "Module":
        return f"{part.items[0].value}|{param}"
    level = definitions.get(part.items[0].value)
    exposed = level.field("exposed") if level else None
    for item in exposed.items if exposed else []:
        if item.field("name").value == param and item.field("param") is not None:
            members = level.field("modules").items
            member = next((m for m in members if m.field("id").value == item.field("module").value), None)
            return key_behind(table, definitions, members, member, item.field("param").value) if member else None
    return None


def name_instances(text, table, notes):
    """Names the values of every sub-patch instance, and of what every slot holds, in one patch text."""
    root = Reader(text).value()
    edits = Edits()
    definitions = {}
    for node in walk(root):
        table_of = node.field("subpatches") if node.kind == "struct" else None
        for key, level in table_of.items if table_of else []:
            definitions[key.value] = level
    for level in (n for n in walk(root) if n.kind == "struct" and n.name in ("Patch", "SubPatch")):
        modules = level.field("modules")
        for module in modules.items if modules else []:
            if module.kind != "struct":
                continue
            if module.field("subpatch") is not None:
                found = lambda name, m=module, ms=modules.items: key_behind(table, definitions, ms, m, name)  # noqa: E731
                name_values(module.field("params"), found, table, edits, notes)
            slot = slot_of(module)
            held = slot.field("held") if slot is not None else None
            for part, kept in held.items if held else []:
                if kept.kind == "struct":
                    found = lambda name, p=part: part_key(table, definitions, p, name)  # noqa: E731
                    name_values(kept.field("params"), found, table, edits, notes)
    return edits.apply(text)


def name_modules(text, table, notes):
    """Names the values of every plain module, also in a fragment of a patch."""
    out, at = [], 0
    for module in MODULE.finditer(text):
        if module.start() < at:
            continue
        quote, kind = module.groups()
        end = text.find("kind: ", module.end())
        params = re.compile(r"params: \{+").search(text, module.end(), end if end >= 0 else len(text))
        if params is None:
            continue
        close = text.find("}", params.end())

        def named(match, kind=kind, quote=quote):
            name = name_of(table, f"{kind}|{match[2]}", match[3])
            if name is False:
                notes.append(f"{kind}|{match[2]} {match[3]}")
            return f"{match[1]}{quote}{name}{quote}" if name else match[0]

        entry = re.compile(rf'({re.escape(quote)}([\w-]+){re.escape(quote)}: )({NUMBER})(?![\w.])')
        out += [text[at : params.end()], entry.sub(named, text[params.end() : close])]
        at = close
    return "".join(out) + text[at:]


def rewrite(path, text, table, notes):
    """The text of one file with its choices named."""
    found = []
    if path.endswith(".ron"):
        try:
            text = name_instances(text, table, found)
        except (RonError, IndexError, TypeError):
            pass  # A patch that is broken on purpose.
    else:
        out, at = [], 0
        for patch in re.finditer(r"\bPatch\(", text):
            if patch.start() < at:
                continue
            reader = Reader(text)
            reader.pos = patch.start()
            try:
                reader.value()
                body = name_instances(text[patch.start() : reader.pos], table, found)
            except (RonError, IndexError, TypeError, ValueError, AttributeError):
                continue  # Rust code, or a format string.
            out += [text[at : patch.start()], body]
            at = reader.pos
        text = "".join(out) + text[at:]
    text = name_modules(text, table, found)
    notes += [f"{path}: {note}: no such choice, fix it by hand" for note in found]
    return text


def main(arguments):
    apply = "--apply" in arguments
    files = [a for a in arguments if a != "--apply"]
    if not files:
        files = [os.path.join(ROOT, p) for p in tracked_files() if p.endswith((".ron", ".rs", ".md"))]
    with open(TABLE, encoding="utf-8") as f:
        table = json.load(f)
    notes = []
    for path in files:
        with open(path, encoding="utf-8") as f:
            text = f.read()
        new = rewrite(path, text, table, notes)
        if new == text:
            continue
        print(("named" if apply else "would name") + f" the choices in {os.path.relpath(path, ROOT)}")
        if apply:
            with open(path, "w", encoding="utf-8") as f:
                f.write(new)
    print("\n".join(notes))
    return 1 if notes else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
