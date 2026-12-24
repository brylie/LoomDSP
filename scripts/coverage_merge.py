#!/usr/bin/env python3
"""Merge the line coverage of one or more lcov reports, and check it.

    python scripts/coverage_merge.py --min 80 --out target [--shards N] [GROUP=]LCOV...

Each LCOV file is the lcov report of one run of the tests (`mise run
coverage-lcov`). CI runs the tests in shards, each with a part of the tests
(the Coverage jobs in .github/workflows/ci.yml); locally there is one file.

The shards of one group build the same test binaries, so their reports list
the same files, lines, and functions; only the hit counts differ. The script
checks that, so a partial shard fails instead of lowering the total quietly.
Shards of different groups test different crates, so their reports may
differ: the merged report has every line that any group lists. Reports with
no `GROUP=` are one group. Each report must hold lines, and with `--shards N`
there must be exactly N files, so a missing shard fails too.
A line or a function is covered when any shard ran it, as in one unsharded
run: the hits of the shards add up.

It writes into the `--out` folder:

- `lcov.info`: the merged report, lines (`DA`) and functions (`FN`,
  `FNDA`), for the test review's unrun public functions;
- `lines.info`: the same report for Codecov, with lines only and each hit
  count at most `MOST_HITS`. When threads race on one counter, llvm can
  give a count just under 2^64, and two shards then add up to more than 64
  bits hold. Function names are nine tenths of the full report, and
  Codecov does not need them;
- `cobertura.xml`: the same lines, for GitHub's code coverage;
- `coverage.txt`: lines, missed lines, and percent per file, and the total.

It exits with status 1 if the total line coverage is under `--min` percent,
if the reports hold no lines at all, or if a report cannot be read.

The total counts the `DA` records: one per line that has code. Codecov and
GitHub (and so the "Restrict code coverage" rule of the main branch
ruleset) count the same lines. `cargo llvm-cov report` prints a different
TOTAL, from llvm's own line summary (the `LF` and `LH` records), which
counts some lines more than once: on 8 December 2026 it gave 94.77% where
the `DA` records gave 95.14%.
"""

import argparse
import os
import sys
from xml.sax.saxutils import quoteattr


# The largest hit count written for Codecov: it fits in a signed 32-bit
# number. A line is covered or not, so a larger count says nothing more.
MOST_HITS = 2**31 - 1


class MergeError(Exception):
    """The reports cannot be merged: a shard is missing, unreadable, or
    differs from the others."""


def read_lcov(path):
    """Reads an lcov file. Returns {source file: record}, in the order of the
    file. A record holds "lines", {line number: hits}, and "functions",
    {function name: [first line, hits]}."""
    files = {}
    record = None
    try:
        with open(path, encoding="utf-8") as report:
            for number, raw in enumerate(report, 1):
                line = raw.rstrip("\n")
                try:
                    if line.startswith("SF:"):
                        name = line[3:]
                        if name in files:
                            raise MergeError(f"{path}: {name} is listed twice")
                        record = files[name] = {"lines": {}, "functions": {}}
                    elif line == "end_of_record":
                        record = None
                    elif line.startswith(("DA:", "FN:", "FNDA:")):
                        if record is None:
                            raise MergeError(f"{path}:{number}: a record before any SF record")
                        if line.startswith("DA:"):
                            at, hits = line[3:].split(",")[:2]
                            lines = record["lines"]
                            lines[int(at)] = lines.get(int(at), 0) + int(hits)
                        elif line.startswith("FN:"):
                            at, function = line[3:].split(",", 1)
                            record["functions"].setdefault(function, [int(at), 0])[0] = int(at)
                        else:
                            hits, function = line[5:].split(",", 1)
                            record["functions"].setdefault(function, [None, 0])[1] += int(hits)
                except ValueError as error:
                    raise MergeError(f"{path}:{number}: cannot read {line!r} ({error})") from error
    except OSError as error:
        raise MergeError(f"cannot read {path}: {error}") from error
    for name, record in files.items():
        for function, (at, _) in record["functions"].items():
            if at is None:
                raise MergeError(f"{path}: {name} has FNDA for {function} but no FN")
    return files


