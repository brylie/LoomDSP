#!/bin/sh
# Exercise the collectors in scripts/collect/ on a small git repository in a
# temporary folder (docs/dev/quality-harness.md). The policies have their own
# tests (policy/*_test.rego, `scripts/harness.sh verify`).
# Usage: scripts/test-collectors.sh
set -eu
# CI sets the base for the real branch; the scratch repository has its own.
unset KUDELMA_HARNESS_BASE

collect=$(cd "$(dirname "$0")/collect" && pwd -P)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/kudelma-collectors.XXXXXX")
trap 'rm -rf "$scratch"' EXIT HUP INT TERM
export KUDELMA_HARNESS_ROOT="$scratch"

put() {
    mkdir -p "$(dirname "$scratch/$1")"
    printf '%b' "$2" > "$scratch/$1"
}

# Runs a collector, and checks a jq expression on its output is true.
expect() {
    name=$1
    shift
    test_expr=$1
    shift
    if ! out=$(sh "$collect/$name.sh" "$@" 2>&1); then
        printf '%s\n' "$out" >&2
        echo "collector $name failed" >&2
        exit 1
    fi
    if ! printf '%s' "$out" | jq -e "$test_expr" > /dev/null; then
        printf '%s\n' "$out" >&2
        echo "expected from $name: $test_expr" >&2
        exit 1
    fi
}

cd "$scratch"
git init -q -b main
git config user.email test@example.com
git config user.name test
put Cargo.toml '[workspace]\nmembers = ["crates/a"]\nresolver = "2"\n[workspace.lints.clippy]\nstyle = "warn"\n'
put crates/a/Cargo.toml '[package]\nname = "a"\nversion = "0.1.0"\nedition = "2024"\n[dependencies]\n[dev-dependencies]\n'
put crates/a/src/lib.rs '//! A.\n\npub fn short() {\n    let _ = 1;\n}\n\npub fn deep(x: u8) {\n    if x > 0 {\n        if x > 1 {\n            let _ = x;\n        }\n    }\n}\n'
put crates/a/src/made.rs '//! Generated data. Do not edit.\npub const X: u8 = 1;\n'
put crates/a/src/quiet.rs '#[expect(dead_code, reason = "kept for (later) use")]\nfn f() {}\n\n#![cfg_attr(\n    test,\n    expect(\n        clippy::a,\n        clippy::b,\n        reason = "a test"\n    )\n)]\n\nmacro_rules! m {\n    () => {\n        #[allow(unused)]\n        fn g() {}\n    };\n}\n'
git add -A
git commit -q -m base
git update-ref refs/remotes/origin/main HEAD

# --- sizes ---
expect sizes '.sizes.files["crates/a/src/lib.rs"].lines == 13'
expect sizes '.sizes.files["crates/a/src/lib.rs"].fns | map(.name) == ["short", "deep"]'
expect sizes '.sizes.files["crates/a/src/lib.rs"].fns[1] | .line == 7 and .lines == 7 and .depth == 3'
expect sizes '.sizes.files["crates/a/src/made.rs"].generated == true'
expect sizes '.sizes.files["crates/a/src/lib.rs"].generated == false'
expect sizes '.sizes.files | keys == ["crates/a/src/lib.rs"]' crates/a/src/lib.rs docs/x.md
expect sizes '.sizes.files == {}' README.md

# --- suppressions ---
expect suppressions '.suppressions.crates.a | length == 3'
expect suppressions '.suppressions.crates.a[0] | .kind == "expect" and .lints == ["dead_code"] and .reason == "kept for (later) use" and .line == 1'
expect suppressions '.suppressions.crates.a[1] | .lints == ["clippy::a", "clippy::b"] and .reason == "a test" and .line == 4'
expect suppressions '.suppressions.crates.a[2] | .kind == "allow" and .lints == ["unused"] and .reason == null'
# A file names its whole crate, so moving a suppression within it changes nothing.
expect suppressions '.suppressions.crates.a | length == 3' crates/a/src/lib.rs
expect suppressions '.suppressions.crates == {}' README.md
# --only reads just the files given, and says so, so the count is skipped.
expect suppressions '.suppressions.scope == "files" and .suppressions.crates == {}' --only crates/a/src/lib.rs
expect suppressions '.suppressions.scope == "files" and (.suppressions.crates.a | length == 3)' --only crates/a/src/quiet.rs
expect suppressions '.suppressions.scope == "crates"'

# --- diff ---
expect diff '.diff.files == []'
put crates/a/src/lib.rs '//! A, changed.\n'
put crates/a/src/new.rs 'pub fn n() {}\npub fn m() {}\n'
expect diff '.diff.files | map(.path) | sort == ["crates/a/src/lib.rs", "crates/a/src/new.rs"]'
expect diff '.diff.files[] | select(.path == "crates/a/src/new.rs") | .added == 2 and .deleted == 0'
expect diff '.diff.files[] | select(.path == "crates/a/src/lib.rs") | .added == 1 and .deleted == 13'
printf '\000\001' > "$scratch/blob.bin"
expect diff '.diff.files[] | select(.path == "blob.bin") | .binary'
rm "$scratch/blob.bin"

# --- crates ---
if command -v cargo > /dev/null 2>&1; then
    expect crates '.crates.a == {"normal": [], "build": [], "dev": []}'
fi

# --- protected ---
expect protected '.protected.lint_changes == []'
put Cargo.toml '[workspace]\nmembers = ["crates/a"]\nresolver = "2"\n[workspace.lints.clippy]\nstyle = "allow"\n'
expect protected '.protected.lint_changes == ["Cargo.toml"]'
put Cargo.toml '[workspace]\nmembers = ["crates/a"]\nresolver = "2"\n\n[workspace.lints.clippy]\nstyle = "warn"\n'
expect protected '.protected.lint_changes == []'
put crates/a/src/lib.rs '#![deny(missing_docs)]\n'
expect protected '.protected.lint_changes == ["crates/a/src/lib.rs"]'
mkdir -p .config/harness
echo '{"suppression_baseline": {"a": 3}}' > .config/harness/suppression-baseline.json
expect protected '.protected.baselines.suppression_baseline == {"old": {}, "new": {"a": 3}}'
git add -A
git commit -q -m baseline
git update-ref refs/remotes/origin/main HEAD
echo '{"suppression_baseline": {"a": 2}}' > .config/harness/suppression-baseline.json
expect protected '.protected.baselines.suppression_baseline == {"old": {"a": 3}, "new": {"a": 2}}'

# --- pr ---
# Each case sets its variables in a subshell: an assignment before a shell
# function can outlive the call.
expect pr '. == {}'
(
    export PR_TITLE='fix(app): a "quoted" $(title)' PR_BASE=claude/x PR_LABELS="$(printf 'docs\nlarge-ok')"
    expect pr '.pr.title == "fix(app): a \"quoted\" $(title)" and .pr.base == "claude/x" and .pr.labels == ["docs", "large-ok"]'
) || exit 1
(
    export PR_TITLE='docs: x'
    expect pr '.pr.base == "main" and .pr.labels == [] and .pr.body == ""'
) || exit 1

echo "collectors: all cases pass"
