#!/usr/bin/env python3
"""Check the record of ignored tests against the code, and find a decision.

The record is devlog/testing/ignored-tests.md (CONTRIBUTING.md, section 7.8).

    python3 scripts/ignored_tests.py                check the record against the code
    python3 scripts/ignored_tests.py --log FILE     also: each ignored entry of a log of
                                                    `cargo test` has a record
    python3 scripts/ignored_tests.py --find TEXT    the record of a test, a source file or
                                                    a line of a log of `cargo test`

The check reports:
- an `#[ignore]` or `#[cfg_attr(miri, ignore)]` without a reason;
- an ignored test, or a test ignored without a display, that the record does not list;
- an entry of the record whose test runs by default, or does not exist;
- a heading or item whose number of `ignore` documentation examples differs from the record;
- a group without one of its fields, and a row with a missing or malformed cell.

It reads files only, with the standard library. Exit status 1 when it finds a problem.
"""

import argparse
import re
import sys
from pathlib import Path

RECORD = Path("devlog/testing/ignored-tests.md")
FIELDS = ("Why", "Needs", "Decision", "Revisit")
SECTIONS = {
    "Ignored tests": "ignore",
    "Ignored without a display": "display",
    "Skipped only under Miri": "miri",
    "Ignored documentation examples": "doc",
}
SKIPPED_DIRS = {"target", "node_modules"}
STRING = r'"((?:[^"\\]|\\.)*)"'
ATTRIBUTE = {
    "ignore": re.compile(r"#\[\s*ignore(?:\s*=\s*" + STRING + r")?\s*\]"),
    "miri": re.compile(
        r"#\[\s*cfg_attr\(\s*miri\s*,\s*ignore(?:\s*=\s*" + STRING + r")?\s*,?\s*\)\s*\]"),
}
FUNCTION = re.compile(r"\bfn\s+(\w+)")
TRIAL = re.compile(r'\(\s*"(\w+)"\s*,\s*\w+\s*,?\s*\)')
IGNORED_FLAG = re.compile(r"with_ignored_flag\((.*)\)")
RS_FENCE = re.compile(r"^\s*//([/!])\s?```(?:rust,)?ignore\b")
MD_FENCE = re.compile(r"^\s*```(?:rust,)?ignore\b")
ANY_FENCE = re.compile(r"^\s*(```|~~~)")
INCLUDED = re.compile(r'#!?\[doc\s*=\s*include_str!\("([^"]+\.md)"\)\]')
MODULE = re.compile(r"\bmod\s+(\w+)")
ITEM = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+|async\s+|const\s+(?=fn))*"
    r"(?:(fn|struct|enum|trait|mod|type|const|static|union)\s+(\w+)|macro_rules!\s*(\w+)"
    r"|impl\b(?:<[^>]*>)?\s*(?:[\w:<>, ]+\s+for\s+)?([\w:]+))")
LOG_LINE = re.compile(r"^test (.+?)\s+\.\.\. (ignored|ok|FAILED)(?:, (.*))?$")
DOC_ITEM = re.compile(r"^(\S+\.(?:rs|md)) - (.*?)\s*\(line (\d+)\)(?: - compile(?: fail)?)?$")
COMMAND = re.compile(r"^(?:[A-Z_]+=\S+ )*(?:xvfb-run -a )?cargo test( |$)")
ADDED = re.compile(r"^(#\d+|[0-9a-f]{7,40}|not recorded)(, (#\d+|[0-9a-f]{7,40}))*$")


def source_files(root):
    """The `.rs` files under `root`, without hidden and built folders."""
    for path in sorted(root.rglob("*.rs")):
        parts = path.relative_to(root).parts
        if any(part.startswith(".") or part in SKIPPED_DIRS for part in parts[:-1]):
            continue
        if path.is_file():
            yield path


def line_of(text, offset):
    return text.count("\n", 0, offset) + 1


def attributes(text):
    """(kind, reason, line, test) of each ignore attribute, also when it spans lines."""
    found = []
    for kind, pattern in ATTRIBUTE.items():
        for match in pattern.finditer(text):
            start = text.rfind("\n", 0, match.start()) + 1
            if "//" in text[start:match.start()]:
                continue
            name = FUNCTION.search(text, match.end(), match.end() + 600)
            found.append((kind, match.group(1), line_of(text, match.start()),
                          name.group(1) if name else None))
    return found


