#!/usr/bin/env python3
"""Rewrite string-named modules, ports, and parameters to typed keys (ADR-0080).

Usage:
    python3 scripts/typed-refs/typed_refs.py            # dry run: count what would change, list what cannot
    python3 scripts/typed-refs/typed_refs.py --apply    # rewrite the files
    python3 scripts/typed-refs/typed_refs.py --apply crates/kudelma-modules/tests/svf.rs   # some files only

It is safe to run again: a call that is already typed does not match, so a
second run changes nothing. A branch that merges main runs it again to type
the calls that main brought.

What it rewrites, in Rust files under `crates/`:
- `c.add_module("core.osc.oscillator")` -> `c.add_module(&kudelma_modules::osc::OSCILLATOR)`, and
  the same for `add_module_with_id(id, "…")`, `new_module("…")`, and
  `add_module(SINE.id)`.
- `c.connect_named(a, "out", b, "in")` -> `c.connect_ports(a, output!(A, "out"), b, input!(B, "in"))`.
- `c.set_param_named(m, "cutoff", v)` -> `c.set(m, param!(M, "cutoff"), v)`.
- `c.output_ref(m, "out")` / `c.input_ref(m, "in")` -> `c.output(m, output!(…))` / `c.input(m, input!(…))`.
- The test harness: `.param("cutoff", v)`, `.input("in", s)`, `.output("low")`, and the rest,
  on a `Harness::new(&X)` chain or a value made from one.
- `D.param_index("x").unwrap()` (and `input_`, `output_`, `data_`, `display_index`,
  with `.unwrap()` or `.expect(…)`) -> `param_index!(D, "x")`.

To name the module behind `m` in `set_param_named(m, …)`, it follows `m` back to
where it was made in the same function: `let m = c.add_module("…")`, a
`Harness::new(&X)`, or a call to a function in the same file that makes one.
What it cannot follow it lists, and `hints.json` beside this script names the
module for it. A hint that matches nothing is an error, so a hint never goes
stale without notice.

Exit status: 0 when every call was typed, 1 when some are left or a hint is
stale. The report gives the count left by crate.
"""

from __future__ import annotations

import argparse
import subprocess
import collections
import pathlib
import re
import sys
import json

ROOT = pathlib.Path(__file__).resolve().parents[2]
HINTS = pathlib.Path(__file__).with_name("hints.json")
MODULES_SRC = ROOT / "crates/kudelma-modules/src"

IDENT = re.compile(r"[A-Za-z_][A-Za-z_0-9]*")
KEY_TYPES = {"input": "InputKey", "output": "OutputKey", "param": "ParamKey", "data": "DataKey", "display": "DisplayKey"}


# ---------------------------------------------------------------- lexing


def mask(text: str) -> str:
    """`text` with the inside of comments, strings, and chars replaced by spaces.

    Offsets stay the same, so a match in the mask is a match in `text`.
    String quotes stay, so a string argument still shows where it is.
    """
    out = list(text)
    i, n = 0, len(text)

    def blank(a: int, b: int) -> None:
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            blank(i, j)
            i = j
        elif text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(i, j)
            i = j
        elif c == "r" and re.match(r'r#*"', text[i:]) and not (i and (text[i - 1].isalnum() or text[i - 1] == "_")):
            m = re.match(r'r(#*)"', text[i:])
            hashes = m.group(1)
            start = i + len(m.group(0))
            end = text.find('"' + hashes, start)
            end = n if end < 0 else end
            blank(start, end)
            i = end + 1 + len(hashes)
        elif c == "b" and text.startswith('b"', i) and not (i and (text[i - 1].isalnum() or text[i - 1] == "_")):
            i += 1
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            blank(i + 1, j)
            i = j + 1
        elif c == "'":
            m = re.match(r"'(\\(x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'])'", text[i:])
            if m:
                blank(i + 1, i + len(m.group(0)) - 1)
                i += len(m.group(0))
            else:
                i += 1  # a lifetime
        else:
            i += 1
    return "".join(out)


OPEN = {"(": ")", "[": "]", "{": "}"}
CLOSE = {v: k for k, v in OPEN.items()}


def match_forward(m: str, i: int) -> int:
    """Index of the bracket that closes the one at `i`."""
    stack = []
    for j in range(i, len(m)):
        c = m[j]
        if c in OPEN:
            stack.append(OPEN[c])
        elif c in CLOSE:
            if not stack or stack.pop() != c:
                return -1
            if not stack:
                return j
    return -1


def match_backward(m: str, i: int) -> int:
    """Index of the bracket that opens the one that closes at `i`."""
    stack = []
    for j in range(i, -1, -1):
        c = m[j]
        if c in CLOSE:
            stack.append(CLOSE[c])
        elif c in OPEN:
            if not stack or stack.pop() != c:
                return -1
            if not stack:
                return j
    return -1


def split_args(m: str, open_: int, close: int) -> list[tuple[int, int]]:
    """Top-level argument spans between the brackets at `open_` and `close`."""
    spans, depth, start = [], 0, open_ + 1
    for j in range(open_ + 1, close):
        c = m[j]
        if c in OPEN:
            depth += 1
        elif c in CLOSE:
            depth -= 1
        elif c == "," and depth == 0:
            spans.append((start, j))
            start = j + 1
    if m[start:close].strip():
        spans.append((start, close))
    return [strip_span(m, a, b) for a, b in spans]


def strip_span(m: str, a: int, b: int) -> tuple[int, int]:
    while a < b and m[a].isspace():
        a += 1
    while b > a and m[b - 1].isspace():
        b -= 1
    return a, b


def receiver_start(m: str, dot: int) -> int:
    """Start of the method chain that ends at the `.` at `dot`."""
    i = dot - 1
    while True:
        while i >= 0 and m[i].isspace():
            i -= 1
        if i < 0:
            return 0
        c = m[i]
        if c in ")]":
            o = match_backward(m, i)
            if o < 0:
                return i + 1
            i = o - 1
            # a call or index: keep going to the name before it
            continue
        if c == "?":
            i -= 1
            continue
        if c.isalnum() or c == "_":
            j = i
            while j >= 0 and (m[j].isalnum() or m[j] == "_"):
                j -= 1
            k = j
            while k >= 0 and m[k].isspace():
                k -= 1
            if k >= 1 and m[k] == ":" and m[k - 1] == ":":
                i = k - 2
                continue
            if k >= 0 and m[k] == ".":
                if k >= 1 and m[k - 1] == ".":  # a range `..x`
                    return j + 1
                i = k - 1
                continue
            if k >= 0 and m[k] == "&":
                return k
            return j + 1
        if c == '"':  # a string literal receiver
            j = m.rfind('"', 0, i)
            return j if j >= 0 else i + 1
        return i + 1


def string_value(text: str, a: int, b: int) -> str | None:
    """The value of the plain string literal that spans exactly `a..b`."""
    s = text[a:b]
    if len(s) >= 2 and s[0] == '"' and s[-1] == '"' and "\\" not in s and '"' not in s[1:-1]:
        return s[1:-1]
    return None


# ---------------------------------------------------------------- the descriptor map


STATIC = re.compile(r"\b(static|const)\s+([A-Z][A-Z_0-9]*)\s*:\s*(?:[\w:]*::)?ModuleDescriptor\s*=\s*")


