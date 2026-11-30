#!/bin/sh
# Exercise check-style-ratchet.sh on a small history in a temporary
# repository: an issue branch merged with --no-ff, with a raise inside the
# branch (skipped, not on the first-parent walk), a merge that lowers a
# count (passes), a merge that raises one (fails), and a merge that adds an
# entry (fails).
set -eu

# Usage: scripts/test-check-style-ratchet.sh [CHECK_SCRIPT]
script=$(cd "$(dirname "${1:-$0}")" && pwd -P)/$(basename "${1:-check-style-ratchet.sh}")
scratch=$(mktemp -d "${TMPDIR:-/tmp}/loom-ratchet-test.XXXXXX")
trap 'rm -rf "$scratch"' EXIT HUP INT TERM

repo=$scratch/repo
list=crates/loom-app/src/style/ratchet.txt
git init -q -b main "$repo"
cd "$repo"
git config user.email test@example.invalid
git config user.name Test
git config commit.gpgsign false

# Writes the list with its lines and commits it.
commit_list() {
    message=$1
    shift
    mkdir -p "$(dirname "$list")"
    printf '# The ratchet.\n## #945\n' > "$list"
    for line in "$@"; do
        printf '%s\n' "$line" >> "$list"
    done
    git add -A
    git commit -q -m "$message"
}

passes() {
    if ! sh "$script" "$base" > /dev/null 2>&1; then
        echo "expected to pass: $1" >&2
        sh "$script" "$base" >&2 || true
        exit 1
    fi
}

# Expects the check from `from` to fail, saying `message`.
fails() {
    if sh "$script" "$2" > "$scratch/out" 2>&1; then
        echo "expected to fail: $1" >&2
        exit 1
    fi
    if ! grep -q "$3" "$scratch/out"; then
        echo "expected \"$3\" for: $1" >&2
        cat "$scratch/out" >&2
        exit 1
    fi
}

echo 'start' > README
git add -A
git commit -q -m "before the list"
base=$(git rev-parse HEAD)

# A base or a head that names no commit fails: it would walk nothing.
fails "an unknown base" "0123456789abcdef0123456789abcdef01234567" "is not a commit"
fails "an unknown ref" "nosuchref" "is not a commit"

# The commit that first writes the list allows every entry.
commit_list "the list" "945 a.rs 3" "948 b.rs 5"
passes "the commit that first writes the list"

# An issue branch raises a count while it is built, then lowers it below
# where it started; merged with --no-ff, the first-parent walk sees only
# the merge, which lowers it.
git checkout -q -b issue
commit_list "work: a literal moves in" "945 a.rs 4" "948 b.rs 5"
commit_list "work: two move out" "945 a.rs 2" "948 b.rs 5"
git checkout -q main
git merge -q --no-ff -m "merge the issue" issue
passes "a raise inside a merged branch is not on the first-parent walk"

# A merge that raises a count fails.
git checkout -q -b raiser
commit_list "raise" "945 a.rs 2" "948 b.rs 6"
git checkout -q main
git merge -q --no-ff -m "merge the raise" raiser
fails "a merge commit that raises a count" "$base" "rises from 5 to 6"
git reset -q --hard HEAD~1

# A merge that adds an entry fails.
git checkout -q -b adder
commit_list "add" "945 a.rs 2" "948 b.rs 5" "945 c.rs 1"
git checkout -q main
git merge -q --no-ff -m "merge the addition" adder
fails "a merge commit that adds an entry" "$base" "c.rs joins the ratchet"
git reset -q --hard HEAD~1

# A parent whose list is empty (comments only) still compares: every
# entry of the next commit joins.
printf '# The ratchet.\n' > "$list"
git add -A
git commit -q -m "empty the list"
empty=$(git rev-parse HEAD)
commit_list "refill" "945 a.rs 2"
fails "an entry after an empty list" "$empty" "a.rs joins the ratchet"
git reset -q --hard HEAD~2

# A commit that removes an entry, or deletes the list, passes.
commit_list "empty a.rs" "948 b.rs 5"
passes "an entry removed"
git rm -q "$list"
git commit -q -m "delete the list"
passes "the list deleted"

echo "The ratchet check passes and fails as it should."
