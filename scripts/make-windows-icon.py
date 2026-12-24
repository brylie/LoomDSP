#!/usr/bin/env python3
"""Pack the app icon's PNG files into packaging/windows/kudelma.ico.

An .ico file is a small table followed by the pictures. The PNG files go in
unchanged, which Windows has read since Vista. Run it again when
packaging/macos/AppIcon.iconset changes:

    python3 scripts/make-windows-icon.py
"""

import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ICONSET = ROOT / "packaging/macos/AppIcon.iconset"
ICON = ROOT / "packaging/windows/kudelma.ico"
# Pixel size, and the picture drawn at that size.
PICTURES = [
    (16, "icon_16x16.png"),
    (32, "icon_32x32.png"),
    (64, "icon_32x32@2x.png"),
    (128, "icon_128x128.png"),
    (256, "icon_256x256.png"),
]


def pack(pictures):
    """Return the bytes of an .ico file that holds the given PNG pictures."""
    offset = 6 + 16 * len(pictures)
    table = struct.pack("<HHH", 0, 1, len(pictures))
    for size, png in pictures:
        if png[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", png[16:24]) != (size, size):
            raise ValueError(f"not a {size} by {size} PNG")
        # One byte holds the size, and 0 stands for 256.
        edge = size % 256
        table += struct.pack("<BBBBHHII", edge, edge, 0, 0, 1, 32, len(png), offset)
        offset += len(png)
    return table + b"".join(png for _, png in pictures)


if __name__ == "__main__":
    ICON.write_bytes(pack([(size, (ICONSET / name).read_bytes()) for size, name in PICTURES]))
    print(ICON.relative_to(ROOT))
