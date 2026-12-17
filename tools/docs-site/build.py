"""Generate two independent local previews in a fresh directory under target/."""
import json
import re
import shutil
import subprocess
import sys
import tempfile
from html import escape
from pathlib import Path
from string import Template

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import requirements_index

EDITOR = ROOT / "crates/vibe-editor"
TEMPLATE = Template((HERE / "layout.html").read_text(encoding="utf-8"))
GITHUB = "https://github.com/100vibez/vibe-game-engine/blob/"


def assets(directory):
    directory.mkdir()
    shutil.copyfile(HERE / "site.js.in", directory / "site.js")
    shutil.copyfile(HERE / "site.css", directory / "site.css")
    for name in ("Inter-Regular.ttf", "Inter-SemiBold.ttf", "Inter-OFL.txt"):
        shutil.copyfile(EDITOR / "assets/fonts" / name, directory / name)


def write(path, text):
    path.write_text(text, encoding="utf-8")


def guide(task):
    title = escape(task["title"])
    text = [
        f'<div class="crumb">Manual / {escape(task["section"])}</div>',
        f'<h1>{title}</h1><p class="lead">{escape(task["intent"])}</p>',
        f'<p>{escape(", ".join(task["prerequisites"]))}.</p>',
        f'<div class="note">{escape(" · ".join(task["effects"]))}</div>',
        '<p>Run from the checkout root.</p>',
        f'<pre>{escape(" ".join(task["argv"]))}</pre>',
    ]
    if task["id"] == "editor.play":
        text.append('<figure><img src="viewport.png" alt="Editor with a cube selected">'
                    '<figcaption>Editor test fixture · The green triangle in the top bar '
                    'starts Play.</figcaption></figure>')
    outline = ["<h4>On this page</h4>"]
    for i, (heading, paragraph) in enumerate(task["steps"]):
        outline.append(f'<a href="#step-{i}">{escape(heading)}</a>')
        text.append(f'<h2 id="step-{i}">{escape(heading)}</h2><p>{escape(paragraph)}</p>')
    text.append(f'<h2>Expected result</h2><p>{escape(task["expected"])}</p>')
    outline.append(f'<hr><a href="{escape(task["source"])}">View source ↗</a>'
                   '<a href="tasks.json">Task data for agents</a>')
    return "\n".join(text), "\n".join(outline)


def manual(directory, revision):
    assets(directory)
    shutil.copyfile(EDITOR / "tests/snapshots/viewport_move_gizmo.png", directory / "viewport.png")
    tasks = json.loads((HERE / "tasks.json").read_text(encoding="utf-8"))
    links = {}
    for task in tasks:
        key = task["id"]
        if not re.fullmatch(r"[a-z]+\.[a-z-]+", key) or key in links:
            raise ValueError(f"Invalid or duplicate task {key}")
        if not (ROOT / task["source"]).is_file():
            raise ValueError(task["source"])
        task.update(revision=revision, cwd="checkout", check="unrun",
                    route="index.html" if not links else key + ".html",
                    source=GITHUB + revision + "/" + task["source"],
                    prerequisites=["Trusted checkout", "stable Rust", "display and GPU driver"])
        links[key] = f'<a href="{task["route"]}">{escape(task["title"])}</a>'
    hits = "".join(
        f'<a class="result" href="{t["route"]}">{escape(t["title"])}'
        f'<span>{escape(t["intent"])}</span></a>' for t in tasks)
    for task in tasks:
        navigation = "<h4>Guides</h4>" + "".join(
            link.replace("<a ", '<a class="selected" ') if key == task["id"] else link
            for key, link in links.items())
        content, sidebar = guide(task)
        page = TEMPLATE.substitute(title=escape(task["title"]), collection="Manual",
                                   revision=revision[:8], navigation=navigation,
                                   content=content, sidebar=sidebar, hits=hits)
        write(directory / task["route"], page)
    write(directory / "tasks.json", json.dumps(tasks, ensure_ascii=False, indent=2) + "\n")


def selector(name, label, values):
    options = "".join(f"<option>{escape(v)}</option>" for v in sorted(set(values)))
    return (f'<select id="{name}" aria-label="{label}">'
            f'<option value="">All {label.lower()}s</option>{options}</select>')


def record(path, fields, revision):
    key = fields["ID"]
    raw = path.read_text(encoding="utf-8")
    headings = re.split(r"^## (.+)$", raw, flags=re.MULTILINE)
    sections = dict(zip(headings[1::2], headings[2::2]))
    area, status = escape(fields["Area"]), escape(fields["Status"])
    source = GITHUB + revision + "/" + path.relative_to(ROOT).as_posix()
    return (
        f'<details id="{key}" data-area="{area}" data-status="{status}">'
        f'<summary class="result"><span>{key} · {status} · {fields["Priority"]}</span>'
        f'{escape(fields["Title"])}</summary>'
        f'<h3>Requirement</h3><div class="prose">{escape(sections["Requirement"].strip())}</div>'
        '<h3>Acceptance criteria</h3>'
        f'<div class="prose">{escape(sections["Acceptance criteria"].strip())}</div>'
        f'<p><a href="{escape(source)}#verification">Verification and notes ↗</a></p>'
        f'<a href="#{key}">Link to this record</a></details>'
    )


def handbook(directory, revision):
    groups, problems = requirements_index.collect()
    if problems:
        raise ValueError("\n".join(problems))
    assets(directory)
    records, hits = {}, []
    fields = [f for group in groups.values() for _, f in group]
    for group in groups.values():
        for path, data in group:
            key = data["ID"]
            if key in records:
                raise ValueError(f"Duplicate {key}")
            records[key] = record(path, data, revision)
            hits.append(f'<a class="result" href="#{key}"><span>{key}</span>'
                        f'{escape(data["Title"])}</a>')
    content = (
        '<h1>Requirements</h1><p class="lead">Browse the engine contract by area '
        'and recorded status.</p><div class="row">'
        + selector("area", "Area", (f["Area"] for f in fields))
        + selector("state", "State", (f["Status"] for f in fields))
        + f'<small id="count" aria-live="polite">{len(fields)} records</small></div>'
        + "\n".join(records.values())
    )
    navigation = '<h4>Engineering</h4><a href="index.html">Requirements</a><h4>Play</h4>'
    navigation += "".join(f'<a href="#{key}">{key}</a>' for key in records
                          if key in {"REQ-EDITOR-250", "REQ-EDITOR-261", "REQ-EDITOR-262"})
    sidebar = ('<h4>Verification</h4>Recorded states come from the requirement files. '
               'Check evidence on the release revision before declaring support.')
    write(directory / "index.html", TEMPLATE.substitute(
        title="Requirements", collection="Engineering", revision=revision[:8],
        navigation=navigation, content=content, sidebar=sidebar, hits="".join(hits)))


if __name__ == "__main__":
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    target = ROOT / "target/docs-site"
    target.mkdir(parents=True, exist_ok=True)
    output = Path(tempfile.mkdtemp(dir=target))
    manual(output / "manual", head)
    handbook(output / "handbook", head)
    for section in ("manual", "handbook"):
        print((output / section / "index.html").as_uri())
