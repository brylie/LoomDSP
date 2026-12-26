#!/bin/sh
# Checks the Linux download as a player uses it: unpacks it into a folder
# with awkward characters in its name, runs install.sh, validates the menu
# entry, starts the app from that entry, checks that the window has the
# entry's ID, and uninstalls. The release workflow runs it on every build.
# It works in a temporary home folder and leaves your own alone.
#
# Usage:
#   scripts/check-linux-install.sh dist/Kudelma-VERSION-linux-x86_64.tar.gz
#
# It needs desktop-file-validate (desktop-file-utils), gio (libglib2.0-bin),
# xvfb-run (xvfb), xwininfo (x11-utils), and a Vulkan driver, such as Mesa's
# software one (mesa-vulkan-drivers).
#
# It cannot say how a real desktop looks: there is no menu, no dock, no
# Wayland, no sound, and no MIDI here.
set -eu

[ "$#" -eq 1 ] || { echo "usage: check-linux-install.sh ARCHIVE" >&2; exit 2; }
id=io.github.brylie.kudelma
work=$(mktemp -d)
app=""
finish() {
    # Only the app this script started: its path holds the temporary folder.
    if [ -n "$app" ]; then
        for pid in $(pgrep -f "$work/unpacked" || true); do kill "$pid" 2>/dev/null || true; done
    fi
    rm -rf "$work"
}
trap finish EXIT

# A space, a quote, a dollar sign and a backslash each mean something in a
# menu entry's command.
folder="$work/unpacked/My \"own\" \$ynths \\ more"
mkdir -p "$folder" "$work/home"
tar -xzf "$1" -C "$folder" --strip-components=1

export HOME="$work/home" XDG_DATA_HOME="$work/home/data dir"
sh "$folder/install.sh"
entry="$XDG_DATA_HOME/applications/$id.desktop"
desktop-file-validate "$entry"
command=$(sed -n 's/^StartupWMClass=//p' "$entry")
[ "$command" = "$id" ] || { echo "The entry names the window '$command', not '$id'." >&2; exit 1; }
for size in 16 32 48 64 128 256 512; do
    test -s "$XDG_DATA_HOME/icons/hicolor/${size}x$size/apps/$id.png"
done
"$HOME/.local/bin/kudelma-app" "$folder/patch-library/patches/subtractive.ron" --dump-ui --frames 4800 | head -c 1 | grep -q '{'

# A virtual X screen. gio reads the entry's command as a desktop does.
app=started
# On a Wayland desktop the app would choose the real screen over this one.
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export ENTRY="$entry" ID="$id"
# shellcheck disable=SC2016 # the inner shell expands these
xvfb-run -a -s "-screen 0 1600x1000x24" sh -c '
    gio launch "$ENTRY"
    tries=0
    while [ "$tries" -lt 60 ]; do
        window=$(xwininfo -root -tree | grep -F "(\"$ID\" \"$ID\")" | head -n 1 || true)
        if [ -n "$window" ]; then
            number=$(printf "%s\n" "$window" | grep -o "0x[0-9a-f]*" | head -n 1)
            # The app shows its window only after it has drawn a frame.
            if xwininfo -id "$number" | grep -q IsViewable; then
                echo "The window opened from the menu entry:$window"
                exit 0
            fi
        fi
        sleep 1
        tries=$((tries + 1))
    done
    echo "No window with the ID $ID opened from the menu entry. The windows:" >&2
    xwininfo -root -tree >&2
    exit 1
'

sh "$folder/install.sh" --uninstall
left=$(find "$work/home/.local" "$XDG_DATA_HOME" \( -type f -o -type l \) \( -name "*$id*" -o -name kudelma-app \))
[ -z "$left" ] || { echo "Uninstalling left: $left" >&2; exit 1; }
echo "The Linux download installs, starts and uninstalls."
