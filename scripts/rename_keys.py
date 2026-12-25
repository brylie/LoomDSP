#!/usr/bin/env python3
"""Rename port and parameter keys and convert saved values (ADR-0076), from one mapping file.

Usage:
    python3 scripts/rename_keys.py            # dry run: list what would change, and the hits to fix by hand
    python3 scripts/rename_keys.py --apply    # rewrite the patches

`scripts/rename_modules.py --apply` runs it after the module IDs, so a branch
that merges main reruns one script.

The mapping is `scripts/rename-keys.json`, keyed by module ID:

    "core.fx.delay": {
        "version": 2,                      # the new version; values convert only at an older one
        "params":  {"time_note": "note"},  # old key -> new key
        "inputs":  {...}, "outputs": {...},
        "values":  {"feedback": {"scale": 0.01}, "output": {"db_to_gain": true}}
    }

Value transforms, applied to the new key:
    {"scale": k}            v * k
    {"db_to_gain": true}    10^(v / 20)
    {"svf_resonance": true} log10(2 / (2 - 1.98 v)) / 2   (audit A-19)
    {"add": k}              v + k, for a list that grew at its start
    {"voice_mode": true}    `mode` becomes `steal` and `articulation` (audit A-16)
    {"bend_source": true}   MIDI Controller's Pitch bend leaves `source` (audit A-17)
    {"delay_note": true}    Gate Shaper's "None" leaves `delay_note` for Delay mode Off

Beside a transform:
    "most": k               a converted value above k is listed for a hand fix,
                            not clamped (an Output above the new +12 dB top)
    "old_default": k        a module that left the key at its old default k
                            gets the converted k written, so it sounds the same

What it reads: every tracked `.ron` file, and every raw string in a tracked
`.rs` file that holds a `Patch(`. In each patch level (the top, and every
`SubPatch`) it maps each module's `id` to its `kind`, then renames:
    - `params` and `ranges` keys next to the kind;
    - cable ends (`from` takes outputs, `to` takes inputs);
    - assignments (`source` an output, `target` a parameter) and MIDI mappings;
    - `Exposed` items (`param`, `input`, `output`).
A slot module's ports are its role's, so a cable end on a slot is renamed by
the role's entry (`core.role.source`), not the slot's.
Values convert only on a module at an older version than the mapping's, and
its kind is set to the new version in the same edit, so a rerun after a merge
converts only what the merge brought, and never twice. A patch at the old
version on another branch then opens the module as unknown and fails
`kudelma check`, instead of loading an old number with a new meaning.

It does not convert, and lists for a hand fix: an assignment, a MIDI mapping,
or a sub-patch spread on a converted parameter, and slot values. It also lists
every line of Rust, Python, and Markdown outside patch text that names an old
key next to its module, or sets a converted parameter by number.

Exit status: 0 when the guards pass, 1 when one fails.
"""

import argparse
import json
import math
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAPPING = os.path.join(ROOT, "scripts", "rename-keys.json")
FROZEN = ("docs/adr/", "docs/research/", "docs/plans/", "docs/benchmarks/")
SELF = ("scripts/rename_keys.py", "scripts/rename-keys.json", "scripts/tests/test_rename_keys.py")


# ---------------------------------------------------------------- RON reading


class Node:
    """A RON value with its place in the text: `start` and `end` are offsets."""

    def __init__(self, kind, start, end, value=None, name=None, items=None):
        self.kind = kind  # "struct", "tuple", "list", "map", "str", "num", "ident"
        self.start = start
        self.end = end
        self.value = value
        self.name = name
        self.items = items if items is not None else []

    def field(self, key):
        """The value of a struct field, or None."""
        for k, v in self.items:
            if k == key:
                return v
        return None


class RonError(Exception):
    """The text is not RON this reader understands."""


