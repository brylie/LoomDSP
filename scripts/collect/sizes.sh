#!/bin/sh
# Collector: the size of each Rust file under crates/, and of each function
# in it, as JSON for the sizes policy (policy/sizes.rego,
# docs/dev/quality-harness.md). Needs no build: ast-grep parses the files.
#
# Usage: scripts/collect/sizes.sh [FILE...]
# With no files, every Rust file under crates/ that git knows or would add.
#
# Output:
#   {"sizes": {"files": {"crates/a/src/lib.rs": {
#       "lines": 120, "generated": false,
#       "fns": [{"name": "f", "line": 3, "lines": 40, "depth": 2}]}}}}
#
# `depth` is how many indent levels below its `fn` line a function's code
# goes. rustfmt indents each block by four spaces, so it counts nested
# blocks: a cheap stand-in for nested branches. `generated` is true when one
# of the file's first five lines says "Generated" or "@generated".
set -eu

# KUDELMA_HARNESS_ROOT runs it on another folder (scripts/test-collectors.sh).
root=${KUDELMA_HARNESS_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}
cd "$root"
scratch=$(mktemp -d "${TMPDIR:-/tmp}/kudelma-sizes.XXXXXX")
trap 'rm -rf "$scratch"' EXIT HUP INT TERM

if [ "$#" -gt 0 ]; then
    for file in "$@"; do
        file=${file#"$root"/}
        case "$file" in
        crates/*.rs) [ -f "$file" ] && printf '%s\n' "$file" ;;
        esac
    done
else
    git ls-files --cached --others --exclude-standard -- 'crates/*.rs' | while read -r file; do
        [ -f "$file" ] && printf '%s\n' "$file"
    done
fi > "$scratch/files"

if [ ! -s "$scratch/files" ]; then
    echo '{"sizes": {"files": {}}}'
    exit 0
fi

# Lines, and whether a program wrote the file, in one pass over every file.
# shellcheck disable=SC2046 # one path per word; paths have no spaces
awk '
    FNR == 1 { lines[FILENAME] = 0; generated[FILENAME] = "false" }
    { lines[FILENAME]++ }
    FNR <= 5 && /^\/\/[!\/]?[ \t]*(Generated|@generated)/ { generated[FILENAME] = "true" }
    END { for (f in lines) printf "%s\t%d\t%s\n", f, lines[f], generated[f] }
' $(cat "$scratch/files") > "$scratch/lines.tsv"

# shellcheck disable=SC2046
ast-grep scan --json=stream --inline-rules 'id: fn
language: rust
rule:
  kind: function_item
  has:
    field: name
    pattern: $NAME
' $(cat "$scratch/files") > "$scratch/fns.jsonl" || [ "$?" -eq 1 ]

jq -n --rawfile lines "$scratch/lines.tsv" --slurpfile fns "$scratch/fns.jsonl" '
  ($lines | split("\n") | map(select(. != "") | split("\t")
     | {key: .[0], value: {lines: (.[1] | tonumber), generated: (.[2] == "true"), fns: []}})
   | from_entries) as $files
  | reduce $fns[] as $m ($files;
      .[$m.file].fns += [{
        name: $m.metaVariables.single.NAME.text,
        line: ($m.range.start.line + 1),
        lines: ($m.range.end.line - $m.range.start.line + 1),
        depth: ($m.range.start.column as $c
          | [$m.lines | split("\n") | .[1:][]
             | select(test("^\\s*(//.*)?$") | not)
             | ((match("^ *").length - $c) / 4 | floor)]
          | max // 0)
      }])
  | {sizes: {files: .}}
'
