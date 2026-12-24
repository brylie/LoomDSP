"""Tests for scripts/release_version.py (ADR-0097): release tags and notes ranges."""

import os
import re
import sys
import tomllib
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))

import release_version as rv  # noqa: E402


class Tags(unittest.TestCase):
    """Which tags are release tags, and how they sort."""

    def test_release_tags_parse(self):
        """Final, alpha, beta, and rc tags are release tags."""
        for tag in ["v0.1.0", "v0.1.0-alpha.1", "v0.1.0-beta.2", "v0.1.0-rc.1", "v10.20.30-rc.11"]:
            self.assertIsNotNone(rv.parse(tag), tag)

    def test_other_tags_are_refused(self):
        """No v, an undotted label, an unknown label, or extra text are refused."""
        for tag in ["0.1.0", "v0.1.0-rc1", "v0.1.0-pre.1", "v0.1", "v0.1.0-rc.1+build", "vx.1.0", "v0.1.0-rc."]:
            self.assertIsNone(rv.parse(tag), tag)

    def test_semver_order(self):
        """Labels sort alpha, beta, rc, then final; numbers sort as numbers."""
        order = ["v0.1.0-alpha.1", "v0.1.0-beta.1", "v0.1.0-rc.2", "v0.1.0-rc.10", "v0.1.0", "v0.1.1-rc.1", "v0.2.0"]
        self.assertEqual(sorted(reversed(order), key=rv.parse), order)


class NotesStart(unittest.TestCase):
    """Where the generated release notes start."""

    TAGS = ["v0.1.0-rc.1", "v0.1.0-rc.2", "v0.1.0", "v0.2.0-rc.1", "nightly"]

    def test_first_release_has_no_start(self):
        """The first tag lists no range: the workflow writes a short note instead."""
        self.assertEqual(rv.notes_start("v0.1.0-rc.1", ["v0.1.0-rc.1"]), "")

    def test_rc_starts_after_previous_tag(self):
        """rc.2 lists what changed since rc.1."""
        self.assertEqual(rv.notes_start("v0.1.0-rc.2", self.TAGS), "v0.1.0-rc.1")

    def test_first_final_has_no_start(self):
        """0.1.0 after only rc tags lists from the start, not just since rc.2."""
        self.assertEqual(rv.notes_start("v0.1.0", self.TAGS), "")

    def test_final_starts_after_previous_final(self):
        """0.2.0 lists everything since 0.1.0, its own rcs included."""
        self.assertEqual(rv.notes_start("v0.2.0", self.TAGS + ["v0.2.0"]), "v0.1.0")

    def test_next_rc_starts_after_final(self):
        """0.2.0-rc.1 lists what changed since 0.1.0."""
        self.assertEqual(rv.notes_start("v0.2.0-rc.1", self.TAGS), "v0.1.0")

    def test_later_tags_are_ignored(self):
        """A tag made again for an old version never starts after a newer one."""
        self.assertEqual(rv.notes_start("v0.1.0-rc.2", self.TAGS + ["v0.3.0"]), "v0.1.0-rc.1")


class Check(unittest.TestCase):
    """The lines the workflow reads, and the refusals."""

    def test_rc_tag(self):
        """An rc tag matching Cargo.toml is a pre-release with dotted file names."""
        self.assertEqual(
            rv.check("v0.1.0-rc.1", "0.1.0", []),
            ["version=0.1.0-rc.1", "prerelease=true", "notes_start="],
        )

    def test_final_tag(self):
        """A final tag is a full release."""
        self.assertEqual(
            rv.check("v0.1.0", "0.1.0", ["v0.1.0-rc.1"]),
            ["version=0.1.0", "prerelease=false", "notes_start="],
        )

    def test_mismatch_is_refused(self):
        """A tag whose version differs from Cargo.toml stops the workflow."""
        with self.assertRaisesRegex(ValueError, "does not match"):
            rv.check("v0.2.0-rc.1", "0.1.0", [])

    def test_undotted_rc_is_refused(self):
        """rc1 is refused with the form to use."""
        with self.assertRaisesRegex(ValueError, "v0.1.0-rc.1"):
            rv.check("v0.1.0-rc1", "0.1.0", [])

    def test_rc_must_be_marked_prerelease(self):
        """An rc published without the pre-release box is refused."""
        with self.assertRaisesRegex(ValueError, "pre-release"):
            rv.check("v0.1.0-rc.1", "0.1.0", [], marked_prerelease=False)

    def test_final_must_not_be_marked_prerelease(self):
        """A final release marked as a pre-release is refused."""
        with self.assertRaisesRegex(ValueError, "must not"):
            rv.check("v0.1.0", "0.1.0", [], marked_prerelease=True)

    def test_matching_box_passes(self):
        """A box that agrees with the tag passes."""
        self.assertEqual(rv.check("v0.1.0-rc.1", "0.1.0", [], marked_prerelease=True)[1], "prerelease=true")

    def test_cargo_version_is_the_first(self):
        """The workspace version is the first version line, not a dependency's."""
        text = '[workspace.package]\nversion = "0.1.0"\n\n[dependencies]\nx = { version = "2.0" }\n'
        self.assertEqual(rv.cargo_version(text), "0.1.0")


ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


class SigningNames(unittest.TestCase):
    """fnox.toml and the release workflow name the same signing secrets."""

    def test_ci_profile_matches_the_workflow(self):
        """Every secret the workflow reads is in fnox.toml's ci profile, and no other."""
        with open(os.path.join(ROOT, "fnox.toml"), "rb") as f:
            listed = set(tomllib.load(f)["profiles"]["ci"]["secrets"])
        with open(os.path.join(ROOT, ".github", "workflows", "release.yml")) as f:
            workflow = f.read()
        used = set(re.findall(r"\$\{\{ secrets\.([A-Z0-9_]+) \}\}", workflow))
        self.assertEqual(used, listed)
        names = re.search(r'names="([A-Z0-9_ ]+)"', workflow).group(1).split()
        self.assertEqual(set(names), listed)

    def test_local_names_are_what_the_signing_script_reads(self):
        """The local secrets are the two names scripts/sign-macos.sh reads."""
        with open(os.path.join(ROOT, "fnox.toml"), "rb") as f:
            local = set(tomllib.load(f)["secrets"])
        self.assertEqual(local, {"KUDELMA_SIGN_IDENTITY", "KUDELMA_NOTARY_PROFILE"})


if __name__ == "__main__":
    unittest.main()
