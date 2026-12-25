#!/bin/sh
# Adds Kudelma to your applications menu, for you only. It needs no sudo.
#
#   ./install.sh              add Kudelma to the menu
#   ./install.sh --uninstall  take it out again
#
# The app stays in this folder, so keep the folder. If you move it, or
# unpack a newer version, run ./install.sh again from the new place.
#
# It writes only these files, in the folders of the XDG base directory
# specification:
#   ~/.local/share/applications/io.github.brylie.kudelma.desktop
#   ~/.local/share/icons/hicolor/SIZE/apps/io.github.brylie.kudelma.png
#   ~/.local/bin/kudelma-app   (a link to the app in this folder)
# With XDG_DATA_HOME set, the first two go there instead of ~/.local/share.
set -eu

# The same ID as the window's (crates/kudelma-app), so the desktop knows
# that the open window belongs to this menu entry.
id=io.github.brylie.kudelma

say() { printf '%s\n' "$*"; }
fail() {
    printf 'install.sh: %s\n' "$*" >&2
    exit 1
}

uninstall=""
case "${1:-}" in
"") ;;
--uninstall) uninstall=yes ;;
-h | --help)
    say "usage: ./install.sh [--uninstall]"
    exit 0
    ;;
*) fail "unknown option '$1' (use --uninstall, or nothing)" ;;
esac
[ "$#" -le 1 ] || fail "too many options (use --uninstall, or nothing)"

# With sudo, the files would belong to root in your own folder, or land in
# root's folder.
if [ -n "${SUDO_USER:-}" ] && [ "$(id -u)" = 0 ]; then
    fail "run this without sudo. It writes only to your own folders."
fi
case "${HOME:-}" in
/*) ;;
*) fail "HOME is not set, so there is no folder to install into." ;;
esac
# The specification says to ignore a relative path.
case "${XDG_DATA_HOME:-}" in
/*) data="$XDG_DATA_HOME" ;;
*) data="$HOME/.local/share" ;;
esac
entry="$data/applications/$id.desktop"
icons="$data/icons/hicolor"
link="$HOME/.local/bin/kudelma-app"

# True when the link is one to a Kudelma app, or nothing is there. A real
# file, or a link to something else, is not ours to touch.
link_is_ours() {
    if [ -L "$link" ]; then
        case "$(readlink "$link")" in
        */kudelma-app) return 0 ;;
        *) return 1 ;;
        esac
    fi
    [ ! -e "$link" ]
}

# Desktops keep a list of the icons. A new time on the folder tells them to
# read it again.
refresh_icons() {
    if [ -d "$icons" ]; then touch "$icons"; fi
}

if [ -n "$uninstall" ]; then
    rm -f "$entry"
    for icon in "$icons"/*/apps/"$id.png"; do
        if [ -e "$icon" ]; then rm -f "$icon"; fi
    done
    refresh_icons
    if link_is_ours; then
        rm -f "$link"
    else
        say "Left $link alone: it is not a link to Kudelma."
    fi
    say "Kudelma is no longer in your applications menu."
    say "Your patches and settings are still there. To remove the app, delete the folder you unpacked."
    exit 0
fi

# The folder this script is in.
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
app="$here/kudelma-app"
[ -f "$app" ] || fail "kudelma-app is not beside this script. Unpack the whole download, and run install.sh from its folder."
# A menu entry is one line of text, and the format allows no "=" in the
# name of a program. It writes a percent sign as "%%", but GLib, which
# many desktops use, looks for the program before it reads that as one
# sign, does not find it, and hides the entry.
case "$app" in
*[[:cntrl:]]* | *=* | *%*) fail "the path of this folder has a character that a menu entry cannot hold (=, % or a control character): $here. Rename the folder, then try again." ;;
esac
[ -x "$app" ] || chmod +x "$app"

# The Desktop Entry format reads a value twice. As text, "\\" is one
# backslash. Then, in Exec only, the quotes hold one word, where ", `, $
# and \ need a backslash before them.
as_text() { sed 's/\\/\\\\/g'; }
try_exec=$(printf '%s\n' "$app" | as_text)
exec_line=$(printf '%s\n' "$app" | sed -e 's/["`$\\]/\\&/g' -e 's/.*/"&"/' | as_text)

mkdir -p "$data/applications" "$HOME/.local/bin"
# Written beside the real one and moved into place, so a desktop never
# reads half of it. A shell loop, because the path may hold characters that
# mean something to sed.
new="$data/applications/.$id.$$"
trap 'rm -f "$new"' EXIT
while IFS= read -r line; do
    case "$line" in
    TryExec=*) printf 'TryExec=%s\n' "$try_exec" ;;
    Exec=*) printf 'Exec=%s\n' "$exec_line" ;;
    *) printf '%s\n' "$line" ;;
    esac
done < "$here/desktop/$id.desktop" > "$new"
mv -f "$new" "$entry"

for icon in "$here"/desktop/icons/*.png; do
    size=$(basename "$icon" .png)
    mkdir -p "$icons/$size/apps"
    cp "$icon" "$icons/$size/apps/$id.png"
done
refresh_icons

if link_is_ours; then
    rm -f "$link"
    ln -s "$app" "$link"
    linked=yes
else
    linked=""
    say "Left $link alone: it is not a link to Kudelma."
fi

say "Kudelma is in your applications menu. If you do not see it, log out and in again."
if [ -n "$linked" ]; then
    case ":${PATH:-}:" in
    *":$HOME/.local/bin:"*) say "In a terminal, start it with: kudelma-app" ;;
    *) say "In a terminal, start it with: ~/.local/bin/kudelma-app" ;;
    esac
fi
say "Keep this folder: the app stays in it. To take Kudelma out of the menu, run: ./install.sh --uninstall"