def display_trials(text):
    """(kind, reason, line, test) of trials of a harness that are ignored without a display."""
    flag = IGNORED_FLAG.search(text)
    if not flag:
        return []
    return [("display", flag.group(1).strip(), line_of(text, match.start(1)), match.group(1))
            for match in TRIAL.finditer(text)]


def library_file(root, path):
    """Whether rustdoc tests the documentation of the file: a library of a package."""
    folder = path.parent
    while folder != root and not (folder / "Cargo.toml").is_file():
        folder = folder.parent
    inside = path.relative_to(folder).as_posix()
    if not (folder / "src/lib.rs").is_file() or not inside.startswith("src/"):
        return False
    return inside != "src/main.rs" and not inside.startswith("src/bin/")


def item_after(lines, index):
    """The name of the item that the doc comment ending after `lines[index]` documents."""
    for line in lines[index + 1:index + 200]:
        stripped = line.strip()
        if not stripped or stripped.startswith(("//", "#[", "#!")):
            continue
        match = ITEM.match(line)
        if not match:
            return "?"
        _, name, macro, implemented = match.groups()
        if implemented:
            return "impl " + implemented.split("::")[-1]
        return macro or name
    return "?"


def rs_fences(lines):
    """(line, key) of each ignore fence in doc comments: the item it documents, or `module`."""
    fences = []
    for index, line in enumerate(lines):
        match = RS_FENCE.match(line)
        if match:
            key = "module" if match.group(1) == "!" else item_after(lines, index)
            fences.append((index + 1, key))
    return numbered(fences)


def md_fences(lines):
    """(line, key) of each ignore fence of a page: the heading above it."""
    fences, heading, inside = [], "(top)", False
    for index, line in enumerate(lines):
        if MD_FENCE.match(line) and not inside:
            fences.append((index + 1, heading))
        if ANY_FENCE.match(line):
            inside = not inside
        elif not inside and line.startswith("#"):
            heading = line.lstrip("#").strip()
    return numbered(fences)


def numbered(fences):
    """The fences with `#1`, `#2`... after a key that more than one of them has."""
    totals = {}
    for _, key in fences:
        totals[key] = totals.get(key, 0) + 1
    seen, out = {}, []
    for line, key in fences:
        seen[key] = seen.get(key, 0) + 1
        out.append((line, f"{key} #{seen[key]}" if totals[key] > 1 else key))
    return out


def scan(root):
    """What the code holds: tests, documentation examples and the pages included as docs."""
    tests, docs, pages = {}, {}, {}
    for path in source_files(root):
        text = path.read_text(encoding="utf-8", errors="replace")
        relative = path.relative_to(root).as_posix()
        for kind, reason, line, name in attributes(text) + display_trials(text):
            tests[(kind, relative, name)] = (reason, line)
        if library_file(root, path):
            lines = text.split("\n")
            if fences := rs_fences(lines):
                docs[relative] = fences
            pages.update(included_pages(root, path, lines))
    for page in {page for page, _, _ in pages.values()}:
        text = (root / page).read_text(encoding="utf-8", errors="replace")
        if fences := md_fences(text.split("\n")):
            docs[page] = fences
    return tests, docs, pages


def included_pages(root, path, lines):
    """{module: (page, file, line)} of the pages that a file includes as documentation."""
    pages = {}
    for number, line in enumerate(lines):
        match = INCLUDED.search(line)
        if not match:
            continue
        page = (path.parent / match.group(1)).resolve().relative_to(root.resolve())
        module = MODULE.search("\n".join(lines[number + 1:number + 3]))
        name = module.group(1) if module and "#![" not in line else None
        pages[name or page.as_posix()] = (
            page.as_posix(), path.relative_to(root).as_posix(), number + 1)
    return pages


def parse_record(text):
    """The groups of the record, and the problems of its rows."""
    groups, problems, kind, group = [], [], None, None
    for number, line in enumerate(text.split("\n"), start=1):
        if line.startswith("## "):
            kind = SECTIONS.get(line[3:].strip())
            group = new_group(groups, kind, kind) if kind in ("miri", "display") else None
        elif line.startswith("### ") and kind:
            match = re.search(r"`([^`]+)`", line)
            group = new_group(groups, kind, match.group(1) if match else line[4:])
        elif group is not None:
            problem = read_line(group, line)
            if problem:
                problems.append(f"record line {number}: {problem}")
    return groups, problems


def new_group(groups, kind, name):
    group = {"kind": kind, "id": name, "fields": {}, "rows": []}
    groups.append(group)
    return group


