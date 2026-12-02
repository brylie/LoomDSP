"""Tests for scripts/reference_report.py."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import reference_report

OUTPUT = (
    "    loom-reference | same | /a/tests/reference/ok.wav\n"
    "\x1b[32mloom-reference | differs | /a/tests/reference/small.wav | 3 | 10 | 5.96e-8\x1b[0m\n"
    "loom-reference | differs | /a/tests/reference/patches/big.wav | 1 | 10 | 1e-3\n"
    "some other output\n"
)


class Report(unittest.TestCase):
    def test_lists_the_files_that_differ_largest_first(self):
        text, checked = reference_report.report(OUTPUT)
        self.assertEqual(checked, 3)
        lines = text.splitlines()
        self.assertTrue(lines[0].startswith("3 references checked, 2 not"), lines[0])
        self.assertIn("patches/big.wav: largest difference 0.001, 1 of 10", lines[1])
        self.assertIn("small.wav: largest difference 5.96e-08, 3 of 10", lines[2])
        self.assertEqual(len(lines), 3)

    def test_output_with_no_reference_counts_none(self):
        self.assertEqual(reference_report.report("nothing here\n")[1], 0)


if __name__ == "__main__":
    unittest.main()
