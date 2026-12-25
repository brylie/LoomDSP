#!/usr/bin/env python3
"""Rename built-in module IDs and categories (ADR-0075), from one mapping file.

Usage:
    python3 scripts/rename_modules.py            # dry run: list what would change, run the guards
    python3 scripts/rename_modules.py --apply    # move the help pages, rewrite the files, run the guards

The mapping is `scripts/rename-modules.json`. The categories come from
kudelma-core's `CATEGORIES` (`crates/kudelma-core/src/descriptor/category.rs`), the
one table, which a Rust test checks against the specification. The script
holds no module names.
It is safe to run again: a tree that is already renamed has nothing to change,
and its guards still pass. So a branch that rebases onto a renamed main reruns
it to catch the old IDs it brought.

What it does, in order:
1. Checks the mapping: no new ID is an old one (several old IDs may share a
   new one, as when a module was renamed twice before release),
   and every new ID's prefix is a category slug.
2. With --apply, moves each help page `docs/modules/<old>.md` to `<new>.md`
   with `git mv`, so its hand-written notes move with it, and each icon
   `crates/kudelma-style/icons/<old>.svg` and site example
   `site/examples/<old>.ron` the same way. A file whose new
   name is already taken is reported and left. Run `mise run help-pages`
   afterwards.
3. Replaces every old ID, as a whole word, in the tracked text files. Frozen
   history (`frozen` in the mapping) is skipped. Files that need the
   maintainer's word (`needs_approval`) are listed, never written.
4. Sets each built-in descriptor's `category` to its slug's name in the table.
5. Runs the guards on the result (in memory for a dry run):
   - no old ID is left in any tracked file outside the skipped files,
     whatever its extension (`git grep` finds the files the replace does not
     read, such as HTML);
   - every `core.<prefix>.` outside test files and skipped files has a
     category slug or an allowed prefix.
6. With --apply, runs `cargo fmt --all`, because a longer ID can push a call
   past the line width.
7. Runs `scripts/rename_keys.py` (ADR-0076): port and parameter keys, and
   saved values, from `scripts/rename-keys.json`.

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
CATEGORY_SOURCE = os.path.join(ROOT, "crates", "kudelma-core", "src", "descriptor", "category.rs")
DESCRIPTORS = "crates/kudelma-modules/src/"
# The files named after a module's ID, which move with it.
NAMED_FILES = ("docs/modules/{}.md", "crates/kudelma-style/icons/{}.svg", "site/examples/{}.ron")

# A module ID token: `core.` and two parts of lowercase letters, digits, `-`, `_`.
ID_TOKEN = re.compile(r"(?<![A-Za-z0-9_.-])core\.([a-z0-9_-]+)\.([a-z0-9_-]+)(?![A-Za-z0-9_-])")


def load_mapping(path=MAPPING, categories=CATEGORY_SOURCE):
    """Reads the mapping file, and the categories from kudelma-core's `CATEGORIES`."""
    with open(path, encoding="utf-8") as f:
        mapping = json.load(f)
    with open(categories, encoding="utf-8") as f:
        rows = categories_in_rust(f.read())
    if not rows:
        raise SystemExit(f"no categories found in {categories}")
    mapping["categories"] = [{"name": n, "slug": s, "family": fam} for n, s, fam in rows]
    return mapping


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
    for old, new in ids.items():
        if new in ids:
            problems.append(f"{new} is both a new ID and an old one (a chain)")
        prefix = new.split(".")[1]
        if prefix not in slugs:
            problems.append(f"{new}: prefix '{prefix}' is not a category slug")
        if not re.fullmatch(r"core\.[a-z0-9]+\.[a-z0-9]+(-[a-z0-9]+)*", new):
            problems.append(f"{new}: a module ID is lowercase words joined by hyphens")
    return problems


def id_pattern(ids):
    """One regex that matches any old ID as a whole word.

    A following `.md`, `@1`, quote, or backtick still matches; a following
    letter, digit, `-`, or `_` does not, so `core.time.delay` never matches
    inside `core.time.delay1`.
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

    A descriptor is a struct literal with `id: "core.<slug>.<name>"` a few lines
    above `category: "..."`. A descriptor whose ID is a constant keeps its
    category. Returns the new text and the number of categories changed.
    """
    names = category_names(mapping)
    lines = text.split("\n")
    changed = 0
    last_id = None
    since_id = 0
    for i, line in enumerate(lines):
        m = re.match(r'\s*id:\s*"core\.([a-z0-9_-]+)\.', line)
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


