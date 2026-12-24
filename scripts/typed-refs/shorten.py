"""The short form of the rewritten code (ADR-0080).

`kudelma_core::output!(kudelma_modules::osc::SINE, "out")` becomes
`output!(osc::SINE, "out")`, with one `use kudelma_core::{…}` for the key macros
the file uses and one `use kudelma_modules::{…}` for the module families it
names. A family keeps its prefix, so `level::SCALE` and `pitch::SCALE` stay
apart.

A file where a name would clash with an item or import already there keeps
the full path for that name, and the report counts it. Code inside an inline
`mod … { … }` or a `macro_rules!` body keeps the full path, since the imports
are added only at the top of the file. Running the pass again changes
nothing.
"""

from __future__ import annotations

import pathlib
import re

MACROS = [
    f"{kind}{suffix}" for kind in ("input", "output", "param", "data", "display") for suffix in ("", "_index")
]


def families(root: pathlib.Path) -> list[str]:
    """The public module families of kudelma-modules, from its lib.rs."""
    lib = (root / "crates/kudelma-modules/src/lib.rs").read_text()
    return re.findall(r"^pub mod (\w+);", lib, re.M)


def _blocks(m: str, pattern: str) -> list[tuple[int, int]]:
    """The spans of every block whose head matches `pattern`, braces included."""
    from typed_refs import match_forward  # noqa: PLC0415

    spans = []
    for bm in re.finditer(pattern, m):
        o = m.find("{", bm.end() - 1)
        if o < 0:
            continue
        c = match_forward(m, o)
        if c > 0:
            spans.append((bm.start(), c + 1))
    return spans


def _statements(m: str) -> list[tuple[int, int, str]]:
    """Every top-level `use` statement: (start, end after `;`, its path root)."""
    out = []
    for um in re.finditer(r"^(?:pub(?:\([\w ]+\))?\s+)?use\s+([\w]+)::", m, re.M):
        end = m.find(";", um.end())
        if end < 0:
            continue
        out.append((um.start(), end + 1, um.group(1)))
    return out


def _imports(m: str, stmt: tuple[int, int, str]) -> set[str]:
    """The names a use statement brings into scope, last segments only."""
    body = m[stmt[0] : stmt[1]]
    body = re.sub(r"\s+", " ", body)
    names = set(re.findall(r"\bas\s+(\w+)", body))
    for item in re.split(r"[{},;]", body):
        item = item.strip()
        if not item or "*" in item or " as " in f" {item} ":
            continue
        last = item.split("::")[-1].strip()
        if re.fullmatch(r"\w+", last) and last not in ("self", "super", "crate"):
            names.add(last)
        elif last == "self" and "::" in item:
            names.add(item.split("::")[-2].strip())
    return names


def _merge(text: str, m: str, stmt: tuple[int, int, str] | None, root: str, names: list[str], after: int) -> str:
    """`text` with `names` imported from `root`: merged into `stmt` when there
    is one, else as a new line at `after`."""
    if not names:
        return text
    if stmt is not None:
        a, b, _ = stmt
        body = text[a:b]
        brace = re.match(r"((?:pub(?:\([\w ]+\))?\s+)?use\s+" + re.escape(root) + r"::)\{", body)
        if brace:
            k = a + brace.end()
            return text[:k] + ", ".join(names) + ", " + text[k:]
        single = re.match(r"((?:pub(?:\([\w ]+\))?\s+)?use\s+" + re.escape(root) + r"::)(.*);$", body, re.S)
        if single and not single.group(2).strip().startswith("{"):
            new = f"{single.group(1)}{{{single.group(2).strip()}, {', '.join(names)}}};"
            return text[:a] + new + text[b:]
    line = f"use {root}::{{{', '.join(names)}}};\n"
    return text[:after] + line + text[after:]


