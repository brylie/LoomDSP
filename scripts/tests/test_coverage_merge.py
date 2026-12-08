"""Tests for scripts/coverage_merge.py."""

import os
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import coverage_merge

ROOT = "/work/loom"

# Two shards of the same build: the same files and lines, different hits.
# The LF and LH records are llvm's own line summary, which the script does
# not read (it counts the DA records).
SHARD_A = f"""SF:{ROOT}/crates/a/src/lib.rs
FN:1,f
DA:1,3
DA:2,0
DA:4,0
LF:9
LH:1
end_of_record
SF:{ROOT}/crates/b/src/lib.rs
DA:10,0
DA:11,0
end_of_record
"""

SHARD_B = f"""SF:{ROOT}/crates/a/src/lib.rs
DA:1,0
DA:2,5
DA:4,0
end_of_record
SF:{ROOT}/crates/b/src/lib.rs
DA:10,1
DA:11,0
end_of_record
"""


class Merge(unittest.TestCase):
    """Merging shard reports and checking the minimum."""

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)

    def write(self, name, text):
        """Writes a report into the test's folder and returns its path."""
        path = os.path.join(self.folder.name, name)
        with open(path, "w", encoding="utf-8") as out:
            out.write(text)
        return path

    def run_merge(self, *reports, minimum=50, shards=None):
        """Runs the script on the reports and returns its exit status."""
        argv = [*reports, "--min", str(minimum), "--out", os.path.join(self.folder.name, "out"), "--root", ROOT]
        if shards is not None:
            argv += ["--shards", str(shards)]
        return coverage_merge.main(argv)

    def out(self, name):
        """The path of one of the merged reports."""
        return os.path.join(self.folder.name, "out", name)

    def test_a_line_is_covered_when_any_shard_ran_it(self):
        files = coverage_merge.merge(
            [("a", coverage_merge.read_lcov(self.write("a", SHARD_A))), ("b", coverage_merge.read_lcov(self.write("b", SHARD_B)))]
        )
        self.assertEqual(files[f"{ROOT}/crates/a/src/lib.rs"], {1: 3, 2: 5, 4: 0})
        self.assertEqual(files[f"{ROOT}/crates/b/src/lib.rs"], {10: 1, 11: 0})

    def test_the_total_counts_the_da_lines(self):
        # 5 lines with code, 3 run in one shard or the other: 60%.
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), self.write("b", SHARD_B), minimum=60), 0)
        with open(self.out("coverage.txt"), encoding="utf-8") as text:
            last = text.read().splitlines()[-1].split()
        self.assertEqual(last, ["TOTAL", "5", "2", "60.00%"])

    def test_under_the_minimum_fails(self):
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), self.write("b", SHARD_B), minimum=61), 1)

    def test_one_shard_alone_counts_only_its_own_lines(self):
        # Shard A ran 1 line of 5, so it is no stand-in for the merge.
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), minimum=21), 1)
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), minimum=20), 0)

    def test_a_missing_shard_fails(self):
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), self.write("b", SHARD_B), shards=3, minimum=0), 1)
        self.assertFalse(os.path.exists(self.out("lcov.info")))

    def test_a_shard_with_another_file_fails(self):
        other = SHARD_B.replace("crates/b/", "crates/c/")
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), self.write("b", other), minimum=0), 1)

    def test_a_shard_with_other_lines_fails(self):
        other = SHARD_B.replace("DA:4,0", "DA:5,0")
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), self.write("b", other), minimum=0), 1)

    def test_the_merged_lcov_reads_back_the_same(self):
        self.run_merge(self.write("a", SHARD_A), self.write("b", SHARD_B))
        merged = coverage_merge.read_lcov(self.out("lcov.info"))
        self.assertEqual(merged[f"{ROOT}/crates/a/src/lib.rs"], {1: 3, 2: 5, 4: 0})
        with open(self.out("lcov.info"), encoding="utf-8") as text:
            self.assertIn("LF:3\nLH:2\nend_of_record", text.read())

    def test_cobertura_has_the_same_lines_under_the_root(self):
        self.run_merge(self.write("a", SHARD_A), self.write("b", SHARD_B))
        coverage = ET.parse(self.out("cobertura.xml")).getroot()
        self.assertEqual((coverage.get("lines-valid"), coverage.get("lines-covered")), ("5", "3"))
        self.assertEqual(coverage.get("line-rate"), "0.600000")
        classes = {c.get("filename"): c for c in coverage.iter("class")}
        self.assertEqual(sorted(classes), ["crates/a/src/lib.rs", "crates/b/src/lib.rs"])
        lines = {int(l.get("number")): int(l.get("hits")) for l in classes["crates/a/src/lib.rs"].iter("line")}
        self.assertEqual(lines, {1: 3, 2: 5, 4: 0})
        packages = [p.get("name") for p in coverage.iter("package")]
        self.assertEqual(packages, ["crates.a.src", "crates.b.src"])


if __name__ == "__main__":
    unittest.main()