def id_consts() -> dict[str, str]:
    """`const NAME: &str = "core.…"` in the engine crates, by name."""
    out = {}
    for f in (ROOT / "crates").glob("*/src/**/*.rs"):
        for m in re.finditer(r"\bconst\s+([A-Z][A-Z_0-9]*)\s*:\s*&(?:'static\s+)?str\s*=\s*\"([^\"]+)\"", f.read_text()):
            out[m.group(1)] = m.group(2)
    return out


ID_CONSTS = id_consts()



def static_ids(text: str) -> list[tuple[str, str, int]]:
    """(name, id, offset) of each descriptor static in `text`.

    A descriptor written `ModuleDescriptor { role: …, ..TEMPLATE }` takes the
    ID of its template, a `const` in the same file.
    """
    found: dict[str, tuple[str | None, str | None, int, str]] = {}
    for m in STATIC.finditer(text):
        tail = text[m.end() : m.end() + 1500]
        id_ = spread = None
        idm = re.match(r"\s*(?:[\w:]*::)?ModuleDescriptor\s*\{(?:(?!\bstatic\b|\bconst\b).)*?\bid:\s*\"([^\"]+)\"", tail, re.S)
        if not idm:
            idm = re.match(r"\s*[\w:]+!?\s*\(\s*\"([^\"]+)\"", tail, re.S)
        if not idm:
            idm = re.match(r"\s*(?:[\w:]*::)?ModuleDescriptor\s*\{\s*id:\s*(?:[\w:]*::)?([A-Z][A-Z_0-9]*)\s*,", tail)
            if idm and idm.group(1) in ID_CONSTS:
                id_ = ID_CONSTS[idm.group(1)]
                idm = None
        if idm:
            id_ = idm.group(1)
        elif id_ is None:
            sm = re.match(r"\s*(?:[\w:]*::)?ModuleDescriptor\s*\{(?:(?!\bstatic\b|\bconst\b).)*?\.\.([A-Z][A-Z_0-9]*)", tail, re.S)
            spread = sm.group(1) if sm else None
        found[m.group(2)] = (id_, spread, m.start(), m.group(1))
    # a macro that makes a static: `mirror_module!(/// doc
    # LINEAR, "test.linear", …)`
    for m in re.finditer(r"(?<![\w:])(?!(?:input|output|param|data|display)(?:_index)?!)\w+!\(\s*(?:///[^\n]*\n\s*)*([A-Z][A-Z_0-9]*)\s*,\s*\"([^\"]+)\"", text):
        found.setdefault(m.group(1), (m.group(2), None, m.start(), "static"))
    out = []
    for name, (id_, spread, offset, kind) in found.items():
        if id_ is None and spread in found:
            id_ = found[spread][0]
        if id_ is not None and kind == "static":
            out.append((name, id_, offset))
    return out


def common_fakes() -> dict[tuple[str, str], list[tuple[list[str], str]]]:
    """Test descriptors in a crate's shared test modules, such as
    `tests/common`: (crate, ID) -> [(module path, NAME)]."""
    out = collections.defaultdict(list)
    for f in (ROOT / "crates").glob("*/tests/*/**/*.rs"):
        rel = f.relative_to(ROOT / "crates")
        crate = rel.parts[0]
        mods = list(rel.parts[2:-1])
        if rel.name != "mod.rs":
            mods.append(rel.stem)
        for name, id_, _ in static_ids(f.read_text()):
            out[(crate, id_)].append((mods, name))
    return out


COMMON_FAKES = common_fakes()


def built_in_map() -> dict[str, str]:
    """Module ID -> path inside `kudelma_modules`, from its `ALL` lists."""
    statics: dict[str, list[tuple[pathlib.Path, str]]] = collections.defaultdict(list)
    for f in MODULES_SRC.rglob("*.rs"):
        for name, id_, _ in static_ids(f.read_text()):
            statics[name].append((f, id_))
    paths: dict[str, str] = {}
    # The module sets in lib.rs, each a `MODULES` list in its own file, and
    # the test modules' `ALL`.
    lib = (MODULES_SRC / "lib.rs").read_text()
    sets = re.search(r"pub static MODULE_SETS: &\[&\[&ModuleDescriptor\]\] = &\[(.*?)\];", lib, re.S)
    if sets is None:
        sys.exit("typed_refs: cannot find MODULE_SETS in kudelma-modules/src/lib.rs")
    lists = []
    for fam in re.findall(r"(\w+)::MODULES", sets.group(1)):
        f = MODULES_SRC / f"{fam}.rs"
        f = f if f.exists() else MODULES_SRC / fam / "mod.rs"
        lists.append((f, f"{fam}::", r"static MODULES: &\[&(?:kudelma_core::)?ModuleDescriptor\] = &\[(.*?)\];"))
    lists.append((MODULES_SRC / "test_modules.rs", "test_modules::", r"pub static ALL: &\[&ModuleDescriptor\] = &\[(.*?)\];"))
    for f, prefix, pattern in lists:
        text = f.read_text()
        m = re.search(pattern, text, re.S)
        if m is None:
            sys.exit(f"typed_refs: cannot find the module list in {f}")
        for entry in re.findall(r"&([\w:]+)", m.group(1)):
            path = entry.removeprefix("crate::")
            # An entry such as `&sample::READER` in the test modules' list
            # names a real module through the file's `use crate::{…}`.
            used = re.search(r"use crate::\{([^}]*)\};|use crate::(\w+);", text)
            imported = re.findall(r"\w+", (used.group(1) or used.group(2))) if used else []
            if entry == path and path.split("::")[0] not in imported:
                path = prefix + path
            segments = path.split("::")
            name = segments[-1]
            found = statics.get(name, [])
            if len(found) > 1:
                want = "/".join(segments[:-1])
                found = [x for x in found if want in str(x[0].relative_to(MODULES_SRC))] or found
            ids = {id_ for _, id_ in found}
            if len(ids) != 1:
                sys.exit(f"typed_refs: cannot find the ID of `{entry}` ({found})")
            paths[ids.pop()] = path
    return paths


# ---------------------------------------------------------------- one file


class Unresolved(Exception):
    pass


def crate_of(path: pathlib.Path) -> str:
    return path.relative_to(ROOT).parts[1]


def is_src(path: pathlib.Path) -> bool:
    return path.relative_to(ROOT).parts[2] == "src"


