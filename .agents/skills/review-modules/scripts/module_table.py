#!/usr/bin/env python3
"""Flatten the module help pages into one table, and print views of it.

The module audit skill (.agents/skills/review-modules) reads this report. It
reads `docs/modules/*.md` (the part `kudelma modules --markdown` generates), the
example and library patches, and the patches inside the help pages. It builds
nothing and writes nothing in the repository.

The views are a map of where to read, not findings: a name that looks like
it has two jobs may have one, and only the descriptor and the `process` code
say what a module does.

    python3 .agents/skills/review-modules/scripts/module_table.py
    python3 .agents/skills/review-modules/scripts/module_table.py --tsv /tmp/modules.tsv
    python3 .agents/skills/review-modules/scripts/module_table.py --full
"""

import argparse
import collections
import glob
import os
import re
import subprocess
import sys

MARKER = "<!-- Hand-written"
PAGES = "docs/modules"
PATCH_FOLDERS = ["examples/patches", "crates/kudelma-app/library"]
ROW = re.compile(r"^\| \*\*(.+?)\*\* \(`(.+?)`\) \| (.*?) \| (.*?) \| (.*) \|$")
ROLE_ROW = re.compile(r"^\| (.+?) \(`(.+?)`\) \| (.*) \|$")
RANGE = re.compile(r"^(−∞|[-+]?[\d.]+) to ([-+]?[\d.]+)\s*([^,.\d][^,.]*)?")
KIND = re.compile(r'kind:\s*"([a-z0-9.\-_]+)@\d+"')
NUMBER = re.compile(r"[-+−]?[\d.]+")


def number(text):
    """The first number in a help page cell, or None. Minus infinity is None."""
    if "∞" in text:
        return None
    found = NUMBER.search(text)
    try:
        return float(found.group(0).replace("−", "-")) if found else None
    except ValueError:
        return None


def parse_range(text):
    """What a parameter's Range cell says: its kind, ends, unit, flags, and choices."""
    flags = [f for f in ("whole numbers", "logarithmic", "not saved") if f in text]
    if "Control ranges" in text:
        flags.append("control ranges")
    head = text.split(". Control ranges")[0]
    found = RANGE.match(head)
    if found:
        unit = (found.group(3) or "").strip()
        return {"kind": "number", "lo": number(found.group(1)), "hi": number(found.group(2)),
                "lo_text": found.group(1), "unit": unit, "flags": flags, "choices": []}
    choices = [c.strip() for c in re.split(r",\s*(?:or\s+)?|\s+or\s+", head) if c.strip()]
    return {"kind": "choice", "lo": None, "hi": None, "lo_text": "", "unit": "",
            "flags": flags, "choices": choices}


def read_pages(folder):
    """Every module and role page under `folder`, as plain records."""
    modules, roles = [], []
    for path in sorted(glob.glob(os.path.join(folder, "core.*.md"))):
        text = open(path, encoding="utf-8").read()
        generated, _, notes = text.partition(MARKER)
        ident = os.path.basename(path)[:-3]
        label = generated.split("\n", 1)[0].lstrip("# ").strip()
        if ident.startswith("core.role."):
            role = {"id": ident, "label": label, "rows": [], "fillers": []}
            section = None
            for line in generated.split("\n"):
                if line.startswith("## "):
                    section = line[3:]
                found = ROLE_ROW.match(line)
                if found and section in ("Inputs", "Outputs", "Parameters"):
                    cells = [c.strip() for c in found.group(3).split("|")]
                    need = next((c for c in cells if c in ("Required", "Optional")), "")
                    role["rows"].append((section, found.group(2) + (" (parameter)" if section == "Parameters" else ""), need))
                if section and section.startswith("Modules that fill") and line.startswith("- ["):
                    role["fillers"].append(re.search(r"\((.+?)\.md\)", line).group(1))
            roles.append(role)
            continue
        family = re.search(r"\| Family \| (.*?) \|", generated)
        category = re.search(r"\| Category \| (.*?) \|", generated)
        module = {"id": ident, "label": label, "family": family.group(1) if family else "",
                  "category": category.group(1) if category else "", "inputs": [], "outputs": [],
                  "params": [], "panel": [], "example_kinds": KIND.findall(notes),
                  "has_notes": bool(notes.strip(" ->\n") and "## " in notes)}
        section = None
        for line in generated.split("\n"):
            if line.startswith("## "):
                section = line[3:]
                continue
            found = ROW.match(line)
            if found and section in ("Inputs", "Outputs", "Parameters"):
                row = {"label": found.group(1), "id": found.group(2), "a": found.group(3),
                       "b": found.group(4), "text": found.group(5)}
                if section == "Parameters":
                    row.update(parse_range(row["a"]))
                module[{"Inputs": "inputs", "Outputs": "outputs", "Parameters": "params"}[section]].append(row)
            if section == "Panel" and line.startswith("- "):
                module["panel"].append(line[2:])
        if not (module["inputs"] or module["outputs"] or module["params"]):
            sys.exit(f"{path}: no port or parameter row parsed. The help page format changed; "
                     "fix the patterns in this script before trusting any count.")
        modules.append(module)
    if not modules:
        sys.exit(f"no module pages found under {folder}. Run from the repository root.")
    return modules, roles