def merge(reports):
    """Merges the reports of `read_lcov`, adding the hits of each line and
    each function. Raises MergeError if the reports do not list the same
    files, lines, and functions."""
    if not reports:
        raise MergeError("no reports to merge")
    (first_path, first), rest = reports[0], reports[1:]
    merged = {
        name: {"lines": dict(record["lines"]), "functions": {f: list(v) for f, v in record["functions"].items()}}
        for name, record in first.items()
    }
    for path, files in rest:
        if set(files) != set(merged):
            only_here = sorted(set(files) - set(merged))[:3]
            only_first = sorted(set(merged) - set(files))[:3]
            raise MergeError(
                f"{path} and {first_path} list different files"
                f" (only in {path}: {only_here}; only in {first_path}: {only_first})"
            )
        for name, record in files.items():
            into = merged[name]
            if set(record["lines"]) != set(into["lines"]):
                raise MergeError(f"{path} and {first_path} list different lines of {name}")
            functions = {f: at for f, (at, _) in record["functions"].items()}
            if functions != {f: at for f, (at, _) in into["functions"].items()}:
                raise MergeError(f"{path} and {first_path} list different functions of {name}")
            for at, hits in record["lines"].items():
                into["lines"][at] += hits
            for function, (_, hits) in record["functions"].items():
                into["functions"][function][1] += hits
    return merged


def merge_groups(groups):
    """Merges the merged reports of groups that built different crates. A line
    or function that any group lists is in the result, and its hits add up."""
    merged = {}
    for files in groups:
        for name, record in files.items():
            into = merged.setdefault(name, {"lines": {}, "functions": {}})
            for at, hits in record["lines"].items():
                into["lines"][at] = into["lines"].get(at, 0) + hits
            for function, (at, hits) in record["functions"].items():
                known = into["functions"].setdefault(function, [at, 0])
                known[0] = min(known[0], at)
                known[1] += hits
    return merged


def read_groups(arguments):
    """Reads the reports, each `GROUP=path` or a path alone, and merges them,
    first in each group and then the groups."""
    groups = {}
    for argument in arguments:
        group, path = argument.split("=", 1) if "=" in argument else ("", argument)
        files = read_lcov(path)
        if len(arguments) > 1 and not any(record["lines"] for record in files.values()):
            raise MergeError(f"{path} holds no lines with code")
        groups.setdefault(group, []).append((path, files))
    return merge_groups([merge(reports) for reports in groups.values()])


def totals(lines):
    """Returns (lines with code, lines run) of one file's {line: hits}."""
    return len(lines), sum(1 for hits in lines.values() if hits > 0)


def percent(found, hit):
    """The share of lines run, in percent; 100 for a file with no lines."""
    return 100.0 * hit / found if found else 100.0


def write_lcov(files, path, for_codecov=False):
    """Writes the merged lines and functions as an lcov file. For Codecov it
    leaves the functions out, and caps the hits at `MOST_HITS`."""
    with open(path, "w", encoding="utf-8") as out:
        for name, record in files.items():
            lines, functions = record["lines"], record["functions"]
            found, hit = totals(lines)
            out.write(f"SF:{name}\n")
            if not for_codecov:
                for function, (at, _) in functions.items():
                    out.write(f"FN:{at},{function}\n")
                for function, (_, hits) in functions.items():
                    out.write(f"FNDA:{hits},{function}\n")
                run = sum(1 for _, hits in functions.values() if hits > 0)
                out.write(f"FNF:{len(functions)}\nFNH:{run}\n")
            for number in sorted(lines):
                hits = min(lines[number], MOST_HITS) if for_codecov else lines[number]
                out.write(f"DA:{number},{hits}\n")
            out.write(f"LF:{found}\nLH:{hit}\nend_of_record\n")


def relative(name, root):
    """The file's path under `root`, or the path itself if it is elsewhere."""
    if root and name.startswith(root.rstrip("/") + "/"):
        return name[len(root.rstrip("/")) + 1 :]
    return name


def rate(found, hit):
    """The share of lines run, from 0 to 1, as Cobertura writes it."""
    return f"{(hit / found if found else 1.0):.6f}"


