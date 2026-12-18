"""Check the manual in separate consumer packages and run the Play tests."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "target/guide-checks"


def block(source, heading, language):
    document = (ROOT / source).read_text(encoding="utf-8")
    section = document.split("\n## " + heading + "\n", 1)[1].split("\n## ", 1)[0]
    return section.split("```" + language + "\n", 1)[1].split("\n```", 1)[0]


def example(directory, label):
    directory.mkdir()
    dependencies = ["vibe-engine"]
    if label == "sun-sort":
        guide = "docs/getting-started/sun-sort.md"
        code = block(guide, "Complete program", "rust,no_run") + "\n"
        code += block(guide, "Test a loss and a win", "rust,ignore")
    elif label in ("editor-game", "legacy-game"):
        guide = "docs/getting-started/first-project.md"
        launcher = block(guide, "Connect the game", "rust,no_run")
        if label == "editor-game":
            launcher = (ROOT / "crates/vibe-editor/src/session/project/main.rs.in").read_text(encoding="utf-8")
        start = "let game = Game::new().project(project);"
        if start not in launcher:
            raise ValueError("Check the launcher instructions in " + guide)
        code = launcher.replace(start, "let game = Game::new().project(project).plugin(Race);")
        code += "\n" + block(guide, "Give the scene a game loop", "rust,no_run")
    elif label == "collider":
        dependencies.append("vibe-physics-2d")
        body = block("docs/systems/physics.md", "Physics in 2D", "rust,ignore")
        code = "fn main() {\n" + body + "\n}"
    else:
        code = block("docs/getting-started/quick-start.md", "A scene in code", "rust,no_run")
    manifest = '[package]\nname = "guide-check"\nversion = "0.0.0"\nedition = "2021"\n'
    manifest += '[workspace]\n[[bin]]\nname = "sample"\npath = "main.rs"\n[dependencies]\n'
    for name in dependencies:
        path = json.dumps(str(ROOT / "crates" / name))
        manifest += f"{name} = {{ path = {path} }}\n"
    (directory / "Cargo.toml").write_text(manifest, encoding="utf-8")
    (directory / "main.rs").write_text(code, encoding="utf-8")
    shutil.copyfile(ROOT / "Cargo.lock", directory / "Cargo.lock")
    return directory / "Cargo.toml"


def run(label, args, offline):
    log = OUT / (label + ".log")
    command = ["cargo", *args]
    if offline:
        command.insert(1, "--offline")
    print(" ".join(map(str, command)), flush=True)
    env = dict(os.environ)
    env.setdefault("CARGO_TARGET_DIR", str(OUT / "build"))
    with log.open("wb") as stream:
        result = subprocess.run(command, cwd=ROOT, env=env, stdout=stream, stderr=subprocess.STDOUT)
    content = log.read_bytes()
    checks = re.findall(rb"^test ([^ ]*req_editor_262_[^ ]*) \.\.\. ok$", content, re.M)
    passed = result.returncode == 0 and (label != "play" or len(set(checks)) >= 6)
    return dict(check=label, passed=passed, artifact=log.name,
                sha256=hashlib.sha256(content).hexdigest(),
                tests=[name.decode() for name in checks])


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    results = []
    revision = git("rev-parse", "HEAD")
    dirty = bool(git("status", "--porcelain"))
    with tempfile.TemporaryDirectory() as tmp:
        for label in ["scene", "sun-sort", "editor-game", "legacy-game", "collider"]:
            manifest = example(Path(tmp) / label, label)
            results.append(run(label, ["check", "--all-targets", "--manifest-path", manifest], args.offline))
    results.append(run("play", ["test", "--locked", "-p", "vibe-editor", "req_editor_262_"],
                       args.offline))
    data = dict(revision=revision, dirty=dirty or bool(git("status", "--porcelain")),
                host=platform.platform(), gameplay_observed=False, results=results)
    (OUT / "report.json").write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(OUT / "report.json")
    return int(not all(item["passed"] for item in results) or revision != git("rev-parse", "HEAD"))


if __name__ == "__main__":
    raise SystemExit(main())
