#!/bin/sh
# Checks that no merge raises the literal rule's ratchet (docs/design/
# visual-system.md, The literal rule): no count in the list of files still
# allowed size literals goes up, and no file joins it.
#
# The literal test checks each count is exact, but alone it cannot see a
# change that adds a literal and raises its entry together. So this walks
# the first-parent history of BASE..HEAD and compares each commit's list
# with its first parent's. It fails, naming the commit and the file, on an
# entry whose count is higher than the parent's, or that the parent's list
# does not have, when the parent has a list. On an integration branch each
# issue lands as one merge commit (`git merge --no-ff`), so the walk
# compares the branch after each merge with the branch before, and the
# working commits inside an issue's own branch, which are not on the walk,
# may move counts while the issue is built. The commit that first writes
# the list has a parent with no list, so it allows every entry; a commit
# with no list (after #949 deletes it) has nothing to check.
#
# CI checks out the pull request's head with its whole history and passes
# the pull request's base commit, since a one-commit checkout of the merge
# would see only main as the parent and pass every entry.
#
# Exits 0 when no count rose, 1 when one did, and 2 when BASE or HEAD is
# not a commit.
#
# Usage: scripts/check-style-ratchet.sh BASE [HEAD]
set -eu

list=crates/loom-app/src/style/ratchet.txt
base=${1:?usage: check-style-ratchet.sh BASE [HEAD]}
head=${2:-HEAD}

scratch=$(mktemp -d "${TMPDIR:-/tmp}/loom-ratchet.XXXXXX")
trap 'rm -rf "$scratch"' EXIT HUP INT TERM

# Both ends must name commits: an unknown base would walk nothing and pass.
base_commit=$(git rev-parse --verify --quiet "$base^{commit}") || {
    echo "check-style-ratchet: $base is not a commit" >&2
    exit 2
}
head_commit=$(git rev-parse --verify --quiet "$head^{commit}") || {
    echo "check-style-ratchet: $head is not a commit" >&2
    exit 2
}
# Captured, so a failing rev-list stops the script (`set -e` does not see
# a failure inside a `for` list).
commits=$(git rev-list --first-parent "$base_commit..$head_commit" --)

failed=0
checked=0
for commit in $commits; do
    parent=$(git rev-parse --verify --quiet "$commit^1") || continue
    git show "$parent:$list" > "$scratch/parent" 2>/dev/null || continue
    git show "$commit:$list" > "$scratch/commit" 2>/dev/null || continue
    checked=$((checked + 1))
    short=$(git rev-parse --short "$commit")
    # Entries are `<issue> <path> <count>`; comments and blank lines skip.
    if ! awk -v commit="$short" -v parent="$scratch/parent" '
        /^[[:space:]]*(#|$)/ { next }
        FILENAME == parent { before[$2] = $3; next }
        !($2 in before) {
            printf "%s: %s joins the ratchet; a file holds no literal from its first commit\n", commit, $2
            bad = 1
            next
        }
        $3 + 0 > before[$2] + 0 {
            printf "%s: %s rises from %s to %s literals; the ratchet only falls\n", commit, $2, before[$2], $3
            bad = 1
        }
        END { exit bad }
    ' "$scratch/parent" "$scratch/commit"; then
        failed=1
    fi
done

if [ "$failed" -ne 0 ]; then
    echo "The literal ratchet rose. Move the size into the style definition instead (visual-system.md, The literal rule)." >&2
    exit 1
fi
echo "The literal ratchet never rises ($checked first-parent commits compared)."