def shorten(path: pathlib.Path, text: str, crate: str, src: bool, fams: list[str]) -> tuple[str, set[str]]:
    """The short form of `text`, and the names kept long because of a clash."""
    from typed_refs import mask  # noqa: PLC0415

    m = mask(text)
    skip = _blocks(m, r"\bmod\s+\w+\s*\{") + _blocks(m, r"\bmacro_rules!\s*\w+\s*\{")

    def skipped(i: int) -> bool:
        return any(a <= i < b for a, b in skip)

    in_core = crate == "kudelma-core" and src
    macro_root = "crate" if in_core else "kudelma_core"
    fam_root = "crate" if crate == "kudelma-modules" and src else "kudelma_modules"
    stmts = [s for s in _statements(m) if not skipped(s[0])]
    imported: dict[str, set[str]] = {}
    for s in stmts:
        imported.setdefault(s[2], set()).update(_imports(m, s))
    others = set()
    for s in stmts:
        if s[2] not in (macro_root, fam_root):
            others |= _imports(m, s)
    # items that hold a name in the type or macro namespace
    items = set(re.findall(r"\b(?:mod|struct|enum|type|trait|union)\s+(\w+)", m))
    local_macros = set(re.findall(r"\bmacro_rules!\s*(\w+)", m))

    def in_use(i: int) -> bool:
        k = max(m.rfind(";", 0, i), m.rfind("}", 0, i), m.rfind("{", 0, i))
        return bool(re.match(r"\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([\w ]+\))?\s+)?use\b", m[k + 1 : i]))

    clashed: set[str] = set()
    edits: list[tuple[int, int, str]] = []
    want_macros: list[str] = []
    want_fams: list[str] = []

    prefix = re.escape(macro_root) + r"::"
    for mm in re.finditer(r"(?<![\w:$])" + prefix + r"(" + "|".join(MACROS) + r")!", m):
        if skipped(mm.start()) or in_use(mm.start()):
            continue
        name = mm.group(1)
        ok = name in imported.get(macro_root, set()) or (name not in others and name not in local_macros)
        if not ok:
            clashed.add(name)
            continue
        edits.append((mm.start(), mm.start() + len(macro_root) + 2, ""))
        if name not in imported.get(macro_root, set()) and name not in want_macros:
            want_macros.append(name)

    fam_re = r"(?<![\w:$])" + re.escape(fam_root) + r"::(" + "|".join(fams) + r")::(?=(?:\w+::)*[A-Z][A-Z0-9_]*\b)"
    for fm in re.finditer(fam_re, m):
        if skipped(fm.start()) or in_use(fm.start()):
            continue
        fam = fm.group(1)
        ok = fam in imported.get(fam_root, set()) or (fam not in others and fam not in items)
        if not ok:
            clashed.add(fam)
            continue
        edits.append((fm.start(), fm.start() + len(fam_root) + 2, ""))
        if fam not in imported.get(fam_root, set()) and fam not in want_fams:
            want_fams.append(fam)

    if not edits:
        return text, clashed
    for a, b, new in sorted(edits, reverse=True):
        text = text[:a] + new + text[b:]
    # imports: merge into the first top-level `use root::…`, else a new line
    # after the last top-level use (or the file's opening docs)
    for root, names in ((macro_root, sorted(want_macros)), (fam_root, sorted(want_fams))):
        if not names:
            continue
        m = mask(text)
        skip = _blocks(m, r"\bmod\s+\w+\s*\{") + _blocks(m, r"\bmacro_rules!\s*\w+\s*\{")
        stmts = [s for s in _statements(m) if not any(a <= s[0] < b for a, b in skip)]
        prefix = r"(?:pub(?:\([\w ]+\))?\s+)?use\s+" + re.escape(root) + r"::"
        own = next((s for s in stmts if re.match(prefix + r"\{", m[s[0] : s[1]])), None) or next(
            (s for s in stmts if re.fullmatch(prefix + r"\w+\s*;", m[s[0] : s[1]].strip())), None
        )
        if stmts:
            after = stmts[-1][1] + 1
        else:
            head = re.match(r"(?:[ \t]*(?://!.*|#!\[[^\n]*\])?\n)*", text)
            after = head.end() if head else 0
        text = _merge(text, m, own, root, names, after)
    return text, clashed