class File:
    def __init__(self, path: pathlib.Path, text: str, builtins: dict[str, str], hints: "Hints", helpers=None):
        self.path = path
        self.rel = str(path.relative_to(ROOT))
        self.text = text
        self.m = mask(self.text)
        self.builtins = builtins
        self.hints = hints
        self.crate = crate_of(path)
        self.fns = self._fns()
        self.helpers = {} if helpers is None else helpers.get(crate_of(path), {})
        self.local = {id_: name for name, id_, _ in static_ids(self.text)}
        if self.crate == "kudelma-core" and is_src(path):
            self.macro = "crate::"
        else:
            self.macro = "kudelma_core::"

    # -- structure

    def _fns(self) -> list[tuple[str, int, int]]:
        out = []
        self.params: dict[int, list[tuple[str, str, int, int]]] = {}
        for fm in re.finditer(r"\bfn\s+([A-Za-z_]\w*)", self.m):
            po = self.m.find("(", fm.end())
            pc = match_forward(self.m, po) if po >= 0 else -1
            j = fm.end()
            # the body is the first `{` outside brackets
            depth = 0
            while j < len(self.m):
                c = self.m[j]
                if c in "([<":
                    depth += 1
                elif c in ")]>" and not (c == ">" and self.m[j - 1] == "-"):
                    depth -= 1
                elif c == ";" and depth <= 0:
                    j = -1
                    break
                elif c == "{" and depth <= 0:
                    break
                j += 1
            if j < 0 or j >= len(self.m):
                continue
            end = match_forward(self.m, j)
            if end > 0:
                out.append((fm.group(1), j, end))
                if 0 <= po < j and pc > 0:
                    self.params[j] = [self._param(a, b) for a, b in split_args(self.m, po, pc)]
        return out

    def _param(self, a: int, b: int) -> tuple[str, str, int, int]:
        """(name, type, type start, type end) of the parameter at `a..b`."""
        colon = self.m.find(":", a, b)
        if colon < 0:  # self
            return (self.m[a:b].strip(), "", b, b)
        name = re.sub(r"^\s*mut\s+", "", self.m[a:colon]).strip()
        ta, tb = strip_span(self.m, colon + 1, b)
        return (name, self.text[ta:tb], ta, tb)

    def param_type(self, offset: int, name: str) -> str | None:
        """The type of parameter `name` of the function around `offset`."""
        for fname, a, b in sorted(self.fns, key=lambda f: f[2] - f[1]):
            if a <= offset <= b:
                for pname, ptype, _, _ in self.params.get(a, []):
                    if pname == name:
                        return ptype
        return None

    def key_arg(self, a: int, b: int, macro: str, module: tuple[int, int] | None, want: str) -> str:
        """The typed form of a name argument at `a..b`: a macro for a literal,
        or the argument as it is when it is already a key of that kind."""
        v = string_value(self.text, a, b)
        if v is not None:
            if module is None:
                raise Unresolved("no module for the name")
            path = self.descriptor_of(*module, want)
            return f'{self.macro}{macro}!({path}, "{v}")'
        t = self.text[a:b].strip()
        ptype = self.param_type(a, t) if IDENT.fullmatch(t) else None
        if ptype and ptype.endswith(KEY_TYPES[macro]):
            return t
        raise Unresolved(f"the {macro} name `{t}` is not a literal or a key")

    def fn_at(self, offset: int) -> tuple[str, int, int]:
        best = ("", 0, len(self.m))
        for name, a, b in self.fns:
            if a <= offset <= b and b - a < best[2] - best[1]:
                best = (name, a, b)
        return best

    def path_of_id(self, id_: str) -> str:
        id_ = id_.split("@")[0]
        if id_ in self.local:
            return self.local[id_]
        shared = COMMON_FAKES.get((self.crate, id_), [])
        if len(shared) == 1 and not is_src(self.path):
            mods, name = shared[0]
            glob = r"use\s+(?:crate::|super::)?" + r"::".join(mods) + r"::\*"
            return name if re.search(glob, self.text) else "::".join(mods + [name])
        if id_ in self.builtins:
            p = self.builtins[id_]
            if self.crate == "kudelma-modules" and is_src(self.path):
                return "crate::" + p
            return "kudelma_modules::" + p
        raise Unresolved(f"no descriptor for `{id_}`")

    # -- what module an expression is

    def descriptor_of(self, a: int, b: int, want: str, depth: int = 0) -> str:
        try:
            return self._descriptor_of(a, b, want, depth)
        except Unresolved:
            # A file whose harnesses all test one module type: a harness or
            # render the trail loses, such as a helper's parameter, is it.
            # Never in a helper other files call: a `pub fn`, or the shared
            # test helpers in a `common` folder.
            _, fa0, _ = self.fn_at(a)
            line = self.m[self.m.rfind("\n", 0, fa0) + 1 : fa0]
            shared = "/common/" in self.rel or re.search(r"\bpub\b", line) is not None
            if want == "harness" and depth == 0 and not shared:
                kinds = set(re.findall(r"Harness::new\(\s*&\s*([\w:]+)\s*\)", self.m))
                if len(kinds) == 1:
                    return kinds.pop()
                # A function whose harnesses all test one module type, and
                # that makes no harness from a variable.
                _, fa, fb = self.fn_at(a)
                body = self.m[fa:fb]
                kinds = set(re.findall(r"Harness::new\(\s*&\s*([\w:]+)\s*\)", body))
                if len(kinds) == 1 and not re.search(r"Harness::new\(\s*[^&\s]", body):
                    return kinds.pop()
            raise

    def _descriptor_of(self, a: int, b: int, want: str, depth: int = 0) -> str:
        """Path of the descriptor behind the expression at `a..b`.

        `want` is "module" for a module ID and "harness" for a harness or a
        render; the trail must pass a `Harness::new` for "harness".
        """
        if depth > 6:
            raise Unresolved("too deep")
        expr_m = self.m[a:b]
        expr_t = self.text[a:b]
        fn_name, fa, fb = self.fn_at(a)
        hint = self.hints.lookup(self.rel, fn_name, " ".join(expr_t.split()))
        if hint is not None:
            return self.path_of_id(hint) if "." in hint else hint
        # a block or a function body: its value is its tail expression
        sa, sb = strip_span(self.m, a, b)
        if sa < sb and self.m[sa] == "{" and match_forward(self.m, sa) == sb - 1:
            tail = self._tail(sa, sb - 1)
            if tail is None:
                raise Unresolved("a block with no tail expression")
            return self.descriptor_of(*tail, want, depth + 1)
        # An `if` or a `match` can give another module in each branch:
        # never guess which.
        if re.match(r"\s*(?:if|match)\b", expr_m):
            raise Unresolved(f"`{' '.join(expr_t.split())[:40]}…` can give more than one module")
        found: set[str] = set()
        if want == "harness":
            for hm in re.finditer(r"Harness::new\(\s*&\s*([\w:]+)\s*\)", expr_m):
                found.add(hm.group(1))
        else:
            for cm in re.finditer(r"\.(?:add_module|new_module)\(", expr_m):
                o = a + cm.end() - 1
                c = match_forward(self.m, o)
                args = split_args(self.m, o, c)
                if len(args) >= 1:
                    found.add(self._module_arg(*args[0]))
            for cm in re.finditer(r"\.add_module_with_id\(", expr_m):
                o = a + cm.end() - 1
                c = match_forward(self.m, o)
                args = split_args(self.m, o, c)
                if len(args) == 2:
                    found.add(self._module_arg(*args[1]))
        found.discard(None)
        if len(found) == 1:
            return found.pop()
        if len(found) > 1:
            raise Unresolved(f"`{' '.join(expr_t.split())}` makes more than one module")
        # a fold over a harness: follow the harness it starts from
        fm = re.search(r"\.\s*fold\(\s*([a-z_]\w*)\s*,", expr_m)
        if fm and not re.match(r"\s*&?\s*(?:mut\s+)?" + fm.group(1) + r"\b", expr_m):
            return self.descriptor_of(a + fm.start(1), a + fm.end(1), want, depth + 1)
        # follow the root of the chain
        root = re.match(r"\s*&?\s*(?:mut\s+)?([A-Za-z_]\w*)", expr_m)
        if not root:
            raise Unresolved(f"cannot follow `{' '.join(expr_t.split())}`")
        name = root.group(1)
        after = expr_m[root.end() :].lstrip()
        if after.startswith("("):
            # a helper that takes the module: the module is its argument
            defs = self.helper_defs(name)
            mods = [i for h in defs for i, (role, _) in h.roles.items() if role == "module"]
            if len(defs) == 1 and len(mods) == 1:
                po = a + root.end() + (len(expr_m[root.end() :]) - len(after))
                pc = match_forward(self.m, po)
                args = split_args(self.m, po, pc)
                k = mods[0] - (1 if defs[0].method else 0)
                if 0 <= k < len(args):
                    got = self._module_arg(*args[k])
                    if got:
                        return got
            # a call of a function in this file
            bodies = [(fa2, fb2) for n, fa2, fb2 in self.fns if n == name]
            # a local function that builds its harness from one of its
            # parameters: the module is the argument in that place
            got = set()
            for fa2, fb2 in bodies:
                sig = None
                for sig in re.finditer(r"\bfn\s+" + name + r"\s*(?:<[^>]*>)?\(", self.m[max(0, fa2 - 400) : fb2]):
                    pass
                new = re.search(r"Harness::new\(\s*&?\s*(\w+)\s*\)", self.m[fa2:fb2])
                if not (sig and new):
                    continue
                so = max(0, fa2 - 400) + sig.end() - 1
                params = [self.m[x:y].split(":")[0].strip() for x, y in split_args(self.m, so, match_forward(self.m, so))]
                if new.group(1) not in params or params[:1] == ["&self"]:
                    continue
                po = a + root.end() + (len(expr_m[root.end() :]) - len(after))
                args = split_args(self.m, po, match_forward(self.m, po))
                k = params.index(new.group(1))
                if len(args) == len(params):
                    got.add(self._module_arg(*args[k]))
            got.discard(None)
            if len(got) == 1:
                return got.pop()
            if len(bodies) == 1:
                return self.descriptor_of(bodies[0][0], bodies[0][1] + 1, want, depth + 1)
            raise Unresolved(f"cannot follow the call `{name}(…)`")
        if after.startswith("::") or after.startswith("["):
            raise Unresolved(f"cannot follow `{' '.join(expr_t.split())}`")
        if want == "module" and (name == "transport" or ".transport_module()" in expr_m):
            # a patch has exactly one Transport
            return self.path_of_id("core.clock.transport")
        if name in ("self",):
            raise Unresolved(f"cannot follow `{' '.join(expr_t.split())}`")
        # the latest `let name = …;` before `a` in the same function
        best = None
        for lm in re.finditer(r"\blet\s+(?:mut\s+)?" + re.escape(name) + r"\b\s*(?::[^=;]+)?=(?!=)", self.m[fa:a]):
            best = lm
        if best is None:
            return self.tuple_let(name, fa, a)
        # A variable that is assigned again (`previous = module;`) can hold
        # another module by now: never guess which.
        fe = self.fn_at(a)[2]
        if re.search(r"(?<![\w.&*])" + re.escape(name) + r"\s*=(?![=>])", self.m[fa + best.end() : fe]):
            raise Unresolved(f"`{name}` is assigned again")
        start = fa + best.end()
        end = start
        depth_b = 0
        while end < len(self.m):
            c = self.m[end]
            if c in OPEN:
                depth_b += 1
            elif c in CLOSE:
                depth_b -= 1
            elif c == ";" and depth_b == 0:
                break
            end += 1
        return self.descriptor_of(start, end, want, depth + 1)

    def tuple_let(self, name: str, fa: int, a: int) -> str:
        """The descriptor behind `name` bound by the latest tuple `let` before
        `a` in this function, such as `let (c, id) = one(&fx::DELAY);`: the
        one descriptor the right side names. Fails when it names none or
        more than one, or `name` is assigned again."""
        best = None
        for lm in re.finditer(r"\blet\s+(?:mut\s+)?\(([^()=;]*)\)\s*=(?!=)", self.m[fa:a]):
            names = [n.strip().removeprefix("mut ").strip() for n in lm.group(1).split(",")]
            if name in names:
                best = lm
        if best is None:
            raise Unresolved(f"no `let {name} = …` to follow")
        fe = self.fn_at(a)[2]
        if re.search(r"(?<![\w.&*])" + re.escape(name) + r"\s*=(?![=>])", self.m[fa + best.end() : fe]):
            raise Unresolved(f"`{name}` is assigned again")
        start = fa + best.end()
        end = self.m.find(";", start)
        rhs = self.text[start:end]
        found = set(re.findall(r"&\s*((?:\w+::)*[A-Z][A-Z_0-9]*)\b(?!\s*[.(\[])", rhs))
        names = [n.strip().removeprefix("mut ").strip() for n in best.group(1).split(",")]
        others = [n for n in names if n != name]
        # Only where `name` is the one module the tuple can hold: the others
        # are the controller or engine a helper hands back with it, or the
        # tuple is a literal that makes each of its modules from the one
        # descriptor. `let (math, scale) = key_changes(&MATH)` is neither.
        literal = rhs.lstrip().startswith("(") and rhs.count("add_module(") == len(names)
        if not (literal or all(n in NOT_MODULES for n in others)):
            raise Unresolved(f"the tuple `let` of `{name}` can hold more than one module")
        if len(found) != 1:
            raise Unresolved(f"the tuple `let` of `{name}` names {len(found)} descriptors")
        return found.pop()

    def helper_defs(self, name: str) -> list["Helper"]:
        """The helpers a call of `name` here can mean: this file's own, if it
        has one, else the crate's."""
        defs = self.helpers.get(name, [])
        if any(n == name for n, _, _ in self.fns):
            defs = [h for h in defs if h.file.rel == self.rel]
        return defs

    def helper_type_edits(self, h: "Helper") -> list[tuple[int, int, str]]:
        return h.type_edits()

    def _tail(self, open_: int, close: int) -> tuple[int, int] | None:
        """The tail expression of the block between `open_` and `close`."""
        depth, last = 0, open_
        for j in range(open_ + 1, close):
            c = self.m[j]
            if c in OPEN:
                depth += 1
            elif c in CLOSE:
                depth -= 1
                if depth == 0 and c == "}":
                    # a statement block such as `if … { }` with no `;`
                    nxt = self.m[j + 1 : close].lstrip()
                    if nxt and not nxt.startswith((".", "?", ")")):
                        last = j
            elif c == ";" and depth == 0:
                last = j
        a, b = strip_span(self.m, last + 1, close)
        return (a, b) if a < b else None

    def _module_arg(self, a: int, b: int) -> str | None:
        """The descriptor an `add_module` argument names, if it names one."""
        v = string_value(self.text, a, b)
        if v is not None:
            return self.path_of_id(v)
        t = self.text[a:b].strip()
        mm = re.fullmatch(r"&\s*((?:\w+::)*[A-Z][A-Z_0-9]*)", t)
        if mm:
            return mm.group(1)
        mm = re.fullmatch(r"([\w:]*[A-Z][A-Z_0-9]*)\.id", t)
        if mm:
            return mm.group(1)
        if re.fullmatch(r"[a-z_]\w*", t):
            return self.let_static(t, a)
        return None

    def let_static(self, name: str, before: int) -> str | None:
        """The static a `let name = &PATH;` binds, when that is the last `let
        name` before `before` in the same function and `name` is not assigned
        again after it. Anything else is not followed."""
        try:
            _, fa, fe = self.fn_at(before)
        except Exception:
            return None
        last = None
        for lm in re.finditer(r"\blet\s+(?:mut\s+)?" + re.escape(name) + r"\b", self.m[fa:before]):
            last = lm
        if last is None:
            return None
        sm = re.match(r"\blet\s+" + re.escape(name) + r"\s*=\s*&\s*([\w:]*[A-Z][A-Z_0-9]*)\s*;", self.m[fa + last.start() :])
        if not sm:
            return None
        if re.search(r"(?<![\w.&*])" + re.escape(name) + r"\s*=(?![=>])", self.m[fa + last.start() + sm.end() : fe]):
            return None
        return sm.group(1)

    # -- the rewrites, as (start, end, new text)

    def edits(self, report: "Report") -> list[tuple[int, int, str]]:
        out: list[tuple[int, int, str]] = []
        mac = self.macro

        def call_sites(name: str):
            for cm in re.finditer(r"\.\s*" + name + r"\(", self.m):
                if self.hints.skipped(self.rel, self.fn_at(cm.start())[0]):
                    continue
                o = cm.end() - 1
                c = match_forward(self.m, o)
                if c < 0:
                    continue
                yield cm, o, c, split_args(self.m, o, c)

        def attempt(kind: str, offset: int, fn):
            try:
                edit = fn()
            except Unresolved as e:
                report.unresolved(self, kind, offset, str(e))
                return
            if edit:
                out.append(edit)
                report.typed(self, kind)

        # add_module("id"), new_module("id"), add_module(X.id)
        for name in ("add_module", "new_module"):
            for cm, o, c, args in call_sites(name):
                if len(args) != 1 and not (name == "add_module" and len(args) == 2):
                    continue
                aa, ab = args[0]
                t = self.text[aa:ab].strip()
                if len(args) == 2:  # the app's add_module(descriptor, placement)
                    continue
                vm = re.fullmatch(r"([a-z_]\w*)\.id", t)
                if vm:
                    # a descriptor held in a variable: pass the descriptor
                    out.append((aa, ab, vm.group(1)))
                    report.typed(self, name)
                    continue
                if string_value(self.text, aa, ab) is None and not re.fullmatch(r"[\w:]*[A-Z][A-Z_0-9]*\.id", t):
                    continue
                attempt(name, cm.start(), lambda aa=aa, ab=ab: (aa, ab, "&" + self._module_arg(aa, ab)))
        for cm, o, c, args in call_sites("add_module_with_id"):
            if len(args) != 2:
                continue
            aa, ab = args[1]
            t = self.text[aa:ab].strip()
            # a descriptor held in a variable or field: pass the descriptor
            vm = re.fullmatch(r"([a-z_][\w.]*)\.id", t) or re.fullmatch(r"&\s*([a-z_][\w.]*descriptor)\.kind\(\)", t)
            if vm:
                out.append((aa, ab, vm.group(1)))
                report.typed(self, "add_module_with_id")
                continue
            if string_value(self.text, aa, ab) is None and not re.fullmatch(r"[\w:]*[A-Z][A-Z_0-9]*\.id", t):
                continue
            attempt("add_module_with_id", cm.start(), lambda aa=aa, ab=ab: (aa, ab, "&" + self._module_arg(aa, ab)))

        # the controller's calls by name, to their typed twins
        for name, (new_name, arity, names) in TYPED_TWINS.items():
            for cm, o, c, args in call_sites(name):
                if len(args) != arity:
                    continue

                def twin(args=args, cm=cm, c=c, new_name=new_name, names=names):
                    parts = [self.text[slice(*s)] for s in args]
                    for pos, macro, module in names:
                        parts[pos] = self.key_arg(*args[pos], macro, args[module], "module")
                    return (cm.start(), c + 1, f".{new_name}({', '.join(parts)})")

                attempt(name, cm.start(), twin)

        # the harness
        harness = {
            "param": (0, "param"),
            "param_clamped": (0, "param"),
            "param_at": (1, "param"),
            "param_at_clamped": (1, "param"),
            "input": (0, "input"),
            "bundle_input": (0, "input"),
            "stereo_bundle_input": (0, "input"),
            "stereo_input": (0, "input"),
            "data": (0, "data"),
            "check_extreme_recovery_on": (0, "input"),
            "check_extreme_stays_bounded_on": (0, "input"),
            "output": (0, "output"),
            "voice_output": (0, "output"),
        }
        for name, (pos, macro) in harness.items():
            for cm, o, c, args in call_sites(name):
                if len(args) <= pos:
                    continue
                v = string_value(self.text, *args[pos])
                if v is None:
                    continue
                dot = cm.start()
                ra = receiver_start(self.m, dot)

                def harn(args=args, pos=pos, v=v, ra=ra, dot=dot, macro=macro):
                    pd = self.descriptor_of(ra, dot, "harness")
                    a, b = args[pos]
                    return (a, b, f'{mac}{macro}!({pd}, "{v}")')

                attempt("harness." + name, cm.start(), harn)

        # helpers: their own parameter types, and their callers' names
        for name, h in [
            (name, group[0])
            for name in self.helpers
            for group in (
                [h for h in self.helper_defs(name) if not h.method],
                [h for h in self.helper_defs(name) if h.method],
            )
            if len(group) == 1
        ]:
            if h.file.rel == self.rel:
                for prob in h.problems:
                    report.unresolved(self, "helper " + name, h.body, prob)
                # the types from this pass's text, not the index's
                live = [Helper(self, n, a, b) for n, a, b in self.fns if n == name]
                live = [x for x in live if x.method == h.method]
                for e in (live[0].type_edits() if len(live) == 1 else []):
                    out.append(e)
                    report.typed(self, "helper")
            if not h.roles:
                continue
            pattern = r"\.\s*" + name + r"\(" if h.method else r"(?<![\w.])(?:[\w]+::)*" + name + r"\("
            for cm in re.finditer(pattern, self.m):
                if re.search(r"\bfn\s+$", self.m[max(0, cm.start() - 4) : cm.start()]):
                    continue
                if self.hints.skipped(self.rel, self.fn_at(cm.start())[0]):
                    continue
                o = cm.end() - 1
                c = match_forward(self.m, o)
                if c < 0:
                    continue
                args = split_args(self.m, o, c)
                shift = 1 if h.method else 0
                for i, (role, pairing) in h.roles.items():
                    k = i - shift
                    if not 0 <= k < len(args):
                        continue
                    aa, ab = args[k]
                    v = string_value(self.text, aa, ab)
                    t = self.text[aa:ab].strip()
                    if v is None and not re.fullmatch(r"[\w:]*[A-Z][A-Z_0-9]*\.id", t):
                        continue

                    def caller(aa=aa, ab=ab, role=role, pairing=pairing, args=args, shift=shift):
                        if role == "module":
                            return (aa, ab, "&" + self._module_arg(aa, ab))
                        if pairing[0] == "fixed":
                            path = pairing[1]
                        else:
                            j = pairing[1] - shift
                            if not 0 <= j < len(args):
                                raise Unresolved("the module argument is missing")
                            path = self._module_arg(*args[j]) or self.descriptor_of(*args[j], pairing[2])
                        v = string_value(self.text, aa, ab)
                        return (aa, ab, f'{self.macro}{role}!({path}, "{v}")')

                    attempt("helper call " + name, cm.start(), caller)

        # D.param_index("x").unwrap()
        for im in re.finditer(
            r"(?<![\w:.])([\w:]*[A-Z][A-Z_0-9]*|[a-z_]\w*)\s*\.\s*(input|output|param|data|display)_index\(\s*\"[^\"\n]*\"\s*\)\s*\.\s*(unwrap\(\s*\)|expect\()",
            self.m,
        ):
            if self.hints.skipped(self.rel, self.fn_at(im.start())[0]):
                continue
            path = im.group(1)
            if path[0].islower() and "::" not in path:
                path = self.let_static(path, im.start())
                if path is None:
                    continue
            end = im.end()
            if im.group(3).startswith("expect"):
                end = match_forward(self.m, end - 1) + 1
            sm = re.search(r"\"([^\"\n]*)\"", self.text[im.start() : im.end()])
            name = sm.group(1)
            new = f'{mac}{im.group(2)}_index!({path}, "{name}")'
            out.append((im.start(), end, new))
            report.typed(self, f"{im.group(2)}_index")

        # A module ID literal anywhere else: `"core.osc.oscillator"` -> `OSCILLATOR.id`,
        # the same `&'static str`, now named through the descriptor.
        if can_name_modules(self.path):
            for lm in ID_LITERAL.finditer(self.text):
                a, b = lm.span()
                if self.m[a] != '"' or self.m[a + 1 : b - 1].strip():
                    continue  # inside a comment or a longer string
                if re.search(r"\bid:\s*$", self.m[max(0, a - 20) : a]):
                    continue  # a descriptor's own ID
                if self.hints.skipped(self.rel, self.fn_at(a)[0]):
                    continue
                if (
                    re.match(r"\s*(=>|\|)", self.m[b:])
                    or re.search(r"\|\s*$", self.m[max(0, a - 10) : a])
                    or in_match_pattern(self.m, b)
                    or in_matches_pattern(self.m, a)
                ):
                    report.unresolved(self, "id literal", a, "a pattern cannot name a static")
                    continue
                attempt("id literal", a, lambda a=a, b=b, v=lm.group(1): (a, b, self.path_of_id(v) + ".id"))

        # ALL.iter().find(|d| d.id == SINE.id).expect("..") -> &SINE
        for fm in re.finditer(
            r"(?<![\w:])(?:kudelma_modules::)?ALL\s*\.\s*iter\(\s*\)\s*\.\s*find\(\s*\|(\w+)\|\s*\1\.id\s*==\s*"
            r"([\w:]*[A-Z][A-Z_0-9]*)\.id\s*\)\s*\.\s*(unwrap\(\s*\)|expect\(|unwrap_or_else\()",
            self.m,
        ):
            end = fm.end()
            if not fm.group(3).startswith("unwrap()"):
                end = match_forward(self.m, end - 1) + 1
            out.append((fm.start(), end, "&" + fm.group(2)))
            report.typed(self, "ALL.find")

        # `for kind in [SINE.id, SAW.id] { … add_module(kind) … }` and
        # `[SINE.id, SAW.id].map(|kind| … add_module(kind) …)`: a list of IDs
        # that only makes modules becomes a list of descriptors.
        for lm in re.finditer(r"\bfor\s+(\(?)\s*([a-z_]\w*)\b[^{;]*?\s+in\s+\[|\[(?=[^\[\]]*\]\s*\.\s*map\(\s*\|\s*\(?\s*[a-z_])", self.m):
            o = lm.end() - 1 if lm.group(0).endswith("[") else lm.start()
            c = match_forward(self.m, o)
            if c < 0:
                continue
            elems = split_args(self.m, o, c)
            if lm.group(2):
                tupled, var = bool(lm.group(1)), lm.group(2)
                bo = self.m.find("{", c)
            else:
                mm = re.match(r"\s*\.\s*map\(\s*\|\s*(\(?)\s*([a-z_]\w*)", self.m[c + 1 :])
                if not mm:
                    continue
                tupled, var = bool(mm.group(1)), mm.group(2)
                bo = self.m.find("(", c + 1)
            if bo < 0 or not elems:
                continue
            be = match_forward(self.m, bo)
            heads = []
            for ea, eb in elems:
                if tupled:
                    if self.m[ea:eb].strip()[:1] != "(":
                        break
                    to = self.m.index("(", ea)
                    sub = split_args(self.m, to, match_forward(self.m, to))
                    if not sub:
                        break
                    ea, eb = sub[0]
                im = re.fullmatch(r"\s*([\w:]*[A-Z][A-Z_0-9]*)\.id\s*", self.m[ea:eb])
                if not im:
                    break
                heads.append((ea, eb, im.group(1)))
            if len(heads) != len(elems):
                continue
            body = self.m[bo:be]
            maker = r"(?:add_module|new_module|Harness::new)\(\s*" + var + r"\s*\)|add_module_with_id\([^,()]*,\s*" + var + r"\s*\)"
            helper_use = False
            for cm in re.finditer(r"(?<![\w.])(\w+)\(", body):
                defs = self.helper_defs(cm.group(1))
                if len(defs) != 1:
                    continue
                co = bo + cm.end() - 1
                cargs = split_args(self.m, co, match_forward(self.m, co))
                for k, (xa, xb) in enumerate(cargs):
                    role = defs[0].roles.get(k + (1 if defs[0].method else 0))
                    if self.m[xa:xb].strip() == var and role and role[0] == "module":
                        helper_use = True
            if not (re.search(maker, body) or helper_use):
                continue
            for ea, eb, path in heads:
                out.append((ea, eb, "&" + path))
            for um in re.finditer(
                r"(?<![\w.])" + var + r"(?=\s*\.\s*(?:rsplit|split|starts_with|ends_with|contains|strip_prefix|to_string|to_owned)\b)",
                body,
            ):
                out.append((bo + um.start(), bo + um.end(), var + ".id"))
            for um in re.finditer(r"(?<![\w.])" + var + r"\s*(==|!=)\s*", body):
                out.append((bo + um.start(), bo + um.start() + len(var), var + ".id"))
            for um in re.finditer(r"(==|!=)\s*\*?" + var + r"\b(?!\s*\.)", body):
                vs = bo + um.end() - len(var)
                out.append((bo + um.start(), bo + um.end(), um.group(1) + " " + var + ".id"))
            report.typed(self, "id list")

        # registry.get(SINE.id).unwrap() -> &SINE
        for gm in re.finditer(r"\.\s*get\(\s*([\w:]*[A-Z][A-Z_0-9]*)\.id\s*\)\s*\.\s*(unwrap\(\s*\)|expect\()", self.m):
            ra = receiver_start(self.m, gm.start())
            if "registry" not in self.m[ra : gm.start()]:
                continue
            end = gm.end()
            if gm.group(2).startswith("expect"):
                end = match_forward(self.m, end - 1) + 1
            out.append((ra, end, "&" + gm.group(1)))
            report.typed(self, "registry.get")
        return out


