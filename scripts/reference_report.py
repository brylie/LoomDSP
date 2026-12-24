#!/usr/bin/env python3
"""List the reference renders that are not bit-identical to today's render.

`mise run reference-report` runs this. It runs the reference tests with
KUDELMA_REPORT_REFERENCES=1 and prints one line per file that differs, with the
largest difference. It rewrites nothing and fails only when a test fails or no
reference was checked. A difference may be a platform difference, which the
tolerance allows, or a stale file (docs/design/module-test-harness.md, Reference
files).
"""

import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PREFIX = "kudelma-reference"
# Colour codes that nextest may add.
ANSI = re.compile(r"\x1b\[[0-9;]*m")


def parse(output):
    """Splits the lines in `output` into (same, differing): the paths that are
    bit-identical, and (path, samples that differ, samples, largest)."""
    same, differing = set(), {}
    for line in ANSI.sub("", output).splitlines():
        fields = line.strip().split(" | ")
        if fields[:2] == [PREFIX, "same"] and len(fields) == 3:
            same.add(fields[2])
        elif fields[:2] == [PREFIX, "differs"] and len(fields) == 6:
            # Two tests may compare one file. The larger difference counts.
            found = (int(fields[3]), int(fields[4]), float(fields[5]))
            differing[fields[2]] = max(found, differing.get(fields[2], found), key=lambda each: each[2])
    return same - set(differing), differing


def report(output):
    """The report's text and how many references it read."""
    same, differing = parse(output)
    checked = len(same) + len(differing)
    lines = [f"{checked} references checked, {len(differing)} not bit-identical to this machine's render."]
    for path, (count, total, largest) in sorted(differing.items(), key=lambda item: -item[1][2]):
        name = path.split("tests/reference/")[-1].split("tests\\reference\\")[-1]
        lines.append(f"  {name}: largest difference {largest:.3g}, {count} of {total} samples")
    return "\n".join(lines), checked


def environment(inherited):
    """The tests' environment: they report, and they never write a reference,
    whatever the caller's environment says."""
    return {**inherited, "KUDELMA_REPORT_REFERENCES": "1", "KUDELMA_UPDATE_REFERENCES": "0"}


def main():
    # The test queue: one test run at a time on the machine (docs/dev/test-runs.md).
    command = [
        sys.executable,
        os.path.join(ROOT, "scripts", "test_run.py"),
        "queue",
        "--",
        "cargo",
        "nextest",
        "run",
        "-p",
        "kudelma-modules",
        "--no-fail-fast",
        "--success-output",
        "immediate",
        "--failure-output",
        "immediate",
        "-E",
        "test(/^(reference|patches)::/)",
    ]
    run = subprocess.run(
        command,
        cwd=ROOT,
        env=environment(os.environ),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    text, checked = report(run.stdout)
    if run.returncode != 0 or checked == 0:
        print(run.stdout)
    print(text)
    if checked == 0:
        print("No reference was checked, so the tests did not run as expected.", file=sys.stderr)
        return 1
    return run.returncode


if __name__ == "__main__":
    sys.exit(main())
