# The install window of the macOS disk image: dmgbuild reads this file
# (docs/design/releases.md, "Downloads"). scripts/package-release.sh runs
#
#   dmgbuild -s packaging/macos/dmg-settings.py -D app=PATH -D background=PATH \
#       Kudelma dist/Kudelma-VERSION-macos-ARCH.dmg
#
# dmgbuild writes the window layout straight into the image, so no Finder
# script runs. That keeps the build working on a CI machine with no screen.
# The window shows the app on the left and the Applications folder on the
# right, over a background that tells the player to drag one onto the other.
#
# `defines` comes from dmgbuild: the -D values above. The background,
# packaging/macos/dmg-background.tiff, holds the picture at 1x and 2x, made
# from the 1x and 2x pictures exported from source/dmg-background.svg with
# `tiffutil -cathidpicheck dmg-background.png dmg-background@2x.png -out
# dmg-background.tiff`. It is dark like the canvas: a gold cable runs from
# the app to Applications, and grey pills sit under Finder's labels so that
# both the black (Light Mode) and the white (Dark Mode) label text read.
import os.path

application = defines["app"]  # noqa: F821 (given by dmgbuild)
app_name = os.path.basename(application)

# A compressed, read-only image (LZFSE on APFS). It opens on macOS 10.13
# and later, which every Mac that runs Kudelma has.
format = "ULFO"
filesystem = "APFS"
files = [application]
symlinks = {"Applications": "/Applications"}
# No hide_extensions: it writes Finder data onto the app, which breaks
# `codesign --verify --strict` on the signed app. Finder hides ".app" anyway.

# The window: 640 x 400 points of content, icons at 128 points. These
# numbers are the ones the background picture is drawn for, so change them
# only together with the picture.
background = defines["background"]  # noqa: F821
window_rect = ((200, 120), (640, 400))
icon_size = 128
text_size = 13
icon_locations = {
    app_name: (160, 200),
    "Applications": (480, 200),
}
default_view = "icon-view"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
arrange_by = None