def write_cobertura(files, path, root):
    """Writes the merged lines as a Cobertura XML file, one package per
    folder and one class per file, with paths under `root`."""
    files = {name: record["lines"] for name, record in files.items()}
    found = sum(len(lines) for lines in files.values())
    hit = sum(totals(lines)[1] for lines in files.values())
    packages = {}
    for name, lines in files.items():
        file = relative(name, root)
        packages.setdefault(os.path.dirname(file), []).append((file, lines))
    with open(path, "w", encoding="utf-8") as out:
        out.write('<?xml version="1.0" ?>\n')
        out.write(
            f'<coverage line-rate="{rate(found, hit)}" branch-rate="0" lines-covered="{hit}"'
            f' lines-valid="{found}" branches-covered="0" branches-valid="0" complexity="0"'
            ' version="1" timestamp="0">\n'
        )
        out.write(f"  <sources><source>{quoteattr(root or '.')[1:-1]}</source></sources>\n")
        out.write("  <packages>\n")
        for package, members in sorted(packages.items()):
            p_found = sum(len(lines) for _, lines in members)
            p_hit = sum(totals(lines)[1] for _, lines in members)
            out.write(
                f"    <package name={quoteattr(package.replace('/', '.'))}"
                f' line-rate="{rate(p_found, p_hit)}" branch-rate="0" complexity="0">\n'
            )
            out.write("      <classes>\n")
            for file, lines in members:
                f_found, f_hit = totals(lines)
                out.write(
                    f"        <class name={quoteattr(os.path.basename(file))} filename={quoteattr(file)}"
                    f' line-rate="{rate(f_found, f_hit)}" branch-rate="0" complexity="0">\n'
                )
                out.write("          <methods/>\n          <lines>\n")
                for number in sorted(lines):
                    out.write(f'            <line number="{number}" hits="{lines[number]}"/>\n')
                out.write("          </lines>\n        </class>\n")
            out.write("      </classes>\n    </package>\n")
        out.write("  </packages>\n</coverage>\n")


def summary(files, root):
    """A table of lines, missed lines, and percent per file, then the total.
    Returns the table, the total percent, and the number of lines."""
    files = {name: record["lines"] for name, record in files.items()}
    rows = []
    all_found = all_hit = 0
    for name in sorted(files, key=lambda n: relative(n, root)):
        found, hit = totals(files[name])
        all_found += found
        all_hit += hit
        rows.append((relative(name, root), found, found - hit, percent(found, hit)))
    rows.append(("TOTAL", all_found, all_found - all_hit, percent(all_found, all_hit)))
    width = max(len(row[0]) for row in rows)
    text = [f"{'File':<{width}}  {'Lines':>8}  {'Missed':>8}  {'Cover':>7}"]
    text += [f"{name:<{width}}  {found:>8}  {missed:>8}  {cover:>6.2f}%" for name, found, missed, cover in rows]
    return "\n".join(text) + "\n", percent(all_found, all_hit), all_found


def main(argv=None):
    """Merges, writes, and checks; returns the exit status."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("lcov", nargs="+", help="the lcov report of each shard, as GROUP=path when the shards test different crates")
    parser.add_argument("--min", type=float, required=True, help="minimum line coverage, in percent")
    parser.add_argument("--out", required=True, help="folder for the merged reports")
    parser.add_argument("--shards", type=int, help="fail unless there are exactly this many reports")
    parser.add_argument("--root", default=os.getcwd(), help="the checkout's folder, cut from the paths")
    args = parser.parse_args(argv)
    try:
        if args.shards is not None and len(args.lcov) != args.shards:
            raise MergeError(f"{len(args.lcov)} reports, but {args.shards} shards")
        files = read_groups(args.lcov)
    except MergeError as error:
        print(f"coverage_merge: {error}", file=sys.stderr)
        return 1
    text, total, found = summary(files, args.root)
    try:
        os.makedirs(args.out, exist_ok=True)
        write_lcov(files, os.path.join(args.out, "lcov.info"))
        write_lcov(files, os.path.join(args.out, "lines.info"), for_codecov=True)
        write_cobertura(files, os.path.join(args.out, "cobertura.xml"), args.root)
        with open(os.path.join(args.out, "coverage.txt"), "w", encoding="utf-8") as out:
            out.write(text)
    except OSError as error:
        print(f"coverage_merge: cannot write the reports: {error}", file=sys.stderr)
        return 1
    print(text.splitlines()[-1])
    if found == 0:
        # No lines at all would read as 100%: a broken report, not a pass.
        print("coverage_merge: the reports hold no lines with code", file=sys.stderr)
        return 1
    if total < args.min:
        print(f"coverage_merge: line coverage {total:.2f}% is under the minimum of {args.min:g}%", file=sys.stderr)
        return 1
    print(f"Line coverage {total:.2f}%, minimum {args.min:g}%")
    return 0


if __name__ == "__main__":
    sys.exit(main())
