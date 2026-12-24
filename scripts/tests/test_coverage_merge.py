"""Tests for scripts/coverage_merge.py."""

import os
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

SCRIPTS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, SCRIPTS)
sys.path.insert(0, os.path.join(os.path.dirname(SCRIPTS), ".agents", "skills", "review-tests", "scripts"))
import coverage_merge
import measure_tests

ROOT = "/work/kudelma"

# Two shards of the same build: the same files and lines, different hits.
# The LF and LH records are llvm's own line summary, which the script does
# not read (it counts the DA records).
SHARD_A = f"""SF:{ROOT}/crates/a/src/lib.rs
FN:1,f
FN:4,g
FNDA:2,f
FNDA:0,g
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
FN:1,f
FN:4,g
FNDA:1,f
FNDA:0,g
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
        self.assertEqual(files[f"{ROOT}/crates/a/src/lib.rs"]["lines"], {1: 3, 2: 5, 4: 0})
        self.assertEqual(files[f"{ROOT}/crates/b/src/lib.rs"]["lines"], {10: 1, 11: 0})

    def test_function_hits_add_up_over_the_shards(self):
        files = coverage_merge.merge(
            [("a", coverage_merge.read_lcov(self.write("a", SHARD_A))), ("b", coverage_merge.read_lcov(self.write("b", SHARD_B)))]
        )
        self.assertEqual(files[f"{ROOT}/crates/a/src/lib.rs"]["functions"], {"f": [1, 3], "g": [4, 0]})

    def test_a_function_run_in_either_shard_counts_as_run(self):
        only_b = SHARD_B.replace("FNDA:0,g", "FNDA:7,g")
        self.run_merge(self.write("a", SHARD_A), self.write("b", only_b))
        with open(self.out("lcov.info"), encoding="utf-8") as text:
            merged = text.read()
        self.assertIn("FN:4,g\n", merged)
        self.assertIn("FNDA:7,g\n", merged)
        self.assertIn("FNF:2\nFNH:2\n", merged)

    def test_a_shard_with_other_functions_fails(self):
        other = SHARD_B.replace("FN:4,g", "FN:5,g")
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), self.write("b", other), minimum=0), 1)

    def test_reports_with_no_lines_fail(self):
        empty = f"SF:{ROOT}/crates/a/src/lib.rs\nend_of_record\n"
        self.assertEqual(self.run_merge(self.write("a", empty), self.write("b", empty), minimum=0), 1)

    def test_a_missing_report_fails(self):
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), os.path.join(self.folder.name, "none.info"), minimum=0), 1)

    def test_a_malformed_record_fails(self):
        broken = SHARD_B.replace("DA:1,0", "DA:one,0")
        self.assertEqual(self.run_merge(self.write("a", SHARD_A), self.write("b", broken), minimum=0), 1)

    def test_the_test_review_finds_an_unrun_public_function_in_the_merged_report(self):
        # The review reads FN and FNDA from the merged file and the source
        # under its root: `g` ran in no shard, `f` in both.
        root = os.path.join(self.folder.name, "repo")
        os.makedirs(os.path.join(root, "crates", "a", "src"))
        with open(os.path.join(root, "crates", "a", "src", "lib.rs"), "w", encoding="utf-8") as source:
            source.write("pub fn f() {\n    one();\n}\npub fn g() {\n    two();\n}\n")
        a = SHARD_A.replace(ROOT, root).replace("DA:4,0", "DA:5,0")
        b = SHARD_B.replace(ROOT, root).replace("DA:4,0", "DA:5,0")
        self.assertEqual(self.run_merge(self.write("a", a), self.write("b", b), minimum=0), 0)
        measure_tests._SOURCES.clear()
        report = measure_tests.coverage(Path(root), None, Path(self.out("lcov.info")))
        unrun = report["unrun_pub_fns"]["a"]
        self.assertEqual(len(unrun), 1, unrun)
        self.assertIn("crates/a/src/lib.rs:4 g", unrun[0])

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

    def test_groups_that_built_different_crates_are_united(self):
        # `rest` did not build the tests of crate a: it lists fewer of its
        # lines, and a file of its own.
        rest = f"SF:{ROOT}/crates/a/src/lib.rs\nFN:4,g\nFNDA:3,g\nDA:4,3\nend_of_record\n"
        rest += f"SF:{ROOT}/crates/c/src/lib.rs\nDA:7,0\nend_of_record\n"
        a, b, c = self.write("a", SHARD_A), self.write("b", SHARD_B), self.write("c", rest)
        self.assertEqual(self.run_merge(f"one={a}", f"one={b}", f"rest={c}", shards=3), 0)
        files = coverage_merge.read_lcov(self.out("lcov.info"))
        self.assertEqual(files[f"{ROOT}/crates/a/src/lib.rs"]["lines"], {1: 3, 2: 5, 4: 3})
        self.assertEqual(files[f"{ROOT}/crates/a/src/lib.rs"]["functions"], {"f": [1, 3], "g": [4, 3]})
        self.assertEqual(files[f"{ROOT}/crates/b/src/lib.rs"]["lines"], {10: 1, 11: 0})
        self.assertEqual(files[f"{ROOT}/crates/c/src/lib.rs"]["lines"], {7: 0})

    def test_shards_of_one_group_must_still_agree(self):
        other = self.write("b", SHARD_B.replace("DA:4,0", "DA:5,0"))
        self.assertEqual(self.run_merge(f"one={self.write('a', SHARD_A)}", f"one={other}", minimum=0), 1)

    def test_a_group_with_an_empty_report_fails(self):
        empty = self.write("b", "")
        self.assertEqual(self.run_merge(f"one={self.write('a', SHARD_A)}", f"rest={empty}", minimum=0), 1)

    def test_the_merged_lcov_reads_back_the_same(self):
        self.run_merge(self.write("a", SHARD_A), self.write("b", SHARD_B))
        merged = coverage_merge.read_lcov(self.out("lcov.info"))
        self.assertEqual(merged[f"{ROOT}/crates/a/src/lib.rs"]["lines"], {1: 3, 2: 5, 4: 0})
        with open(self.out("lcov.info"), encoding="utf-8") as text:
            self.assertIn("LF:3\nLH:2\nend_of_record", text.read())

    def test_the_report_for_codecov_has_the_same_lines_and_no_functions(self):
        self.run_merge(self.write("a", SHARD_A), self.write("b", SHARD_B))
        full = coverage_merge.read_lcov(self.out("lcov.info"))
        lines = coverage_merge.read_lcov(self.out("lines.info"))
        self.assertEqual({name: record["lines"] for name, record in lines.items()}, {name: record["lines"] for name, record in full.items()})
        with open(self.out("lines.info"), encoding="utf-8") as text:
            self.assertNotIn("FN", text.read())

    def test_the_report_for_codecov_caps_counts_that_overflow(self):
        """llvm gives counts just under 2^64 when threads race, and two of
        them add up to more than 64 bits hold."""
        huge = SHARD_A.replace("DA:1,3", f"DA:1,{2**64 - 2}")
        self.run_merge(self.write("a", huge), self.write("b", huge))
        name = f"{ROOT}/crates/a/src/lib.rs"
        lines = coverage_merge.read_lcov(self.out("lines.info"))[name]["lines"]
        self.assertEqual(lines, {1: 2**31 - 1, 2: 0, 4: 0})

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