def separators(name):
    """Which joining styles an ID uses."""
    styles = [s for s, ch in (("hyphen", "-"), ("underscore", "_")) if ch in name]
    if re.search(r"\d", name):
        styles.append("digit")
    if len(name) <= 2:
        styles.append("one or two letters")
    return styles


def table(head, rows, limit=None):
    """A Markdown table. `limit` cuts it and says how many rows were left out."""
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    shown = rows if limit is None else rows[:limit]
    out += ["| " + " | ".join(str(c).replace("|", "/") for c in row) + " |" for row in shown]
    if limit is not None and len(rows) > limit:
        out.append(f"\n({len(rows) - limit} more rows; `--full` prints them.)")
    return "\n".join(out) if rows else "None."


def short(ident):
    """A module ID without its `core.` prefix."""
    return ident.removeprefix("core.")


FULL = False


def group(items):
    """A sorted, comma-joined list, cut after 8 names unless `--full` was given."""
    names = sorted(set(items))
    if FULL:
        return ", ".join(names)
    return ", ".join(names[:8]) + (f", and {len(names) - 8} more" if len(names) > 8 else "")


def report(modules, roles, args):
    limit = None if args.full else 40
    out = []
    say = out.append
    commit = subprocess.run(["git", "describe", "--always", "--dirty", "--exclude=*"],
                            capture_output=True, text=True).stdout.strip()
    ports = sum(len(m["inputs"]) + len(m["outputs"]) for m in modules)
    params = sum(len(m["params"]) for m in modules)
    say(f"# Module table at {commit or 'an unknown commit'}\n")
    dirty = subprocess.run(["git", "status", "--short", "--", "crates", PAGES, *PATCH_FOLDERS],
                           capture_output=True, text=True).stdout.strip().splitlines()
    if dirty:
        say(f"{len(dirty)} uncommitted changes under the code, help pages, or patches: the table is not this commit's.\n")
    say("The views are a map of where to read, not findings. Take every count in a report from here.\n")
    say("## Counts\n")
    say(f"- {len(modules)} modules and {len(roles)} slot roles ({len(modules) + len(roles)} pages).")
    say(f"- {ports} ports ({sum(len(m['inputs']) for m in modules)} inputs, "
        f"{sum(len(m['outputs']) for m in modules)} outputs) and {params} parameters.")
    names = {r["id"] for m in modules for k in ("inputs", "outputs", "params") for r in m[k]}
    say(f"- {len(names)} distinct port and parameter IDs.")
    say(f"- {sum(1 for m in modules if not m['has_notes'])} module pages with no hand-written notes: "
        f"{group(short(m['id']) for m in modules if not m['has_notes']) or 'none'}.\n")

    say("## Checks run\n")
    if args.kudelma:
        check = subprocess.run([args.kudelma, "modules", "--markdown", PAGES, "--check"],
                               capture_output=True, text=True)
        last = subprocess.run(["git", "log", "-1", "--format=%ct", "--", "crates", "Cargo.lock"],
                              capture_output=True, text=True).stdout.strip()
        stale = last.isdigit() and os.path.getmtime(args.kudelma) < int(last)
        say(f"- Tool: `{args.kudelma}`, " + ("built BEFORE the last commit that changed `crates`: rebuild it "
            "before trusting a check or a render." if stale else "built after the last commit that changed `crates`."))
        say(f"- `kudelma modules --markdown {PAGES} --check`: exit {check.returncode}. "
            f"{(check.stdout + check.stderr).strip().splitlines()[-1] if (check.stdout + check.stderr).strip() else ''}")
        failed = []
        patches = [p for f in PATCH_FOLDERS for p in sorted(glob.glob(os.path.join(f, "*.ron")))]
        for patch in patches:
            if subprocess.run([args.kudelma, "check", patch], capture_output=True).returncode != 0:
                failed.append(patch)
        say(f"- `kudelma check` on {len(patches)} patches: {len(failed)} failed. {group(failed)}\n")
    else:
        say("- Not run: whether the pages match the descriptors, and `kudelma check` on the patches. "
            "No release `kudelma` was found in this worktree's target folder: build it "
            "(`cargo build --release -p kudelma-cli`) or pass `--kudelma PATH`. Until then the table is "
            "what the pages say, which may be older than the code.\n")

    say("## Families and categories\n")
    cats = collections.defaultdict(list)
    for m in modules:
        cats[(m["family"], m["category"])].append(m)
    say(table(["Family", "Category", "Modules", "Inputs", "Outputs", "Parameters", "ID prefixes"],
              [(f, c, len(ms), sum(len(m["inputs"]) for m in ms), sum(len(m["outputs"]) for m in ms),
                sum(len(m["params"]) for m in ms), group(m["id"].split(".")[1] for m in ms))
               for (f, c), ms in sorted(cats.items())]))
    say("")

    say("## ID styles\n")
    say("Module IDs, then port and parameter IDs, by joining style. A style with few members is the odd one.\n")
    styles = collections.defaultdict(set)
    for m in modules:
        for style in separators(m["id"].split(".", 2)[2]):
            styles[("module", style)].add(short(m["id"]))
        for kind in ("inputs", "outputs", "params"):
            for r in m[kind]:
                for style in separators(r["id"]):
                    styles[("port" if kind != "params" else "parameter", style)].add(r["id"])
    say(table(["Of", "Style", "Count", "IDs"], [(of, s, len(v), group(v)) for (of, s), v in sorted(styles.items())]))
    say("")

    say("## One ID, several labels; one label, several IDs\n")
    by_id, by_label = collections.defaultdict(set), collections.defaultdict(set)
    where = collections.defaultdict(set)
    for m in modules:
        for kind in ("inputs", "outputs", "params"):
            for r in m[kind]:
                by_id[r["id"]].add(r["label"])
                by_label[r["label"]].add(r["id"])
                where[r["id"]].add(short(m["id"]))
    say(table(["ID", "Labels", "Modules"], [(i, " / ".join(sorted(l)), group(where[i]))
                                            for i, l in sorted(by_id.items()) if len(l) > 1], limit))
    say("")
    say(table(["Label", "IDs"], [(l, ", ".join(sorted(i))) for l, i in sorted(by_label.items()) if len(i) > 1], limit))
    say("")

    say("## One parameter ID, several meanings\n")
    say("A parameter ID used by two or more modules whose Range cells differ in kind, unit, or curve. "
        "Different ends alone are not listed.\n")
    forms = collections.defaultdict(lambda: collections.defaultdict(set))
    for m in modules:
        for p in m["params"]:
            form = "choice" if p["kind"] == "choice" else " ".join(
                x for x in [p["unit"] or "no unit", "whole" if "whole numbers" in p["flags"] else "",
                            "log" if "logarithmic" in p["flags"] else ""] if x)
            forms[p["id"]][form].add(f"{short(m['id'])} ({p['a'][:40]})")
    say(table(["ID", "Form", "Modules (range)"],
              [(i, form, "; ".join(sorted(ms)[:5]) + (" ..." if len(ms) > 5 else ""))
               for i, fs in sorted(forms.items()) if len(fs) > 1 for form, ms in sorted(fs.items())], limit))
    say("")

    say("## Units\n")
    units = collections.defaultdict(list)
    for m in modules:
        for p in m["params"]:
            if p["kind"] == "number":
                key = p["unit"] or ("no unit, whole" if "whole numbers" in p["flags"] else "no unit")
                units[key].append(f"{short(m['id'])}.{p['id']}")
    say(table(["Unit", "Parameters", "Where"], [(u, len(v), group(v)) for u, v in sorted(units.items())]))
    say("")
    say("Continuous parameters with no unit from 0 to 1, beside those in %: the same idea may be saved two ways.\n")
    share01 = [f"{short(m['id'])}.{p['id']}" for m in modules for p in m["params"]
               if p["kind"] == "number" and not p["unit"] and "whole numbers" not in p["flags"]
               and p["lo"] == 0 and p["hi"] == 1]
    say(f"- 0 to 1: {len(share01)}. {group(share01)}")
    say(f"- %: {len(units.get('%', []))}. {group(units.get('%', []))}\n")

    say("## Choices\n")
    lists = collections.defaultdict(list)
    for m in modules:
        for p in m["params"]:
            if p["kind"] == "choice":
                lists[tuple(p["choices"])].append(f"{short(m['id'])}.{p['id']} (default {p['b']})")
    say("Lists that share half or more of their values with another list, and are not the same list. "
        "Check their order and what a saved value means in each.\n")
    keys = sorted(lists)
    near = []
    for i, a in enumerate(keys):
        for b in keys[i + 1:]:
            common = set(a) & set(b)
            if len(common) >= 2 and len(common) * 2 >= min(len(a), len(b)):
                near.append((", ".join(a)[:70], "; ".join(lists[a]), ", ".join(b)[:70], "; ".join(lists[b])))
    say(table(["List", "Used by", "Other list", "Used by"], near, limit))
    say("")
    say("Two-value whole numbers with no names (drawn as a slider where the inspector has no choice list), "
        "beside Off and On choices:\n")
    unnamed = [f"{short(m['id'])}.{p['id']}" for m in modules for p in m["params"]
               if p["kind"] == "number" and "whole numbers" in p["flags"] and p["lo"] == 0 and p["hi"] == 1]
    say(f"- 0 to 1, whole numbers: {len(unnamed)}. {group(unnamed)}")
    onoff = [u for c, us in lists.items() if set(c) == {"Off", "On"} for u in us]
    say(f"- Off or On: {len(onoff)}. {group(onoff)}\n")
    say("A choice value that is also the label of a port or parameter of the same module:\n")
    clash = []
    for m in modules:
        own = {r["label"].lower() for k in ("inputs", "outputs", "params") for r in m[k]}
        for p in m["params"]:
            for c in p["choices"]:
                if c.lower() in own:
                    clash.append((short(m["id"]), p["id"], c))
    say(table(["Module", "Parameter", "Value that is also a port or parameter label"], clash, limit))
    say("")

    say("## Ranges and defaults\n")
    say("Linear parameters whose default sits in the bottom 2% of the travel without being the bottom, "
        "or whose ends are 1000 times apart or more. A logarithmic curve may suit them.\n")
    odd = []
    for m in modules:
        for p in m["params"]:
            if p["kind"] != "number" or "logarithmic" in p["flags"] or p["lo"] is None or p["hi"] is None:
                continue
            default = number(p["b"])
            span = p["hi"] - p["lo"]
            low = default is not None and span > 0 and p["lo"] < default and (default - p["lo"]) / span < 0.02
            wide = p["lo"] > 0 and p["hi"] / p["lo"] >= 1000
            if low or wide:
                odd.append((short(m["id"]), p["id"], p["a"], p["b"], "default low" if low else "wide"))
    say(table(["Module", "Parameter", "Range", "Default", "Why listed"], odd, limit))
    say("")

    say("## Ports\n")
    say("A port ID used with more than one signal type, by direction:\n")
    kinds = collections.defaultdict(lambda: collections.defaultdict(set))
    for m in modules:
        for d in ("inputs", "outputs"):
            for r in m[d]:
                kinds[(d, r["id"])][r["a"]].add(short(m["id"]))
    say(table(["Direction", "ID", "Signal", "Modules"],
              [(d, i, s, group(ms)) for (d, i), ss in sorted(kinds.items()) if len(ss) > 1
               for s, ms in sorted(ss.items())], limit))
    say("")
    say("Inputs that read something other than 0 when unconnected:\n")
    normals = collections.defaultdict(list)
    for m in modules:
        for r in m["inputs"]:
            if r["b"] != "0":
                normals[(r["id"], r["a"], r["b"])].append(short(m["id"]))
    say(table(["ID", "Signal", "Unconnected", "Modules"], [(i, s, d, group(ms)) for (i, s, d), ms in sorted(normals.items())]))
    say("")
    say("An input with the same ID as a parameter of its module: what does a cable add, and in which unit?\n")
    say(table(["Module", "ID", "Input signal", "Parameter range"],
              [(short(m["id"]), r["id"], r["a"], p["a"][:50]) for m in modules for r in m["inputs"]
               for p in m["params"] if p["id"] == r["id"]], limit))
    say("")
    say("Gate and trigger inputs by ID (does one job have one name?):\n")
    gates = collections.defaultdict(list)
    for m in modules:
        for r in m["inputs"]:
            if r["a"].startswith("gate"):
                gates[r["id"]].append(short(m["id"]))
    say(table(["ID", "Count", "Modules"], [(i, len(ms), group(ms)) for i, ms in sorted(gates.items(), key=lambda kv: -len(kv[1]))]))
    say("")

    say("## Words\n")
    say("Words in labels that appear under 3 or more distinct IDs. A word with two jobs hides here.\n")
    words = collections.defaultdict(lambda: (set(), set()))
    for m in modules:
        for k in ("inputs", "outputs", "params"):
            for r in m[k]:
                for word in re.findall(r"[A-Za-z]+", r["label"].lower()):
                    words[word][0].add(r["id"])
                    words[word][1].add(short(m["id"]))
    say(table(["Word", "IDs", "Modules", "The IDs"],
              [(w, len(i), len(ms), group(i)) for w, (i, ms) in sorted(words.items(), key=lambda kv: -len(kv[1][0]))
               if len(i) >= 3], limit))
    say("")
    say("Labels with a capital letter after the first word (check the case rule in the text spec):\n")
    capitals = sorted({f"{r['label']} ({short(m['id'])})" for m in modules for k in ("inputs", "outputs", "params")
                       for r in m[k] if re.search(r"\s[A-Z][a-z]", r["label"])})
    say((", ".join(capitals[:40]) + (" ..." if len(capitals) > 40 else "")) if capitals else "None.")
    say("")

    say("## Roles\n")
    fills = {m["id"] for r in roles for m in modules if m["id"] in r["fillers"]}
    say(table(["Role", "Required", "Optional", "Filled by"],
              [(short(r["id"]), ", ".join(i for _, i, n in r["rows"] if n == "Required"),
                ", ".join(i for _, i, n in r["rows"] if n == "Optional"), len(r["fillers"])) for r in roles]))
    say(f"\n{len(fills)} modules fill a role.\n")

    say("## Patches\n")
    used = collections.Counter()
    files = collections.defaultdict(set)
    count = 0
    for folder in PATCH_FOLDERS:
        for path in sorted(glob.glob(os.path.join(folder, "*.ron"))):
            count += 1
            for kind in KIND.findall(open(path, encoding="utf-8").read()):
                used[kind] += 1
                files[kind].add(os.path.basename(path))
    in_help = collections.Counter(k for m in modules for k in set(m["example_kinds"]))
    say(f"{count} patch files in {' and '.join(PATCH_FOLDERS)}.\n")
    say(table(["Module", "Uses in patches", "Patch files", "Help pages whose example uses it"],
              [(short(m["id"]), used[m["id"]], len(files[m["id"]]), in_help[m["id"]])
               for m in sorted(modules, key=lambda m: (-used[m["id"]], m["id"]))], limit))
    never = [short(m["id"]) for m in modules if not used[m["id"]]]
    say(f"\nIn no example or library patch: {len(never)}. {', '.join(never)}\n")
    unknown = sorted(k for k in set(used) | set(in_help) if k not in {m["id"] for m in modules})
    say(f"Kinds in a patch or help example with no page: {', '.join(unknown) or 'none'}.")
    return "\n".join(out)