class Reader:
    """Reads RON text into `Node`s, keeping every value's offsets."""

    NUMBER = re.compile(r"[-+]?(?:\d[\d_]*\.?\d*(?:[eE][-+]?\d+)?|\.\d+(?:[eE][-+]?\d+)?|inf|NaN)")
    IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")

    def __init__(self, text):
        self.text = text
        self.pos = 0

    def skip(self):
        t = self.text
        while self.pos < len(t):
            c = t[self.pos]
            if c in " \t\r\n,":
                self.pos += 1
            elif t.startswith("//", self.pos):
                end = t.find("\n", self.pos)
                self.pos = len(t) if end < 0 else end
            elif t.startswith("/*", self.pos):
                end = t.find("*/", self.pos)
                if end < 0:
                    raise RonError("unclosed comment")
                self.pos = end + 2
            else:
                return

    def peek(self):
        self.skip()
        return self.text[self.pos] if self.pos < len(self.text) else ""

    def expect(self, c):
        if self.peek() != c:
            raise RonError(f"expected {c!r} at {self.pos}")
        self.pos += 1

    def value(self):
        c = self.peek()
        start = self.pos
        if c == '"':
            return self.string()
        if c == "r" and self.text.startswith('r#"', self.pos):
            end = self.text.find('"#', self.pos + 3)
            self.pos = end + 2
            return Node("str", start, self.pos, self.text[start + 3 : end])
        if c == "(":
            return self.seq("tuple", None, start)
        if c == "[":
            self.pos += 1
            items = []
            while self.peek() != "]":
                items.append(self.value())
            self.pos += 1
            return Node("list", start, self.pos, items=items)
        if c == "{":
            self.pos += 1
            items = []
            while self.peek() != "}":
                k = self.value()
                self.expect(":")
                items.append((k, self.value()))
            self.pos += 1
            return Node("map", start, self.pos, items=items)
        m = self.NUMBER.match(self.text, self.pos)
        if m and (c.isdigit() or c in "-+." or m.group(0) in ("inf", "NaN")):
            self.pos = m.end()
            return Node("num", start, self.pos, m.group(0))
        m = self.IDENT.match(self.text, self.pos)
        if not m:
            raise RonError(f"unexpected {c!r} at {self.pos}")
        self.pos = m.end()
        name = m.group(0)
        if self.peek() == "(":
            return self.seq("struct", name, start)
        return Node("ident", start, self.pos, name)

    def string(self):
        start = self.pos
        self.pos += 1
        out = []
        t = self.text
        while t[self.pos] != '"':
            if t[self.pos] == "\\":
                out.append(t[self.pos : self.pos + 2])
                self.pos += 2
            else:
                out.append(t[self.pos])
                self.pos += 1
        self.pos += 1
        return Node("str", start, self.pos, "".join(out))

    def seq(self, kind, name, start):
        """A struct `Name(field: v, ...)` or a tuple `(a, b)`."""
        self.expect("(")
        items = []
        named = None
        while self.peek() != ")":
            save = self.pos
            m = self.IDENT.match(self.text, self.pos)
            if m:
                self.pos = m.end()
                if self.peek() == ":" and named is not False:
                    self.pos += 1
                    named = True
                    items.append((m.group(0), self.value()))
                    continue
                self.pos = save
            named = False if named is None else named
            items.append(self.value())
        self.pos += 1
        if named:
            return Node("struct", start, self.pos, name=name, items=items)
        return Node("tuple", start, self.pos, name=name, items=items)


def parse(text):
    """Reads one RON value from `text`."""
    r = Reader(text)
    node = r.value()
    return node


def walk(node):
    """Every node under `node`, itself first."""
    yield node
    for item in node.items:
        if isinstance(item, tuple):
            for part in item:
                if isinstance(part, Node):
                    yield from walk(part)
        else:
            yield from walk(item)


# ---------------------------------------------------------------- values


def number_text(v):
    """A float as RON text: six significant digits, always with a point."""
    if v == 0:
        return "0.0"
    text = f"{v:.6g}"
    if "e" in text:
        text = f"{v:.10f}".rstrip("0")
    if "." not in text:
        text += ".0"
    return text