# ---------------------------------------------------------------- helpers


def in_matches_pattern(m, at):
    """Whether `at` sits in the pattern of a `matches!(value, pattern)`."""
    for mm in re.finditer(r"\bmatches!\(", m[max(0, at - 2000) : at]):
        o = max(0, at - 2000) + mm.end() - 1
        c = match_forward(m, o)
        if c < at:
            continue
        args = split_args(m, o, c)
        if len(args) >= 2 and args[1][0] <= at:
            return True
    return False


def in_match_pattern(m, at):
    """Whether the text at `at` sits in a match arm's pattern.

    Scans forward through the rest of the enclosing groups. A `=>` reached
    before the expression ends means the literal is part of a pattern, which
    cannot name a static.
    """
    depth = 0
    i = at
    while i < len(m):
        c = m[i]
        if c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif c in "{;":
            return False
        elif c == "=":
            return m[i + 1 : i + 2] == ">"
        elif c == "," and depth < 0:
            return False
        i += 1
    return False


# A controller call by name -> (its typed twin, argument count, [(argument
# position, key macro, position of the module the name belongs to)]).
TYPED_TWINS = {
    "connect_named": ("connect_ports", 4, [(1, "output", 0), (3, "input", 2)]),
    "set_param_named": ("set", 3, [(1, "param", 0)]),
    "output_ref": ("output", 2, [(1, "output", 0)]),
    "input_ref": ("input", 2, [(1, "input", 0)]),
    "add_assignment_named": ("assign", 5, [(1, "output", 0), (3, "param", 2)]),
    "map_midi_named": ("map_midi_param", 3, [(2, "param", 1)]),
    "map_midi_named_with": ("map_midi_param_with", 4, [(2, "param", 1)]),
    "param_index": ("param", 2, [(1, "param", 0)]),
}

