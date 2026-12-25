"""Tests for scripts/rename_modules.py (ADR-0075)."""

import io
import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import rename_modules

MAPPING = {
    "categories": [
        {"name": "Filter", "slug": "filter", "family": "FiltersAndEffects"},
        {"name": "Effect", "slug": "fx", "family": "FiltersAndEffects"},
        {"name": "Route", "slug": "route", "family": "LevelAndRouting"},
    ],
    "ids": {
        "core.time.delay": "core.fx.delay-line",
        "core.time.delay1": "core.route.delay1",
        "core.eq.eq": "core.filter.eq",
    },
    "allowed_prefixes": {"role": ""},
    "text_extensions": ["rs", "ron", "md"],
    "frozen": {"docs/adr/": ""},
    "needs_approval": {"AGENTS.md": ""},
    "test_paths": ["/tests/", "/tests.rs"],
}


def read_file(path):
    """Reads a test file's text and closes it."""
    with open(path, encoding="utf-8") as f:
        return f.read()


class Mapping(unittest.TestCase):
    def test_the_shipped_mapping_is_sound(self):
        self.assertEqual(rename_modules.check_mapping(rename_modules.load_mapping()), [])

    def test_a_chain_is_refused(self):
        bad = dict(MAPPING, ids={"core.a.x": "core.fx.y", "core.fx.y": "core.fx.z"})
        self.assertTrue(any("chain" in p for p in rename_modules.check_mapping(bad)))

    def test_two_old_ids_may_share_a_new_one(self):
        both = dict(MAPPING, ids={"core.time.delay": "core.fx.delay-line", "core.fx.delayline": "core.fx.delay-line"})
        self.assertEqual(rename_modules.check_mapping(both), [])

    def test_a_prefix_outside_the_table_is_refused(self):
        bad = dict(MAPPING, ids={"core.a.x": "core.nope.x"})
        self.assertTrue(any("not a category slug" in p for p in rename_modules.check_mapping(bad)))

    def test_an_underscore_in_a_new_id_is_refused(self):
        bad = dict(MAPPING, ids={"core.a.x": "core.fx.two_words"})
        self.assertTrue(any("hyphens" in p for p in rename_modules.check_mapping(bad)))


class Replace(unittest.TestCase):
    def test_whole_ids_only(self):
        text = 'kind: "core.time.delay@1", "core.time.delay1@1", core.time.delayed, [x](core.eq.eq.md)'
        new, n = rename_modules.replace_ids(text, MAPPING["ids"])
        self.assertEqual(
            new,
            'kind: "core.fx.delay-line@1", "core.route.delay1@1", core.time.delayed, [x](core.filter.eq.md)',
        )
        self.assertEqual(n, 3)

    def test_a_second_run_changes_nothing(self):
        once, _ = rename_modules.replace_ids("core.time.delay core.eq.eq", MAPPING["ids"])
        twice, n = rename_modules.replace_ids(once, MAPPING["ids"])
        self.assertEqual((twice, n), (once, 0))


class Categories(unittest.TestCase):
    def test_a_descriptor_takes_its_slugs_category(self):
        text = 'id: "core.fx.delay-line",\n    version: 1,\n    name: "Delay Line",\n    category: "Time",\n'
        new, n = rename_modules.set_categories(text, MAPPING)
        self.assertIn('category: "Effect",', new)
        self.assertEqual(n, 1)

    def test_a_descriptor_with_a_constant_id_is_left_alone(self):
        text = "id: SUM_MODULE,\n    category: \"Structure\",\n"
        self.assertEqual(rename_modules.set_categories(text, MAPPING), (text, 0))


class Guard(unittest.TestCase):
    def test_an_unknown_prefix_is_reported_outside_tests(self):
        text = "see core.cycle.notes and core.role.filter and core.fx.delay"
        self.assertEqual(
            rename_modules.unknown_prefixes(text, "docs/design/x.md", MAPPING),
            ["docs/design/x.md:1: core.cycle.notes"],
        )

    def test_fake_ids_in_tests_are_allowed(self):
        self.assertEqual(rename_modules.unknown_prefixes("core.none.such", "crates/a/tests/b.rs", MAPPING), [])