def convert(rule, v):
    """Applies one value transform to a number."""
    if "scale" in rule:
        return v * rule["scale"]
    if rule.get("db_to_gain"):
        return 10.0 ** (v / 20.0)
    if rule.get("svf_resonance"):
        return math.log10(2.0 / (2.0 - 1.98 * v)) / 2.0
    if "add" in rule:
        return v + rule["add"]
    raise ValueError(f"no transform in {rule}")


SPECIAL = ("voice_mode", "bend_source", "delay_note")


def converted(rule, v, notes, label):
    """The number text of `v` converted by `rule`, noting a value past its `most`."""
    new = convert(rule, v)
    most = rule.get("most")
    if most is not None and new > most + 1e-6:
        notes.append(f"{label}: {v} converts to {new:.6g}, above the top {most}: fix it by hand")
    return number_text(new)


# ---------------------------------------------------------------- rewriting


class Edits:
    """Replacements on one text, applied from the end."""

    def __init__(self):
        self.items = []

    def put(self, start, end, text):
        self.items.append((start, end, text))

    def apply(self, text):
        for start, end, new in sorted(self.items, key=lambda e: e[0], reverse=True):
            text = text[:start] + new + text[end:]
        return text


def split_kind(kind):
    base, _, version = kind.partition("@")
    return base, int(version) if version.isdigit() else None


def quoted(s):
    return '"' + s + '"'


def map_entry(node, key):
    """The (key node, value node) of a RON map entry, or None."""
    for k, v in node.items:
        if k.kind == "str" and k.value == key:
            return k, v
    return None


def slot_role(module):
    """The role of a slot module, `Some(Slot(role: "id@v", ...))`, or None.

    A cable to a slot names a port of its role, so the role's entry in the
    mapping renames it (a role's ports follow the same key rules).
    """
    some = module.field("slot")
    if some is None or some.kind != "tuple" or some.name != "Some" or len(some.items) != 1:
        return None
    slot = some.items[0]
    role = slot.field("role") if slot.kind == "struct" else None
    if role is None or role.kind != "str":
        return None
    return split_kind(role.value)[0]


def rewrite_level(level, mapping, edits, notes, where):
    """Renames and converts inside one patch level (a `Patch` or `SubPatch`)."""
    kinds = {}
    modules = level.field("modules")
    old_versions = set()
    bend_ids = set()
    for m in modules.items if modules else []:
        if m.kind != "struct":
            continue
        mid, kind = m.field("id"), m.field("kind")
        if mid is None or kind is None:
            continue
        base, version = split_kind(kind.value)
        kinds[mid.value] = slot_role(m) or base
        entry = mapping.get(base)
        if not entry:
            continue
        new_version = entry.get("version")
        converting = new_version is not None and version is not None and version < new_version
        if converting:
            old_versions.add(mid.value)
            edits.put(kind.start, kind.end, quoted(f"{base}@{new_version}"))
        params = m.field("params")
        renames = entry.get("params", {})
        values = entry.get("values", {})
        label = f"{where}: {base} {mid.value}"
        if params is not None and rewrite_params(params, renames, values, converting, edits, notes, label):
            bend_ids.add(mid.value)
        elif params is None and converting:
            olds = [
                f'"{key}": {converted(rule, rule["old_default"], notes, label)}'
                for key, rule in values.items()
                if "old_default" in rule
            ]
            if olds:
                edits.put(kind.end, kind.end, ", params: {" + ", ".join(olds) + "}")
        ranges = m.field("ranges")
        if ranges is not None:
            for k, v in ranges.items:
                new = renames.get(k.value, k.value)
                if new != k.value:
                    edits.put(k.start, k.end, quoted(new))
                rule = values.get(new)
                if converting and rule and not any(s in rule for s in SPECIAL):
                    for end in v.items:
                        edits.put(end.start, end.end, converted(rule, float(end.value), notes, f"{where}: range {new}"))
    for name, direction in (("cables", None), ("modulation", None), ("midi", None)):
        lst = level.field(name)
        for item in lst.items if lst else []:
            if item.kind != "struct":
                continue
            for field, group in (("from", "outputs"), ("to", "inputs"), ("source", "outputs"), ("target", "params")):
                end = item.field(field)
                if end is None or end.kind != "tuple" or len(end.items) != 2:
                    continue
                mid, port = end.items
                base = kinds.get(mid.value)
                entry = mapping.get(base) if base else None
                if not entry:
                    continue
                new = entry.get(group, {}).get(port.value)
                if new:
                    edits.put(port.start, port.end, quoted(new))
                if group == "params" and mid.value in old_versions:
                    key = new or port.value
                    if key in entry.get("values", {}):
                        notes.append(f"{where}: {name} on {base} `{key}` is not converted: check it by hand")
                if group == "outputs" and mid.value in bend_ids and port.value == "out":
                    edits.put(port.start, port.end, quoted("bend"))
    exposed = level.field("exposed")
    for item in exposed.items if exposed else []:
        if item.kind != "struct":
            continue
        mid = item.field("module")
        base = kinds.get(mid.value) if mid else None
        entry = mapping.get(base) if base else None
        if not entry:
            continue
        for field, group in (("param", "params"), ("input", "inputs"), ("output", "outputs")):
            port = item.field(field)
            if port is None:
                continue
            new = entry.get(group, {}).get(port.value)
            if new:
                edits.put(port.start, port.end, quoted(new))
            key = new or port.value
            rule = entry.get("values", {}).get(key)
            rng = item.field("range")
            if group == "params" and rule and mid.value in old_versions and rng is not None and rng.kind == "tuple":
                inner = rng.items[0] if rng.items else None
                if inner is not None and inner.kind == "tuple" and not any(s in rule for s in SPECIAL):
                    for end in inner.items:
                        edits.put(end.start, end.end, converted(rule, float(end.value), notes, f"{where}: exposed {key}"))
    spread = level.field("spread")
    if spread is not None and spread.items:
        notes.append(f"{where}: a sub-patch spread: check its keys by hand")