# The calls that take a module, port, or parameter: (method, argument
# position) -> (role, position of the module the name belongs to).
NAMED_ARGS = {
    ("add_module", 0): ("module", None),
    ("new_module", 0): ("module", None),
    ("add_module_with_id", 1): ("module", None),
    ("connect_named", 1): ("output", 0),
    ("connect_named", 3): ("input", 2),
    ("connect_ports", 1): ("output", 0),
    ("connect_ports", 3): ("input", 2),
    ("set_param_named", 1): ("param", 0),
}
for _name, (_twin, _arity, _names) in TYPED_TWINS.items():
    for _pos, _macro, _module in _names:
        NAMED_ARGS[(_name, _pos)] = (_macro, _module)
        NAMED_ARGS[(_twin, _pos)] = (_macro, _module)
# Harness methods: (method, argument position) -> role. The module is the receiver.
HARNESS_ARGS = {
    ("param", 0): "param",
    ("param_clamped", 0): "param",
    ("param_at", 1): "param",
    ("param_at_clamped", 1): "param",
    ("input", 0): "input",
    ("bundle_input", 0): "input",
    ("stereo_bundle_input", 0): "input",
    ("stereo_input", 0): "input",
    ("data", 0): "data",
    ("check_extreme_recovery_on", 0): "input",
    ("check_extreme_stays_bounded_on", 0): "input",
    ("output", 0): "output",
    ("voice_output", 0): "output",
}


