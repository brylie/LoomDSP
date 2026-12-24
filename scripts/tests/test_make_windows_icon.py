"""Tests for scripts/make-windows-icon.py."""

import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("make_windows_icon", ROOT / "scripts/make-windows-icon.py")
icon = importlib.util.module_from_spec(spec)
spec.loader.exec_module(icon)


class WindowsIcon(unittest.TestCase):
    """The committed icon and the way it is packed."""

    def test_committed_icon_matches_the_macos_pictures(self):
        """A new app picture must reach Windows too."""
        pictures = [(size, (icon.ICONSET / name).read_bytes()) for size, name in icon.PICTURES]
        self.assertEqual(icon.ICON.read_bytes(), icon.pack(pictures))

    def test_wrong_size_is_refused(self):
        """A picture under the wrong size would look blurred on Windows."""
        png = (icon.ICONSET / "icon_16x16.png").read_bytes()
        with self.assertRaises(ValueError):
            icon.pack([(32, png)])


if __name__ == "__main__":
    unittest.main()