def rewrite_params(params, renames, values, converting, edits, notes, label):
    """Renames a module's `params` keys, and converts its values at an old version.

    Returns True when a MIDI Controller lost Pitch bend from `source`, so its
    `out` cables move to `bend`.
    """
    bend = False
    present = {}
    for k, v in params.items:
        present[renames.get(k.value, k.value)] = (k, v)
        new = renames.get(k.value)
        if new:
            edits.put(k.start, k.end, quoted(new))
    if not converting:
        return bend
    for key, rule in values.items():
        if rule.get("voice_mode"):
            continue
        if key not in present:
            if "old_default" in rule:
                text = f'"{key}": {converted(rule, rule["old_default"], notes, label)}'
                if params.items:
                    edits.put(params.items[0][0].start, params.items[0][0].start, text + ", ")
                else:
                    edits.put(params.start + 1, params.start + 1, text)
            continue
        k, v = present[key]
        if rule.get("bend_source"):
            source = float(v.value)
            if source == 1.0:
                bend = True
                remove_entry(params, k, edits)
            elif source == 2.0:
                edits.put(v.start, v.end, "1.0")
            continue
        if rule.get("delay_note"):
            continue
        edits.put(v.start, v.end, converted(rule, float(v.value), notes, f"{label} {key}"))
    # Gate Shaper: "None" at 0 leaves the list; Delay mode Off takes its place.
    if any(r.get("delay_note") for r in values.values()):
        mode = present.get("delay_mode")
        note = present.get("delay_note")
        notes_mode = mode is not None and float(mode[1].value) == 1.0
        note_value = float(note[1].value) if note else 0.0
        if note is not None and note_value >= 1.0:
            edits.put(note[1].start, note[1].end, number_text(note_value - 1.0))
        elif note is not None:
            remove_entry(params, note[0], edits)
        if notes_mode and note_value < 1.0:
            edits.put(mode[1].start, mode[1].end, "2.0")
    return bend