class Helper:
    """A function that takes a module, port, or parameter by name and hands
    it on: its parameters, and what each named one is."""

    def __init__(self, f: "File", name: str, body: int, end: int):
        self.file = f
        self.name = name
        self.body = body
        self.end = end
        self.params = f.params.get(body, [])
        self.method = bool(self.params) and self.params[0][0].lstrip("&").replace("mut ", "").strip() == "self"
        # parameter index -> (role, pairing): pairing is ("param", j, want) for
        # a module given by the caller as argument j, or ("fixed", path).
        self.roles: dict[int, tuple[str, tuple]] = {}
        self.problems: list[str] = []
        self._analyse()

    def _analyse(self) -> None:
        f, m = self.file, self.file.m
        names = {p[0]: i for i, p in enumerate(self.params)}
        for i, (pname, ptype, _, _) in enumerate(self.params):
            stringly = re.fullmatch(r"&\s*(?:'\w+\s+)?str", ptype.strip()) is not None
            keyed = ptype.strip().endswith(tuple(KEY_TYPES.values())) or ptype.strip().endswith("ModuleDescriptor")
            if not (stringly or keyed):
                continue
            uses = [u.start() for u in re.finditer(r"(?<![\w.])" + re.escape(pname) + r"\b", m[self.body : self.end])]
            found = []
            for cm in re.finditer(r"\.\s*(\w+)\(", m[self.body : self.end]):
                meth = cm.group(1)
                o = self.body + cm.end() - 1
                c = match_forward(m, o)
                if c < 0:
                    continue
                args = split_args(m, o, c)
                for k, (aa, ab) in enumerate(args):
                    if m[aa:ab].strip() != pname:
                        continue
                    if (meth, k) in NAMED_ARGS and not (meth == "set" and len(args) != 3):
                        role, mod = NAMED_ARGS[(meth, k)]
                        found.append((aa, role, None if mod is None else args[mod], "module"))
                    elif (meth, k) in HARNESS_ARGS:
                        ra = receiver_start(m, self.body + cm.start())
                        found.append((aa, HARNESS_ARGS[(meth, k)], (ra, self.body + cm.start()), "harness"))
            if not found:
                continue
            roles = {r for _, r, _, _ in found}
            if len(roles) != 1 or len(found) != len(uses):
                if stringly:
                    self.problems.append(f"`{pname}` is used other than as one kind of name")
                continue
            role = roles.pop()
            pairing: tuple = ()
            if role != "module":
                pairs = set()
                for _, _, (ma, mb), want in found:
                    mt = m[ma:mb].strip().lstrip("&").strip()
                    made = None
                    if re.fullmatch(r"[a-z_]\w*", mt):
                        # `let id = c.add_module(kind)`, where `kind` is a parameter
                        for lm in re.finditer(
                            r"\blet\s+" + re.escape(mt) + r"\s*=\s*[\w.]*\.add_module\(\s*&?\s*(\w+)\s*\)",
                            m[self.body : ma],
                        ):
                            made = lm.group(1)
                    if mt in names:
                        pairs.add(("param", names[mt], want))
                    elif made in names:
                        pairs.add(("param", names[made], "module"))
                    else:
                        try:
                            pairs.add(("fixed", f.descriptor_of(ma, mb, want)))
                        except Unresolved as e:
                            pairs.add(("unresolved", str(e)))
                if len(pairs) != 1:
                    if stringly:  # a key already names its module
                        self.problems.append(f"`{pname}` names a port of more than one module")
                    continue
                pairing = pairs.pop()
                if pairing[0] == "unresolved":
                    if stringly:  # a key already names its module
                        self.problems.append(f"`{pname}`: {pairing[1]}")
                    continue
            self.roles[i] = (role, pairing)

    def type_edits(self) -> list[tuple[int, int, str]]:
        out = []
        for i, (role, _) in self.roles.items():
            _, ptype, ta, tb = self.params[i]
            if not re.fullmatch(r"&\s*(?:'\w+\s+)?str", ptype.strip()):
                continue
            mac = self.file.macro
            new = f"&'static {mac}ModuleDescriptor" if role == "module" else f"{mac}{KEY_TYPES[role]}"
            out.append((ta, tb, new))
        return out


