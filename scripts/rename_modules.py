#!/usr/bin/env python3
"""Rename built-in module IDs and categories (ADR-0073), from one mapping file.

Usage:
    python3 scripts/rename_modules.py            # dry run: list what would change, run the guards
    python3 scripts/rename_modules.py --apply    # move the help pages, rewrite the files, run the guards

The mapping is `scripts/rename-modules.json`. The script holds no module names.
It is safe to run again: a tree that is already renamed has nothing to change,
and its guards still pass. So a branch that rebases onto a renamed main reruns
it to catch the old IDs it brought.

What it does, in order:
1. Checks the mapping: no new ID is an old one, no two old IDs share a new one,
   and every new ID's prefix is a category slug.
2. With --apply, moves each help page `docs/modules/<old>.md` to `<new>.md`
   with `git mv`, so its hand-written notes move with it. Run
   `mise run help-pages` afterwards.
3. Replaces every old ID, as a whole word, in the tracked text files. Frozen
   history (`frozen` in the mapping) is skipped. Files that need the
   maintainer's word (`needs_approval`) are listed, never written.
4. Sets each built-in descriptor's `category` to its slug's name in the table.
5. Runs the guards on the result (in memory for a dry run):
   - no old ID is left outside the skipped files;
   - every `loom.<prefix>.` outside test files and skipped files has a
     category slug or an allowed prefix.

Exit status: 0 when the guards pass, 1 when one fails, 2 when the mapping is wrong.
"""

import argparse
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAPPING = os.path.join(ROOT, "scripts", "rename-modules.json")
DESCRIPTORS = "crates/loom-modules/src/"

# A module ID token: `loom.` and two parts of lowercase letters, digits, `-`, `_`.
ID_TOKEN = re.compile(r"(?<![A-Za-z0-9_.-])loom\.([a-z0-9_-]+)\.([a-z0-9_-]+)(?![A-Za-z0-9_-])")


def load_mapping(path=MAPPING):
    """Reads the mapping file."""
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def check_mapping(mapping):
    """Returns the problems with the mapping itself, as lines. Empty when it is sound."""
    problems = []
    slugs = {c["slug"] for c in mapping["categories"]}
    names = [c["name"] for c in mapping["categories"]]
    if len(names) != len(set(names)):
        problems.append("two categories share a name")
    if len(slugs) != len(mapping["categories"]):
        problems.append("two categories share a slug")
    ids = mapping["ids"]
    news = list(ids.values())
    if len(news) != len(set(news)):
        problems.append("two old IDs map to one new ID")
    for old, new in ids.items():
        if new in ids:
            problems.append(f"{new} is both a new ID and an old one (a chain)")
        prefix = new.split(".")[1]
        if prefix not in slugs:
            problems.append(f"{new}: prefix '{prefix}' is not a category slug")
        if not re.fullmatch(r"loom\.[a-z0-9]+\.[a-z0-9]+(-[a-z0-9]+)*", new):
            problems.append(f"{new}: a module ID is lowercase words joined by hyphens")
    return problems


def id_pattern(ids):
    """One regex that matches any old ID as a whole word.

    A following `.md`, `@1`, quote, or backtick still matches; a following
    letter, digit, `-`, or `_` does not, so `loom.time.delay` never matches
    inside `loom.time.delay1`.
    """
    alternatives = "|".join(re.escape(old) for old in sorted(ids, key=len, reverse=True))
    return re.compile(r"(?<![A-Za-z0-9_.-])(" + alternatives + r")(?![A-Za-z0-9_-])")


def replace_ids(text, ids, pattern=None):
    """Returns the text with every old ID replaced, and the number replaced."""
    pattern = pattern or id_pattern(ids)
    return pattern.subn(lambda m: ids[m.group(1)], text)


def category_names(mapping):
    """Maps each slug to its category's name."""
    return {c["slug"]: c["name"] for c in mapping["categories"]}


def set_categories(text, mapping):
    """Sets the `category` of each descriptor whose `id` is a string literal.

    A descriptor is a struct literal with `id: "loom.<slug>.<name>"` a few lines
    above `category: "..."`. A descriptor whose ID is a constant keeps its
    category. Returns the new text and the number of categories changed.
    """
    names = category_names(mapping)
    lines = text.split("\n")
    changed = 0
    last_id = None
    since_id = 0
    for i, line in enumerate(lines):
        m = re.match(r'\s*id:\s*"loom\.([a-z0-9_-]+)\.', line)
        if m:
            last_id, since_id = m.group(1), 0
            continue
        since_id += 1
        c = re.match(r'(\s*category:\s*")([^"]*)(".*)', line)
        if c and last_id is not None and since_id <= 6:
            want = names.get(last_id)
            if want is not None and c.group(2) != want:
                lines[i] = c.group(1) + want + c.group(3)
                changed += 1
            last_id = None
    return "\n".join(lines), changed