def remove_entry(map_node, key_node, edits):
    """Removes one entry from a RON map, with the separator after it."""
    for i, (k, v) in enumerate(map_node.items):
        if k is key_node:
            end = v.end
            if i + 1 < len(map_node.items):
                end = map_node.items[i + 1][0].start
            elif i > 0:
                start = map_node.items[i - 1][1].end
                edits.put(start, v.end, "")
                return
            edits.put(k.start, end, "")
            return
    raise ValueError("no such entry")


def voice_mode_split(level, mapping, edits):
    """A-16: `mode` (Oldest, Quietest, Legato, Retrigger) becomes `steal` and `articulation`."""
    modules = level.field("modules")
    for m in modules.items if modules else []:
        if m.kind != "struct" or m.field("kind") is None:
            continue
        base, _ = split_kind(m.field("kind").value)
        entry = mapping.get(base)
        if not entry or not entry.get("values", {}).get("mode", {}).get("voice_mode"):
            continue
        params = m.field("params")
        found = map_entry(params, "mode") if params is not None else None
        if not found:
            continue
        k, v = found
        mode = int(round(float(v.value)))
        parts = []
        if mode == 1:
            parts.append('"steal": 1.0')
        if mode == 3:
            parts.append('"articulation": 1.0')
        if parts:
            edits.put(k.start, v.end, ", ".join(parts))
        else:
            remove_entry(params, k, edits)


def rewrite_text(text, mapping, where):
    """Rewrites one patch text. Returns (new text, notes)."""
    root = parse(text)
    edits = Edits()
    notes = []
    levels = [n for n in walk(root) if n.kind == "struct" and n.name in ("Patch", "SubPatch")]
    for level in levels:
        voice_mode_split(level, mapping, edits)
        rewrite_level(level, mapping, edits, notes, where)
    return edits.apply(text), notes


# ---------------------------------------------------------------- files


def tracked_files():
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True).stdout
    return [p for p in out.decode().split("\0") if p and not p.startswith(FROZEN) and p not in SELF]


# Written in a test function, before its patch text, to keep that text in
# the old keys: the test checks that they are refused.
OLD_ON_PURPOSE = "rename-keys: old on purpose"


def old_on_purpose(text, at):
    """True when the function `at` is in says it keeps old keys or versions on purpose."""
    return OLD_ON_PURPOSE in text[max(text.rfind("fn ", 0, at), 0) : at]
RAW = re.compile(r'r(#+)"(.*?)"\1', re.S)
FENCE = re.compile(r"^```[a-z ]*\n(.*?)^```", re.S | re.M)


def patch_texts(path, text):
    """The patch texts in a file: the whole of a `.ron`, or each raw string holding `Patch(` in a `.rs`."""
    if path.endswith(".ron"):
        yield 0, len(text), text
    elif path.endswith(".md"):
        for m in FENCE.finditer(text):
            body = m.group(1)
            i = body.find("Patch(")
            if i >= 0:
                yield m.start(1) + i, m.end(1), body[i:]
    elif path.endswith(".rs"):
        for m in RAW.finditer(text):
            body = m.group(2)
            # A test that loads old keys on purpose marks its function, so
            # a rerun never makes the old patch new.
            if old_on_purpose(text, m.start()):
                continue
            i = body.find("Patch(")
            if i >= 0 and (i == 0 or not body[i - 1].isalnum()):
                yield m.start(2) + i, m.end(2), body[i:]


def rewrite_file(path, text, mapping):
    """Rewrites every patch text in one file. Returns (new text, notes)."""
    notes = []
    edits = Edits()
    for start, end, body in patch_texts(path, text):
        try:
            new, n = rewrite_text(body, mapping, path)
        except (RonError, IndexError, ValueError, AttributeError) as err:
            if path.endswith(".ron"):
                notes.append(f"{path}: not read ({err})")
            continue
        notes.extend(n)
        if new != body:
            edits.put(start, start + len(body), new)
    return edits.apply(text), notes