class Run(unittest.TestCase):
    """The whole run on a small git repository."""

    def make_repo(self, files):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = tmp.name
        subprocess.check_call(["git", "init", "-q", root])
        for path, text in files.items():
            full = os.path.join(root, path)
            os.makedirs(os.path.dirname(full), exist_ok=True)
            with open(full, "w", encoding="utf-8") as f:
                f.write(text)
        subprocess.check_call(["git", "add", "-A"], cwd=root)
        return root

    def test_apply_moves_pages_rewrites_text_and_skips_frozen_files(self):
        root = self.make_repo(
            {
                "docs/modules/core.eq.eq.md": "# EQ\nSee [Delay Line](core.time.delay.md).\n",
                "docs/adr/0001-x.md": "core.eq.eq stays\n",
                "AGENTS.md": "core.eq.eq waits\n",
                "examples/a.ron": 'kind: "core.eq.eq@1"\n',
            }
        )
        out = io.StringIO()
        self.assertEqual(rename_modules.run(True, MAPPING, root, out), 0, out.getvalue())
        read = lambda p: read_file(os.path.join(root, p))
        self.assertFalse(os.path.exists(os.path.join(root, "docs/modules/core.eq.eq.md")))
        self.assertIn("(core.fx.delay-line.md)", read("docs/modules/core.filter.eq.md"))
        self.assertEqual(read("docs/adr/0001-x.md"), "core.eq.eq stays\n")
        self.assertEqual(read("AGENTS.md"), "core.eq.eq waits\n")
        self.assertEqual(read("examples/a.ron"), 'kind: "core.filter.eq@1"\n')
        self.assertIn("needs approval, not written: AGENTS.md", out.getvalue())
        again = io.StringIO()
        self.assertEqual(rename_modules.run(True, MAPPING, root, again), 0)
        self.assertIn("0 named files to move, 0 IDs and 0 categories", again.getvalue())

    def test_a_dry_run_writes_nothing_and_fails_on_an_unknown_prefix(self):
        root = self.make_repo({"docs/a.md": "core.eq.eq and core.cycle.notes\n"})
        out = io.StringIO()
        self.assertEqual(rename_modules.run(False, MAPPING, root, out), 1)
        self.assertEqual(read_file(os.path.join(root, "docs/a.md")), "core.eq.eq and core.cycle.notes\n")
        self.assertIn("unknown prefix: docs/a.md:1: core.cycle.notes", out.getvalue())


    def test_an_old_id_in_a_file_the_replace_does_not_read_fails_the_guard(self):
        root = self.make_repo({"site/a.html": "<a href=core.eq.eq.html>EQ</a>\n"})
        out = io.StringIO()
        self.assertEqual(rename_modules.run(True, MAPPING, root, out), 1)
        self.assertIn("old ID left: site/a.html:1: core.eq.eq", out.getvalue())

    def test_a_help_page_whose_new_name_is_taken_is_left_and_reported(self):
        root = self.make_repo(
            {
                "docs/modules/core.eq.eq.md": "# old\n",
                "docs/modules/core.filter.eq.md": "# new\n",
            }
        )
        out = io.StringIO()
        self.assertEqual(rename_modules.run(True, MAPPING, root, out), 1)
        self.assertEqual(read_file(os.path.join(root, "docs/modules/core.eq.eq.md")), "# old\n")
        self.assertIn("file not moved: docs/modules/core.eq.eq.md", out.getvalue())

    def test_a_module_takes_its_icon_and_site_example_with_it(self):
        """Files named after a module ID move with it, whichever folder holds them."""
        root = self.make_repo(
            {
                "crates/kudelma-style/icons/core.eq.eq.svg": "<svg/>\n",
                "site/examples/core.eq.eq.ron": "(version: 1)\n",
            }
        )
        self.assertEqual(rename_modules.run(True, MAPPING, root, io.StringIO()), 0)
        for name in ("crates/kudelma-style/icons/{}.svg", "site/examples/{}.ron"):
            self.assertFalse(os.path.exists(os.path.join(root, name.format("core.eq.eq"))))
            self.assertTrue(os.path.exists(os.path.join(root, name.format("core.filter.eq"))))

    def test_a_run_during_a_conflict_stops_before_moving_anything(self):
        root = self.make_repo({"docs/modules/core.eq.eq.md": "# EQ\n", "docs/a.md": "x\n"})
        blob = subprocess.check_output(["git", "hash-object", "-w", "docs/a.md"], cwd=root, text=True).strip()
        entries = "".join(f"100644 {blob} {stage}\tdocs/a.md\n" for stage in (1, 2, 3))
        subprocess.run(["git", "update-index", "--index-info"], cwd=root, input=entries, text=True, check=True)
        out = io.StringIO()
        self.assertEqual(rename_modules.run(True, MAPPING, root, out), 1)
        self.assertIn("unmerged paths", out.getvalue())
        self.assertTrue(os.path.exists(os.path.join(root, "docs/modules/core.eq.eq.md")))


class CategoryTable(unittest.TestCase):
    """The script reads its categories from kudelma-core's `CATEGORIES`, the one table."""

    def test_the_shipped_mapping_takes_categories_from_kudelma_core(self):
        rows = rename_modules.categories_in_rust(read_file(rename_modules.CATEGORY_SOURCE))
        self.assertGreater(len(rows), 0)
        got = [(c["name"], c["slug"], c["family"]) for c in rename_modules.load_mapping()["categories"]]
        self.assertEqual(got, rows)

    def test_rows_are_read_from_the_rust_table(self):
        text = (
            'pub const CATEGORIES: &[Category] = &[\n'
            '    Category { name: "Oscillator", slug: "osc", family: Family::Sources },\n'
            '    Category {\n        name: "I/O",\n        slug: "io",\n        family: Family::Interface,\n    },\n'
            '];\n'
        )
        self.assertEqual(
            rename_modules.categories_in_rust(text),
            [("Oscillator", "osc", "Sources"), ("I/O", "io", "Interface")],
        )


if __name__ == "__main__":
    unittest.main()
