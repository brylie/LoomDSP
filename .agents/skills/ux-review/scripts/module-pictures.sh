#!/usr/bin/env bash
# Draws the pictures a module look review judges: the module's sheet (every
# state on one picture), a driven window, and the sheet of a sibling to
# compare with. See ../SKILL.md, "Review one module's look", and
# docs/dev/module-view.md. Needs a GPU. Run it from the repository root.
#
# Usage: module-pictures.sh OUT_DIR MODULE_ID [SIBLING_ID]
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 ]]; then
    echo "usage: $0 OUT_DIR MODULE_ID [SIBLING_ID]" >&2
    exit 2
fi
out="$1"
module="$2"
sibling="${3:-}"
mkdir -p "$out"

# The sheet's header names the commit, so a reviewer knows what was drawn.
KUDELMA_SHEET_COMMIT="$(git describe --always --dirty --exclude='*')"
export KUDELMA_SHEET_COMMIT

# The test modules are always registered: a test module can have a shipped
# ID (the Buffer Reader, buffer-reader.md rule 18), and the flag only adds
# modules, so a shipped module draws the same.
extra=(--test-modules)

app() {
    cargo run --quiet --release -p kudelma-app -- "$@"
}

app --module "$module" "${extra[@]}" --module-sheet "$out/$module.png"
app --module "$module" "${extra[@]}" --drive --frames 48000 \
    --screenshot-window "$out/$module-driven.png" --select 1
if [[ -n "$sibling" ]]; then
    app --module "$sibling" "${extra[@]}" --module-sheet "$out/$sibling.png"
fi
echo "Wrote the pictures to $out"
