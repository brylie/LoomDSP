"""Tests for the Linux menu entry and packaging/linux/install.sh.

They run the real script in a temporary home folder, on any system with a
POSIX shell. scripts/check-linux-install.sh checks the packed download on
Linux with the desktop's own tools.
"""

import os
import re
import shutil
import struct
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LINUX = ROOT / "packaging/linux"
ID = "io.github.brylie.kudelma"


def text(value):
    """A value's text, as the Desktop Entry specification unescapes it."""
    return re.sub(r"\\(.)", lambda m: {"s": " ", "n": "\n", "t": "\t", "r": "\r"}.get(m[1], m[1]), value)


def program(value):
    """The program an Exec value starts: one quoted word, with no percent sign."""
    word = re.fullmatch(r'"((?:[^"`$\\]|\\["`$\\])*)"', text(value))
    if not word:
        raise AssertionError(f"not one quoted word: {value}")
    if "%" in value:
        raise AssertionError(f"a percent sign: {value}")
    return re.sub(r"\\(.)", r"\1", word[1])


@unittest.skipUnless(os.name == "posix", "needs a POSIX shell")
class LinuxInstall(unittest.TestCase):
    """Each test has its own home and its own unpacked download."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()
        self.home = self.root / "home"
        self.home.mkdir()

    def unpack(self, name="Kudelma"):
        """A stand-in for the unpacked download, in a folder called `name`."""
        folder = self.root / name
        (folder / "desktop/icons").mkdir(parents=True)
        shutil.copy(LINUX / "install.sh", folder)
        shutil.copy(LINUX / f"{ID}.desktop", folder / "desktop")
        for size in (16, 48):
            (folder / f"desktop/icons/{size}x{size}.png").write_bytes(b"picture")
        (folder / "kudelma-app").write_text("#!/bin/sh\necho started\n")
        (folder / "kudelma-app").chmod(0o755)
        return folder

    def run_script(self, folder, *options, code=0, **env):
        """Runs install.sh from another folder, and checks its exit code."""
        base = {"PATH": os.environ["PATH"], "HOME": str(self.home)}
        done = subprocess.run(
            ["sh", str(folder / "install.sh"), *options],
            env={**base, **env}, cwd=self.root, capture_output=True, text=True, check=False,
        )
        self.assertEqual(done.returncode, code, done.stdout + done.stderr)
        return done.stdout + done.stderr

    def entry(self, data=None):
        """The installed menu entry's keys."""
        path = (data or self.home / ".local/share") / f"applications/{ID}.desktop"
        lines = path.read_text().splitlines()
        self.assertEqual(lines[0], "[Desktop Entry]")
        return dict(line.split("=", 1) for line in lines[1:])

    def files(self):
        """Every file and link under the home folder."""
        return sorted(str(p.relative_to(self.home)) for p in self.home.rglob("*") if p.is_symlink() or p.is_file())

    def test_installs_only_what_it_says_and_takes_it_out(self):
        """The three kinds of file, in the player's own folders, and nothing after."""
        folder = self.unpack()
        self.run_script(folder)
        self.run_script(folder)
        self.assertEqual(self.files(), [
            ".local/bin/kudelma-app",
            f".local/share/applications/{ID}.desktop",
            f".local/share/icons/hicolor/16x16/apps/{ID}.png",
            f".local/share/icons/hicolor/48x48/apps/{ID}.png",
        ])
        self.assertEqual((self.home / ".local/bin/kudelma-app").resolve(), folder / "kudelma-app")
        self.run_script(folder, "--uninstall")
        self.assertEqual(self.files(), [])
        self.assertTrue((folder / "kudelma-app").exists())
        self.run_script(folder, "--uninstall")

    def test_the_entry_starts_the_app_from_any_folder(self):
        """Characters that mean something in a menu entry reach the app's path."""
        names = ["with space", 'a "quote"', "$HOME `id`", "back\\slash\\\\two", "a&b|c;d#e", "it's", "Ääni"]
        for name in names:
            with self.subTest(name=name):
                folder = self.unpack(name)
                self.run_script(folder)
                keys = self.entry()
                self.assertEqual(program(keys["Exec"]), str(folder / "kudelma-app"))
                self.assertEqual(text(keys["TryExec"]), str(folder / "kudelma-app"))

    def test_a_folder_an_entry_cannot_name_is_refused(self):
        """The format cannot write these, or GLib hides the entry (%)."""
        for name in ("a=b", "two\nlines", "100% mine"):
            with self.subTest(name=name):
                self.assertIn("Rename the folder", self.run_script(self.unpack(name), code=1))
        self.assertEqual(self.files(), [])

    def test_follows_the_xdg_data_folder(self):
        """An absolute XDG_DATA_HOME is used. A relative one is ignored."""
        folder = self.unpack()
        data = self.home / "my data"
        self.run_script(folder, XDG_DATA_HOME=str(data))
        self.assertEqual(self.entry(data)["Icon"], ID)
        self.assertFalse((self.home / ".local/share").exists())
        self.run_script(folder, "--uninstall", XDG_DATA_HOME=str(data))
        self.assertEqual(self.files(), [])
        self.run_script(folder, XDG_DATA_HOME="relative")
        self.entry()

    def test_a_newer_folder_takes_over(self):
        """Running the script from a new version moves the entry and the link."""
        self.run_script(self.unpack("old"))
        new = self.unpack("new")
        self.run_script(new)
        self.assertEqual(program(self.entry()["Exec"]), str(new / "kudelma-app"))
        self.assertEqual((self.home / ".local/bin/kudelma-app").resolve(), new / "kudelma-app")

    def test_another_programs_file_is_left_alone(self):
        """A real file at the link's place survives installing and uninstalling."""
        mine = self.home / ".local/bin/kudelma-app"
        mine.parent.mkdir(parents=True)
        mine.write_text("mine")
        folder = self.unpack()
        self.assertIn("Left", self.run_script(folder))
        self.assertIn("Left", self.run_script(folder, "--uninstall"))
        self.assertEqual(mine.read_text(), "mine")

    def test_wrong_use_changes_nothing(self):
        """A wrong option, a missing app, and a missing home each stop first."""
        folder = self.unpack()
        self.run_script(folder, "--remove", code=1)
        self.run_script(folder, code=1, HOME="")
        (folder / "kudelma-app").unlink()
        self.run_script(folder, code=1)
        self.assertEqual(self.files(), [])


class LinuxMenuEntry(unittest.TestCase):
    """The committed files agree with the app and with each other."""

    def test_the_app_and_the_entry_share_one_id(self):
        """Else the desktop shows the window as a second app with no icon."""
        app = (ROOT / "crates/kudelma-app/src/window_start.rs").read_text()
        self.assertEqual(re.findall(r'APP_ID: &str = "([^"]+)"', app), [ID])
        keys = (LINUX / f"{ID}.desktop").read_text().splitlines()
        self.assertIn(f"StartupWMClass={ID}", keys)
        self.assertIn(f"Icon={ID}", keys)
        # A RON file is not always a patch, so the entry claims no file type.
        self.assertFalse([key for key in keys if key.startswith("MimeType=")])

    def test_the_hand_made_icon_has_its_size(self):
        """The one size that the macOS icon does not have."""
        png = (LINUX / "icon-48.png").read_bytes()
        self.assertEqual(struct.unpack(">II", png[16:24]), (48, 48))


if __name__ == "__main__":
    unittest.main()
