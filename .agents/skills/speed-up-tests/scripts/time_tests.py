#!/usr/bin/env python3
"""Time chosen tests one at a time, each with its own binary, before and
after a change, with the load beside every number.

Before a change:

    python3 time_tests.py before TESTS.txt BEFORE.tsv

TESTS.txt holds one test per line: the nextest binary id, a space, and the
test's name, as `cargo nextest list --workspace` gives them, for example
`kudelma-modules::integration reverb::the_mix_is_equal_power`.

After the change:

    python3 time_tests.py after BEFORE.tsv AFTER.tsv

For each test in BEFORE.tsv it runs the test of the same name, or, if the
test became a module of parts, every test under `NAME::`. It prints the
slowest part's wall time (nextest runs the parts side by side), the user
CPU summed over the parts, the part count, and the mean load.

Build the tests first (`cargo nextest run --workspace --no-run`), and do
not rebuild while this runs: a build replaces the binaries being timed.
"""

import json
import os
import resource
import subprocess
import sys
import time


def suites():
    """The nextest listing of the workspace, by binary id."""
    listing = subprocess.run(
        ["cargo", "nextest", "list", "--workspace", "--message-format", "json"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    return json.loads(listing)["rust-suites"]


def run_one(suite, name):
    """Runs one test alone. Returns wall seconds, user CPU seconds, the
    load at the start, and whether it passed."""
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    load = os.getloadavg()[0]
    start = time.time()
    result = subprocess.run(
        [suite["binary-path"], "--exact", name, "--nocapture"],
        cwd=suite["cwd"],
        capture_output=True,
        text=True,
    )
    wall = time.time() - start
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    return wall, after.ru_utime - before.ru_utime, load, result.returncode == 0


def before(tests_file, out_file):
    """Times each listed test and writes binary, name, wall, user, load, ok."""
    all_suites = suites()
    rows = []
    for line in open(tests_file):
        line = line.strip()
        if not line:
            continue
        binary, name = line.split(" ", 1)
        suite = all_suites.get(binary)
        if not suite or name not in suite["testcases"]:
            print("missing", binary, name, flush=True)
            continue
        wall, user, load, ok = run_one(suite, name)
        row = (binary, name, f"{wall:.2f}", f"{user:.2f}", f"{load:.1f}", "ok" if ok else "FAIL")
        rows.append(row)
        print("\t".join(row), flush=True)
    with open(out_file, "w") as out:
        for row in rows:
            out.write("\t".join(row) + "\n")


def after(before_file, out_file):
    """Times each test of `before_file`, or its parts, and writes the
    before and after numbers side by side."""
    all_suites = suites()
    rows = []
    for line in open(before_file):
        columns = line.rstrip("\n").split("\t")
        if len(columns) < 6:
            continue
        binary, name, wall_before, user_before = columns[:4]
        suite = all_suites.get(binary)
        names = [n for n in (suite or {}).get("testcases", {}) if n == name or n.startswith(name + "::")]
        if not names:
            print("missing", binary, name, flush=True)
            continue
        runs = [run_one(suite, n) for n in names]
        row = (
            binary,
            name,
            wall_before,
            user_before,
            f"{max(r[0] for r in runs):.2f}",
            f"{sum(r[1] for r in runs):.2f}",
            str(len(runs)),
            f"{sum(r[2] for r in runs) / len(runs):.1f}",
            "ok" if all(r[3] for r in runs) else "FAIL",
        )
        rows.append(row)
        print("\t".join(row), flush=True)
    with open(out_file, "w") as out:
        for row in rows:
            out.write("\t".join(row) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in ("before", "after"):
        sys.exit(__doc__)
    {"before": before, "after": after}[sys.argv[1]](sys.argv[2], sys.argv[3])