def is_skipped(path, mapping):
    """True for frozen files and files that need approval."""
    for prefix in list(mapping["frozen"]) + list(mapping["needs_approval"]):
        if path == prefix or (prefix.endswith("/") and path.startswith(prefix)):
            return True
    return False


def is_test_path(path, mapping):
    """True for test code, where fake IDs with any prefix are allowed."""
    p = "/" + path
    return any(marker in p for marker in mapping["test_paths"])


def tracked_text_files(mapping, root=ROOT):
    """The tracked files with a text extension from the mapping."""
    out = subprocess.check_output(["git", "ls-files"], cwd=root, text=True)
    exts = tuple("." + e for e in mapping["text_extensions"])
    return [p for p in out.splitlines() if p.endswith(exts) or p.endswith("/patch.dict")]


def unknown_prefixes(text, path, mapping):
    """The `loom.<prefix>.<name>` tokens whose prefix is neither a slug nor allowed."""
    if is_test_path(path, mapping):
        return []
    slugs = {c["slug"] for c in mapping["categories"]}
    allowed = set(mapping["allowed_prefixes"])
    found = []
    for n, line in enumerate(text.split("\n"), 1):
        for m in ID_TOKEN.finditer(line):
            prefix = m.group(1)
            if prefix not in slugs and prefix not in allowed:
                found.append(f"{path}:{n}: {m.group(0)}")
    return found


def help_page_moves(mapping, root=ROOT):
    """The (old, new) help page paths whose old page exists."""
    moves = []
    for old, new in mapping["ids"].items():
        src = f"docs/modules/{old}.md"
        if os.path.exists(os.path.join(root, src)):
            moves.append((src, f"docs/modules/{new}.md"))
    return moves


def run(apply, mapping, root=ROOT, out=sys.stdout):
    """Runs the rename (or the dry run) and the guards. Returns the exit status."""
    problems = check_mapping(mapping)
    if problems:
        for p in problems:
            print("mapping: " + p, file=out)
        return 2

    moves = help_page_moves(mapping, root)
    for src, dst in moves:
        print(f"move: {src} -> {dst}", file=out)
        if apply:
            subprocess.check_call(["git", "mv", src, dst], cwd=root)

    ids = mapping["ids"]
    pattern = id_pattern(ids)
    files = tracked_text_files(mapping, root)
    total_ids = total_categories = 0
    left, unknown, approval = [], [], []
    for path in files:
        full = os.path.join(root, path)
        if not os.path.exists(full):
            continue
        with open(full, encoding="utf-8", errors="surrogateescape") as f:
            text = f.read()
        if path in mapping["needs_approval"]:
            if pattern.search(text):
                approval.append(path)
            continue
        if is_skipped(path, mapping):
            continue
        new, n_ids = replace_ids(text, ids, pattern)
        n_cat = 0
        if path.startswith(DESCRIPTORS) and not is_test_path(path, mapping):
            new, n_cat = set_categories(new, mapping)
        if n_ids or n_cat:
            print(f"edit: {path}: {n_ids} IDs, {n_cat} categories", file=out)
            total_ids += n_ids
            total_categories += n_cat
            if apply:
                with open(full, "w", encoding="utf-8", errors="surrogateescape") as f:
                    f.write(new)
        for m in pattern.finditer(new):
            left.append(f"{path}: {m.group(0)}")
        unknown.extend(unknown_prefixes(new, path, mapping))

    print(f"{len(moves)} help pages to move, {total_ids} IDs and {total_categories} categories to change.", file=out)
    for path in approval:
        print(f"needs approval, not written: {path} names an old ID", file=out)
    status = 0
    for line in left:
        print("guard: old ID left: " + line, file=out)
        status = 1
    for line in unknown:
        print("guard: unknown prefix: " + line, file=out)
        status = 1
    if status == 0:
        print("guards pass", file=out)
    return status


def main(argv=None):
    """Parses the arguments and runs."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--apply", action="store_true", help="write the changes (default: dry run)")
    args = parser.parse_args(argv)
    return run(args.apply, load_mapping())


if __name__ == "__main__":
    sys.exit(main())