def built_kudelma():
    """The release `kudelma` in this worktree's own target folder, if it is built."""
    found = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], capture_output=True, text=True)
    if found.returncode != 0:
        return None
    target = re.search(r'"target_directory":"(.*?)"', found.stdout)
    path = os.path.join(target.group(1), "release", "kudelma") if target else ""
    return path if os.path.isfile(path) else None


def write_tsv(modules, path):
    """The flat table: one line per module, port, parameter, and panel widget."""
    with open(path, "w", encoding="utf-8") as f:
        f.write("kind\tmodule\tname\tsignal_or_range\tunpatched_polarity_or_default\tdescription\n")
        for m in modules:
            f.write("\t".join(["M", m["id"], m["label"], m["family"], m["category"], ""]) + "\n")
            for tag, key in (("I", "inputs"), ("O", "outputs"), ("P", "params")):
                for r in m[key]:
                    f.write("\t".join([tag, m["id"], f"{r['label']} ({r['id']})", r["a"], r["b"], r["text"]]) + "\n")
            for widget in m["panel"]:
                f.write("\t".join(["W", m["id"], widget, "", "", ""]) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--pages", default=PAGES, help="the folder of help pages (default docs/modules)")
    parser.add_argument("--tsv", help="also write the flat table here, one line per port, parameter, and widget")
    parser.add_argument("--kudelma", help="a `kudelma` binary built at this commit, to check the pages are current and run "
                                       "`kudelma check` on every patch (default: the release build in this worktree's target folder)")
    parser.add_argument("--full", action="store_true", help="print every row of the long tables")
    args = parser.parse_args()
    global FULL
    FULL = args.full
    if args.kudelma is None:
        args.kudelma = built_kudelma()
    modules, roles = read_pages(args.pages)
    if args.tsv:
        write_tsv(modules, args.tsv)
    print(report(modules, roles, args))


if __name__ == "__main__":
    main()