def read_line(group, line):
    """Reads a field, the lines that continue it, or a row. Returns a problem of a row."""
    field = re.match(r"- \*\*([^:*]+):\*\*\s*(.*)", line)
    if field:
        group["last"] = field.group(1)
        group["fields"][field.group(1)] = field.group(2).strip()
    elif line.startswith("| `"):
        cells = [cell.strip() for cell in line.strip().strip("|").split(" | ")]
        problem = row_problem(group["kind"], cells)
        if problem:
            return problem
        group["rows"].append([cell.strip().strip("`") for cell in cells])
    elif line.strip() and not line.startswith(("|", "#", "- ")) and group.get("last"):
        name = group["last"]
        group["fields"][name] = (group["fields"][name] + " " + line.strip()).strip()
    return None


def row_problem(kind, cells):
    """What is wrong with the cells of a row, or None."""
    if kind == "doc":
        if len(cells) != 3:
            return "a row of examples needs `source` | `heading or item` | written in"
        if not ADDED.match(cells[2]):
            return f"the cell `{cells[2]}` of `{cells[1].strip('`')}` is not #<number>, " \
                "a commit or `not recorded`"
        return None
    if len(cells) != 4:
        return "a row of tests needs `test` | `source` | `command` | added"
    name, command = cells[0].strip("`"), cells[2].strip("`")
    if not COMMAND.match(command):
        return f"the command of `{name}` is not a `cargo test` command"
    if (kind == "ignore") != ("--ignored" in command.split()):
        return f"the command of `{name}` must use --ignored only for an ignored test"
    if not ADDED.match(cells[3]):
        return f"the cell `{cells[3]}` of `{name}` is not #<number>, a commit or `not recorded`"
    return None


def load(root, record):
    return parse_record((root / record).read_text(encoding="utf-8"))


def check(root, record=RECORD):
    """The problems of the record against the code, as sentences."""
    tests, docs, _ = scan(root)
    groups, problems = load(root, record)
    problems += [p for group in groups for p in group_problems(group)]
    recorded = {(g["kind"], row[1], row[0]) for g in groups if g["kind"] != "doc"
                for row in g["rows"]}
    for (kind, path, name), (reason, line) in sorted(tests.items(), key=str):
        where = f"{path}:{line} `{name}`"
        if not reason:
            problems.append(f"{where}: the {kind} attribute gives no reason")
        if (kind, path, name) not in recorded:
            problems.append(f"{where}: not in the record ({kind})")
    for kind, path, name in sorted(recorded - set(tests)):
        problems.append(stale(root, kind, path, name))
    return problems + doc_problems(groups, docs)


def group_problems(group):
    missing = [field for field in FIELDS if not group["fields"].get(field)]
    if group["kind"] != "ignore" and not group["fields"].get("Run"):
        missing.append("Run")
    if not missing:
        return []
    return [f"group `{group['id']}`: no {', '.join(missing)}"]


def stale(root, kind, path, name):
    file = root / path
    text = file.read_text(encoding="utf-8", errors="replace") if file.is_file() else ""
    if re.search(rf"\bfn\s+{re.escape(name)}\b", text):
        return f"{path} `{name}`: runs by default now; remove it from the record ({kind})"
    return f"{path} `{name}`: no such test; remove it from the record ({kind})"


def doc_problems(groups, docs):
    """Examples that the record misses, lists twice or lists but the code no longer has."""
    owners = {}
    for group in (g for g in groups if g["kind"] == "doc"):
        for path, key, _ in group["rows"]:
            owners.setdefault((path, key), []).append(group["id"])
    found = {}
    for path, fences in docs.items():
        for line, key in fences:
            found[(path, key)] = line
    problems = [f"{path} `{key}`: listed more than once: {', '.join(names)}"
                for (path, key), names in sorted(owners.items()) if len(names) > 1]
    for path, key in sorted(set(found) - set(owners)):
        problems.append(f"{path}:{found[(path, key)]} `{key}`: an ignored documentation "
                        "example that the record does not list")
    for path, key in sorted(set(owners) - set(found)):
        problems.append(f"{path} `{key}`: no ignored documentation example there now; "
                        "update the record")
    return problems


