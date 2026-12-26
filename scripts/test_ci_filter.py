"""Exercise the Detect changes step offline with a simulated git diff."""

from pathlib import Path
import re
import subprocess
import tempfile
import textwrap
import unittest


WORKFLOW = Path(__file__).resolve().parents[1] / ".github/workflows/ci.yml"


def run_filter(paths, event="pull_request", diff_status=0):
    step = WORKFLOW.read_text().split("- id: filter\n", 1)[1]
    block = step.split("run: |\n", 1)[1]
    script = textwrap.dedent(re.split(r"(?m)^ {0,8}\S", block, maxsplit=1)[0])
    stub = 'git() { printf "%s\\n" "$FILES"; return "$DIFF_STATUS"; }\n'
    with tempfile.TemporaryDirectory() as directory:
        output = Path(directory) / "output"
        result = subprocess.run(
            ["bash", "-e", "-c", stub + script], cwd=directory,
            env=dict(EVENT=event, FILES=paths, DIFF_STATUS=str(diff_status),
                     BASE="base", HEAD="head", GITHUB_OUTPUT=str(output)),
            capture_output=True, text=True,
        )
        return result, output.read_text().splitlines() if output.exists() else []


class FilterTests(unittest.TestCase):
    def test_pull_request(self):
        for paths, rust, dependencies, renderer in [
            ("demo/game/src/main.rs", "true", "false", "false"),
            ("demo/game/tests/pictures.rs", "true", "false", "false"),
            ("demo/game/Cargo.toml", "true", "false", "false"),
            ("demo/game/README.md", "true", "false", "false"),
            ("demo/game/tests/pictures.rs\ndevlog/roadmap/demo-game.md", "true", "false", "false"),
            ("devlog/roadmap/demo-game.md\ndocs/SUMMARY.md", "false", "false", "false"),
            ("demo/project/CREDITS.md", "true", "false", "false"),
            ("demo/gameplay/src/main.rs", "false", "false", "false"),
            ("tools/benchmark/src/main.rs", "true", "false", "true"),
            ("Cargo.lock", "true", "true", "true"),
            ("crates/vibe-renderer/src/bloom.rs", "true", "false", "true"),
            ("crates/vibe-engine/src/render/state.rs", "true", "false", "true"),
            ("crates/vibe-physics/src/lib.rs", "true", "false", "false"),
            (".github/workflows/ci.yml", "true", "false", "true"),
        ]:
            with self.subTest(paths=paths):
                result, outputs = run_filter(paths)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertCountEqual(outputs, [
                    f"rust={rust}", f"dependencies={dependencies}", f"renderer={renderer}",
                ])

    def test_push_skips_diff(self):
        result, outputs = run_filter("", event="push", diff_status=1)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertCountEqual(outputs, ["rust=true", "dependencies=false", "renderer=true"])

    def test_failed_diff_leaves_outputs_unset(self):
        result, outputs = run_filter("", diff_status=1)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(outputs, [])


if __name__ == "__main__":
    unittest.main()