ID_LITERAL = re.compile(r'"(core\.[a-z0-9_-]+\.[a-z0-9_-]+)"')
# Crates that may name kudelma-modules' statics: in all their code, or in their
# tests only (a dev-dependency). kudelma-core cannot: kudelma-modules depends on it.
MODULES_DEP = {"kudelma-app", "kudelma-cli", "kudelma-modules"}
MODULES_DEV_DEP = {"kudelma-host-desktop", "kudelma-patch"}


def can_name_modules(path: pathlib.Path) -> bool:
    crate = crate_of(path)
    return crate in MODULES_DEP or (crate in MODULES_DEV_DEP and is_test_code(path))


def is_test_code(path: pathlib.Path) -> bool:
    """True for test and bench code, where a helper may be retyped. A
    function that takes a name in library code is an edge, or needs a person."""
    rel = path.relative_to(ROOT).parts
    return (
        rel[2] in ("tests", "benches")
        or "tests" in rel[3:-1]
        or re.search(r"(^|_)tests?\.rs$", rel[-1]) is not None
        or rel[-1].startswith("tests_")
    )


def helper_index(files: list[pathlib.Path], builtins: dict[str, str], hints: "Hints") -> dict[str, list[Helper]]:
    """Every helper in `crates/`, by crate and name: `{crate: {name: [Helper]}}`."""
    index: dict[str, dict[str, list[Helper]]] = collections.defaultdict(lambda: collections.defaultdict(list))
    for path in files:
        text = path.read_text()
        if not re.search(r":\s*&(?:'\w+\s+)?str\b|Key\b|ModuleDescriptor", text):
            continue
        f = File(path, text, builtins, hints, helpers={})
        api = {meth for meth, _ in NAMED_ARGS} | {meth for meth, _ in HARNESS_ARGS}
        if not is_test_code(path):
            continue
        for name, a, b in f.fns:
            if name in api:  # the API itself, not a helper
                continue
            # A constructor: a call `Type::new(…)` is matched by its name
            # alone, so every other type's `new` would look like it.
            if name == "new":
                continue
            h = Helper(f, name, a, b)
            if h.roles or h.problems:
                index[f.crate][name].append(h)
    return index