def bump_versions(text, mapping):
    """Sets the version of every kind left outside patch text, such as a Rust
    string `"core.fx.delay@1"`. Its values are not converted: `hand_hits` lists
    each numeric set of a converted parameter for a hand fix."""
    for base, entry in mapping.items():
        version = entry.get("version")
        if not version:
            continue
        pattern = re.compile(re.escape(base) + r"@(\d+)\b")

        def bumped(m, base=base, version=version):
            kept = old_on_purpose(text, m.start())
            return f"{base}@{version}" if int(m.group(1)) < version and not kept else m.group(0)

        text = pattern.sub(bumped, text)
    return text


def hand_hits(files, mapping, texts):
    """Lines outside patch text that name an old key near its module, or set a converted value by number."""
    hits = []
    olds = {}
    for base, entry in mapping.items():
        short = base.split(".")[-1]
        for group in ("params", "inputs", "outputs"):
            for old in entry.get(group, {}):
                olds.setdefault(old, set()).add(base)
        for key in entry.get("values", {}):
            olds.setdefault(key, set()).add(base)
    pattern = re.compile(r'"(' + "|".join(sorted(map(re.escape, olds), key=len, reverse=True)) + r')"') if olds else None
    for path in files:
        if not path.endswith((".rs", ".py", ".md", ".jsonl")) or path not in texts:
            continue
        lines = texts[path].split("\n")
        for i, line in enumerate(lines):
            if pattern is None:
                break
            for m in pattern.finditer(line):
                window = "\n".join(lines[max(0, i - 15) : i + 3])
                for base in olds[m.group(1)]:
                    tail = base.split(".", 1)[1]
                    names = (base, tail.replace(".", "::"), entry_consts(base))
                    if any(n and n in window for n in names):
                        hits.append(f"{path}:{i + 1}: {base} {m.group(1)}: {line.strip()[:120]}")
    return sorted(set(hits))


def entry_consts(base):
    """The descriptor constant a module's code names, by its last ID word (`delay` -> `DELAY`)."""
    return base.split(".")[-1].replace("-", "_").upper()


def run(apply=False, mapping_path=MAPPING, out=sys.stdout):
    with open(mapping_path, encoding="utf-8") as f:
        mapping = json.load(f)["modules"]
    files = tracked_files()
    changed, notes, texts = [], [], {}
    for path in files:
        full = os.path.join(ROOT, path)
        if not os.path.isfile(full):
            continue
        try:
            with open(full, encoding="utf-8") as f:
                text = f.read()
        except UnicodeDecodeError:
            continue
        texts[path] = text
        if not path.endswith((".ron", ".rs", ".md", ".py")):
            continue
        new, n = rewrite_file(path, text, mapping)
        new = bump_versions(new, mapping)
        notes.extend(n)
        if new != text:
            changed.append(path)
            texts[path] = new
            if apply:
                with open(full, "w", encoding="utf-8") as f:
                    f.write(new)
    print(f"{len(changed)} files with patch text to change.", file=out)
    for p in changed:
        print(f"  {p}", file=out)
    for n in sorted(set(notes)):
        print(f"note: {n}", file=out)
    hits = hand_hits(files, mapping, texts)
    print(f"{len(hits)} lines to check by hand:", file=out)
    for h in hits:
        print(f"  {h}", file=out)
    failed = guard(texts, mapping, out)
    return 1 if failed else 0


def guard(texts, mapping, out):
    """Fails when a module of a changed set is still at an old version in any patch text,
    except in a function marked as old on purpose."""
    failed = False
    for path, text in texts.items():
        if not path.endswith((".ron", ".rs", ".py", ".md")):
            continue
        for base, entry in mapping.items():
            version = entry.get("version")
            if not version:
                continue
            for m in re.finditer(re.escape(base) + r"@(\d+)", text):
                if int(m.group(1)) < version and not old_on_purpose(text, m.start()):
                    line = text.count("\n", 0, m.start()) + 1
                    print(f"guard: {path}:{line} names {base}@{m.group(1)}", file=out)
                    failed = True
    return failed


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--apply", action="store_true", help="rewrite the files")
    args = parser.parse_args(argv)
    return run(apply=args.apply)


if __name__ == "__main__":
    sys.exit(main())
