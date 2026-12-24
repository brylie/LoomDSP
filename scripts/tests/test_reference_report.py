"""Tests for scripts/reference_report.py."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import reference_report

OUTPUT = (
    "    kudelma-reference | same | /a/tests/reference/ok.wav\n"
    "\x1b[32mkudelma-reference | differs | /a/tests/reference/small.wav | 3 | 10 | 5.96e-8\x1b[0m\n"
    "kudelma-reference | differs | /a/tests/reference/patches/big.wav | 1 | 10 | 1e-3\n"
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

    def test_a_file_compared_twice_keeps_its_largest_difference(self):
        line = "kudelma-reference | differs | /a/tests/reference/twice.wav | {} | 10 | {}\n"
        for order in (("1", "1e-3"), ("2", "1e-6")), (("2", "1e-6"), ("1", "1e-3")):
            text, checked = reference_report.report("".join(line.format(*each) for each in order))
            self.assertEqual(checked, 1)
            self.assertIn("twice.wav: largest difference 0.001, 1 of 10", text)

    def test_output_with_no_reference_counts_none(self):
        self.assertEqual(reference_report.report("nothing here\n")[1], 0)

    def test_the_run_never_writes_a_reference(self):
        env = reference_report.environment({"KUDELMA_UPDATE_REFERENCES": "1", "PATH": "/bin"})
        self.assertNotEqual(env["KUDELMA_UPDATE_REFERENCES"], "1")
        self.assertEqual((env["KUDELMA_REPORT_REFERENCES"], env["PATH"]), ("1", "/bin"))


if __name__ == "__main__":
    unittest.main()