def categories_in_rust(text):
    """The (name, slug, family) rows of a Rust `Category { name, slug, family }` table.

    The Rust table is `CATEGORIES` in kudelma-core. A test compares it with the mapping.
    """
    row = re.compile(
        r'Category\s*\{\s*name:\s*"([^"]*)",\s*slug:\s*"([^"]*)",\s*family:\s*Family::(\w+),?\s*\}'
    )
    return [m.groups() for m in row.finditer(text)]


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


def tracked_files(root=ROOT):
    """Every tracked file, read with `-z` so no path is quoted."""
    out = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
    return sorted({p for p in out.decode("utf-8").split("\0") if p})


def tracked_text_files(mapping, root=ROOT):
    """The tracked files with a text extension from the mapping."""
    exts = tuple("." + e for e in mapping["text_extensions"])
    return [p for p in tracked_files(root) if p.endswith(exts) or p.endswith("/patch.dict")]


def old_ids_elsewhere(mapping, pattern, read, root=ROOT):
    """Old IDs in tracked files the replace did not read, as `path:line: id` lines.

    `read` is the set of paths the replace read. `git grep -I` skips binary files.
    """
    args = ["git", "-c", "core.quotePath=false", "grep", "-I", "-n", "-F"]
    for old in mapping["ids"]:
        args += ["-e", old]
    found = subprocess.run(args, cwd=root, capture_output=True, text=True).stdout
    hits = []
    for line in found.splitlines():
        path, _, rest = line.partition(":")
        if path in read or is_skipped(path, mapping):
            continue
        number, _, text = rest.partition(":")
        for m in pattern.finditer(text):
            hits.append(f"{path}:{number}: {m.group(0)}")
    return hits


def unknown_prefixes(text, path, mapping):
    """The `core.<prefix>.<name>` tokens whose prefix is neither a slug nor allowed."""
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


def named_file_moves(mapping, root=ROOT):
    """The (old, new) paths of the help pages, icons, and site examples that exist, and those that cannot move.

    A file cannot move when its new name is already taken.
    """
    moves, blocked = [], []
    for old, new in mapping["ids"].items():
        for name in NAMED_FILES:
            src, dst = name.format(old), name.format(new)
            if os.path.exists(os.path.join(root, src)):
                if os.path.exists(os.path.join(root, dst)):
                    blocked.append(f"{src}: {dst} already exists")
                else:
                    moves.append((src, dst))
    return moves, blocked


def format_rust(root=ROOT):
    """Runs `cargo fmt --all` in a Cargo workspace. True when it passes or there is no workspace."""
    if not os.path.exists(os.path.join(root, "Cargo.toml")):
        return True
    try:
        return subprocess.run(["cargo", "fmt", "--all"], cwd=root).returncode == 0
    except FileNotFoundError:
        return False


def has_unmerged_paths(root=ROOT):
    """True while a merge or rebase has left conflicts in the index."""
    return bool(subprocess.check_output(["git", "ls-files", "-u"], cwd=root))


def run(apply, mapping, root=ROOT, out=sys.stdout):
    """Runs the rename (or the dry run) and the guards. Returns the exit status.

    It stops before touching anything while the index has unmerged paths, so
    a run during a conflict moves no help page.
    """
    if has_unmerged_paths(root):
        print("the index has unmerged paths: finish the merge or rebase first", file=out)
        return 1
    problems = check_mapping(mapping)
    if problems:
        for p in problems:
            print("mapping: " + p, file=out)
        return 2

    moves, blocked = named_file_moves(mapping, root)
    for src, dst in moves:
        print(f"move: {src} -> {dst}", file=out)
        if apply:
            subprocess.check_call(["git", "mv", src, dst], cwd=root)

    ids = mapping["ids"]
    pattern = id_pattern(ids)
    files = tracked_text_files(mapping, root)
    total_ids = total_categories = 0
    left, unknown, approval = [], [], []
    read = set()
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
        read.add(path)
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

    left.extend(old_ids_elsewhere(mapping, pattern, read, root))
    fmt_failed = apply and not format_rust(root)

    print(f"{len(moves)} named files to move, {total_ids} IDs and {total_categories} categories to change.", file=out)
    for path in approval:
        print(f"needs approval, not written: {path} names an old ID", file=out)
    status = 0
    if fmt_failed:
        print("guard: cargo fmt --all failed; run it by hand", file=out)
        status = 1
    for line in blocked:
        print("guard: file not moved: " + line, file=out)
        status = 1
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
    status = run(args.apply, load_mapping())
    # Then the port and parameter keys and saved values (ADR-0076), so a
    # branch that merges main reruns one script.
    import rename_keys

    return max(status, rename_keys.run(apply=args.apply))


if __name__ == "__main__":
    sys.exit(main())