def resolve(text, pages, docs):
    """What a text names: ("doc", path, key), ("path", path) or ("test", name).

    The key of a line of a log is None when no ignored example is at that line now: such a
    line matches no row, so that it cannot stand for every example of its file.
    """
    match = LOG_LINE.match(text.strip())
    item = (match.group(1) if match else text).strip()
    doc = DOC_ITEM.match(item)
    if doc:
        return ("doc",) + doc_place(doc.group(1), doc.group(2), int(doc.group(3)), pages, docs)
    if "/" in item or item.endswith((".rs", ".md")):
        return "path", item
    return "test", item.split("::")[-1]


def doc_place(path, items, line, pages, docs):
    """(path, key) of the fence that rustdoc names by file, items and line."""
    leaf = items.split("::")[-1] if items else ""
    if leaf in pages and pages[leaf][1] == path:
        page, _, at = pages[leaf]
        path, line = page, line - at + 1
    keys = [key for number, key in docs.get(path, []) if number == line]
    return path, keys[0] if keys else None


def find(root, text, record=RECORD):
    """The groups and rows of the record for a test name, a source file or a log line."""
    tests, docs, pages = scan(root)
    target = resolve(text, pages, docs)
    groups, _ = load(root, record)
    out = []
    for group in groups:
        rows = [row for row in group["rows"] if matches(group, row, target)]
        if rows:
            out.append(describe(group, rows, docs, tests))
    return "\n\n".join(out)


def matches(group, row, target):
    if target[0] == "doc":
        return group["kind"] == "doc" and row[0] == target[1] and target[2] == row[1]
    if target[0] == "path":
        return row[0] == target[1] if group["kind"] == "doc" else row[1] == target[1]
    return group["kind"] != "doc" and row[0] == target[1]


def describe(group, rows, docs, tests):
    lines = [f"{group['kind']} group `{group['id']}`"]
    lines += [f"  {name}: {value}" for name, value in group["fields"].items()]
    for row in rows:
        if group["kind"] == "doc":
            numbers = [n for n, key in docs.get(row[0], []) if key == row[1]]
            lines.append(f"  {row[0]}:{numbers[0] if numbers else '?'}, under `{row[1]}`")
            lines.append(f"    written in: {row[2]}")
            lines += [f"    history: {blame(row[0], n)}" for n in numbers]
            continue
        reason, line = tests.get((group["kind"], row[1], row[0]), (None, None))
        lines.append(f"  {row[0]} in {row[1]}" + (f":{line}" if line else ""))
        label = "ignored when" if group["kind"] == "display" else "reason in the code"
        lines.append(f"    {label}: {reason or 'none found'}")
        lines.append(f"    run: {row[2]}")
        lines.append(f"    added: {row[3]}")
        if line:
            lines.append(f"    history: {blame(row[1], line)}")
    return "\n".join(lines)


def blame(path, line):
    return f"git blame -M -C -L {line},{line} -- {path}"


def check_log(root, log_text, record=RECORD):
    """Problems of a log: an ignored entry without a record, or a recorded test that ran."""
    _, docs, pages = scan(root)
    groups, _ = load(root, record)
    names = {row[0] for g in groups if g["kind"] in ("ignore", "display") for row in g["rows"]}
    always = {row[0] for g in groups if g["kind"] == "ignore" for row in g["rows"]}
    places = {(row[0], row[1]) for g in groups if g["kind"] == "doc" for row in g["rows"]}
    problems, counts = [], {"test": 0, "doc": 0}
    for line in log_text.split("\n"):
        match = LOG_LINE.match(line.strip())
        if not match:
            continue
        target = resolve(line, pages, docs)
        kind = "doc" if target[0] == "doc" else "test"
        if match.group(2) != "ignored":
            if kind == "test" and target[1] in always:
                problems.append(f"{target[1]}: ran in this log, but the record says it is ignored")
            continue
        counts[kind] += 1
        known = (target[1], target[2]) in places if kind == "doc" else target[1] in names
        if not known:
            problems.append(f"no record for: {line.strip()}")
    return problems, counts


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--log", type=Path, help="a saved log of `cargo test`")
    parser.add_argument("--find", help="a test name, a source file or a line of a log")
    arguments = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    if arguments.find:
        found = find(root, arguments.find)
        print(found or f"no record for: {arguments.find} (an ignored example or test of the "
              "code as it is now)")
        return 0 if found else 1
    problems = check(root)
    if arguments.log:
        log_problems, counts = check_log(root, arguments.log.read_text(errors="replace"))
        problems += log_problems
        print(f"log: {counts['test']} ignored tests, {counts['doc']} ignored documentation"
              " examples")
    for problem in problems:
        print(problem)
    if not problems:
        print("the record of ignored tests matches the code")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
