#!/usr/bin/env python3
"""Propose `hints.json` binds for the calls `typed_refs.py` cannot follow.

For each module expression a function passes to the named calls
(`set_param_named`, `connect_named`, `output_ref`, `input_ref`,
`add_assignment_named`, `map_midi_named`, and `Controller::param_index`), it
gathers every port and parameter name used on it, and proposes the one
descriptor that has them all. When several fit, it keeps those the file
names; when that still leaves more than one, it proposes nothing.

A proposal is a guess to review, not a proof: the typed calls it leads to
check the module at run time (`WrongModuleType`), so a wrong one fails the
tests. It never proposes for `Controller::param_index`, whose rewrite to an
index macro has no run-time check.

Usage: propose_hints.py DESCRIPTORS.json LEFT.txt > proposals.json
DESCRIPTORS.json maps each module ID to its `in`, `out`, and `param` names;
LEFT.txt is `typed_refs.py --list` output.
"""

from __future__ import annotations

import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import typed_refs as tr  # noqa: E402

# call name: the (argument place, what it names, place of its name) of each
# module the call takes.
CALLS = {
    "set_param_named": [(0, "param", 1)],
    "connect_named": [(0, "out", 1), (2, "in", 3)],
    "output_ref": [(0, "out", 1)],
    "input_ref": [(0, "in", 1)],
    "add_assignment_named": [(0, "out", 1), (2, "param", 3)],
    "map_midi_named": [(1, "param", 2)],
    "map_midi_named_with": [(1, "param", 2)],
}


def main() -> int:
    descriptors = json.loads(pathlib.Path(sys.argv[1]).read_text())
    paths = tr.built_in_map()
    left = pathlib.Path(sys.argv[2]).read_text().splitlines()
    hints = tr.Hints(tr.HINTS)
    sites: dict[tuple[str, str], set[int]] = {}
    for line in left:
        m = re.match(r"\s+(crates/\S+?):(\d+) \[(\w+)\]", line)
        if m:
            sites.setdefault((m.group(1), m.group(3)), set()).add(int(m.group(2)))
    proposals = []
    for (rel, fn), _lines in sorted(sites.items()):
        path = tr.ROOT / rel
        text = path.read_text()
        f = tr.File(path, text, paths, hints)
        masked = f.m
        bodies = [(a, b) for n, a, b in f.fns if n == fn]
        if len(bodies) != 1:
            continue
        fa, fb = bodies[0]
        uses: dict[str, set[tuple[str, str]]] = {}
        for cm in re.finditer(r"\.(" + "|".join(CALLS) + r")\(", masked[fa:fb]):
            o = fa + cm.end() - 1
            c = tr.match_forward(masked, o)
            args = tr.split_args(masked, o, c)
            for place, what, name_at in CALLS[cm.group(1)]:
                if max(place, name_at) >= len(args):
                    continue
                name = tr.string_value(text, *args[name_at])
                if name is None:
                    continue
                expr = " ".join(text[args[place][0] : args[place][1]].split())
                uses.setdefault(expr, set()).add((what, name))
        for expr, needs in sorted(uses.items()):
            # A module of a loaded patch file is named by its place in that
            # file, which this file's text cannot tell: never guess it.
            if re.fullmatch(r"(?:kudelma_core::)?ModuleId\(\d+\)", expr):
                continue
            fits = [i for i, d in descriptors.items() if all(n in d[w] for w, n in needs)]
            if len(fits) > 1:
                named = [i for i in fits if i in text or (paths.get(i, "").split("::")[-1] in text)]
                fits = named if named else fits
            if len(fits) == 1 and fits[0] in paths:
                proposals.append({"file": rel, "fn": fn, "expr": expr, "path": paths[fits[0]]})
    json.dump({"bind": proposals}, sys.stdout, indent=1)
    print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