# ---------------------------------------------------------------- hints and report


# Names a tuple `let` gives to what a test helper hands back with a module:
# never a module themselves.
NOT_MODULES = {"_", "c", "controller", "parts", "engine", "harness", "registry", "app", "session", "graph", "hierarchy"}


class Hints:
    def __init__(self, path: pathlib.Path):
        data = json.loads(path.read_text()) if path.exists() else {}
        self.binds = data.get("bind", [])
        self.skips = data.get("skip", [])
        self.used_bind = [0] * len(self.binds)
        self.used_skip = [0] * len(self.skips)

    def lookup(self, file: str, fn: str, expr: str) -> str | None:
        for i, h in enumerate(self.binds):
            if h["file"] == file and h.get("fn", fn) == fn and h["expr"] == expr:
                self.used_bind[i] += 1
                return h.get("path") or h["id"]
        return None

    def skipped(self, file: str, fn: str) -> bool:
        for i, h in enumerate(self.skips):
            if h["file"] == file and h.get("fn", fn) == fn:
                self.used_skip[i] += 1
                return True
        return False

    def stale(self, files: set[str]) -> list[str]:
        out = []
        for h, n in zip(self.binds, self.used_bind):
            if n == 0 and h["file"] in files:
                out.append(f"bind {h}")
        for h, n in zip(self.skips, self.used_skip):
            if n == 0 and h["file"] in files:
                out.append(f"skip {h}")
        return out


class Report:
    def __init__(self):
        self.done = collections.Counter()
        self.left: list[tuple[str, str, int, str, str]] = []

    def typed(self, f: File, kind: str) -> None:
        self.done[(f.crate, kind)] += 1

    def unresolved(self, f: File, kind: str, offset: int, why: str) -> None:
        line = f.text.count("\n", 0, offset) + 1
        fn = f.fn_at(offset)[0]
        self.left.append((f.crate, f"{f.rel}:{line}", fn, kind, why))


def apply(text: str, edits: list[tuple[int, int, str]]) -> tuple[str, int]:
    """`text` with the edits that do not overlap an earlier one; the count applied."""
    taken: list[tuple[int, int]] = []
    chosen = []
    for a, b, new in sorted(edits, key=lambda e: (e[0], -e[1])):
        if any(a < y and x < b for x, y in taken):
            continue
        if text[a:b] == new:
            continue
        taken.append((a, b))
        chosen.append((a, b, new))
    for a, b, new in sorted(chosen, reverse=True):
        text = text[:a] + new + text[b:]
    return text, len(chosen)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--apply", action="store_true", help="write the files")
    ap.add_argument("--list", action="store_true", help="list every call left, not only the counts")
    ap.add_argument("files", nargs="*", type=pathlib.Path)
    args = ap.parse_args()
    builtins = built_in_map()
    files = [p.resolve() for p in args.files] or sorted((ROOT / "crates").rglob("*.rs"))
    files = [p for p in files if "/target/" not in str(p)]
    hints = Hints(HINTS)
    every = [p for p in sorted((ROOT / "crates").rglob("*.rs")) if "/target/" not in str(p)]
    helpers = helper_index(every, builtins, hints)
    final = Report()
    sys.path.insert(0, str(pathlib.Path(__file__).parent))
    import shorten  # noqa: PLC0415

    fams = shorten.families(ROOT)
    long_files = collections.Counter()
    for path in files:
        orig = text = path.read_text()
        # Rewrite until nothing changes: an edit inside another's span waits
        # for the next pass. The last pass's report is what is left.
        for _ in range(8):
            report = Report()
            edits = File(path, text, builtins, hints, helpers).edits(report)
            text, n = apply(text, edits)
            if n == 0:
                break
        final.left.extend(report.left)
        text, clashed = shorten.shorten(path, text, crate_of(path), is_src(path), fams)
        if clashed:
            long_files[crate_of(path)] += 1
            if args.list:
                print(f"  long form in {path.relative_to(ROOT)}: {', '.join(sorted(clashed))} clash")
        if text != orig:
            final.done[(crate_of(path), "files changed")] += 1
            if args.apply:
                path.write_text(text)
    # counts of what is left, by crate
    by_crate = collections.Counter(c for c, *_ in final.left)
    changed = collections.Counter({c: n for (c, k), n in final.done.items() if k == "files changed"})
    print("files changed by crate:", dict(changed))
    print(f"left: {len(final.left)}", dict(by_crate))
    print("files kept in the long form for a name clash:", dict(long_files))
    if args.apply and any(final.done.values()):
        subprocess.run(["cargo", "fmt", "--all"], cwd=ROOT, check=True)
    if args.list:
        for crate, where, fn, kind, why in final.left:
            print(f"  {where} [{fn}] {kind}: {why}")
    stale = hints.stale({str(p.relative_to(ROOT)) for p in files})
    for s in stale:
        print("stale hint:", s)
    return 1 if final.left or stale else 0


if __name__ == "__main__":
    sys.exit(main())
