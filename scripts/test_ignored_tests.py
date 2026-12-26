"""Tests of scripts/ignored_tests.py, on a small made-up workspace and on the repository."""

from pathlib import Path
import tempfile
import textwrap
import unittest

import ignored_tests

REPOSITORY = Path(__file__).resolve().parents[1]

LIBRARY = '''\
//! A crate.
//!
//! ```ignore
//! let device = make_a_device();
//! ```

#[doc = include_str!("../../../docs/page.md")]
mod page {}

/// Makes a thing.
///
/// ```ignore
/// let thing = make(device);
/// ```
pub fn make() {}
'''

TESTS = '''\
#[test]
#[ignore = "a measurement"]
fn time_of_a_thing() {}

#[test]
fn slow_but_active() {}

#[test]
#[cfg_attr(
    miri,
    ignore = "writes a file"
)]
fn writes_a_file() {}
'''

WINDOW = '''\
const TESTS: [(&str, fn()); 1] = [
    (
        "opens_a_window",
        opens_a_window,
    ),
];
fn main() {
    Trial::test(name, run).with_ignored_flag(!has_display());
}
'''

PAGE = """\
# A page

## Feature

```rust,ignore
let body = physics_2d::Body::new();
```

## Window

```rust,ignore
Game::new().run();
```

```rust,ignore
App::new().run();
```
"""

GROUP = """\
- **Why:** {why}
- **Needs:** nothing.
- **Run:** none.
- **Decision:** #1.
- **Revisit:** never.
"""

TESTS_TABLE = "| Test | Source | Command | Added |\n|---|---|---|---|\n"
DOCS_TABLE = "| Source | Heading or item | Written in |\n|---|---|---|\n"

RECORD = """\
# Ignored tests

## Ignored tests

### `measure`: measurements

{group}
{tests}| `time_of_a_thing` | `crates/a/tests/slow.rs` | `{command}` | {added} |
{extra}
## Ignored without a display

{group}
{tests}| `opens_a_window` | `crates/a/tests/window.rs` | `{window}` | #1 |

## Skipped only under Miri

{group}
{tests}| `writes_a_file` | `crates/a/tests/slow.rs` | `{miri}` | #1 |

## Ignored documentation examples

### `doc-gpu`: need a device

{group}
{docs}| `crates/a/src/lib.rs` | `module` | #1 |
| `crates/a/src/lib.rs` | `make` | #1 |

### `doc-feature`: need a feature

{group}
{docs}| `docs/page.md` | `Feature` | #1 |

### `doc-window`: start a game

{group}
{docs}| `docs/page.md` | `Window #1` | #1 |
| `docs/page.md` | `Window #2` | {written} |
"""

COMMAND = "cargo test -p a --test slow time_of_a_thing -- --ignored"
MIRI = "cargo test -p a --test slow writes_a_file"
WINDOW_COMMAND = "xvfb-run -a cargo test -p a --test window"


class Workspace:
    """A made-up workspace in a temporary folder."""

    def __init__(self, tests=TESTS, page=PAGE, **record):
        values = {"why": "it measures.", "extra": "", "command": COMMAND, "miri": MIRI,
                  "added": "#1", "written": "f62f417f"}
        values.update(record)
        values["group"] = GROUP.format(why=values.pop("why"))
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)
        files = {
            "crates/a/Cargo.toml": '[package]\nname = "a"\n',
            "crates/a/src/lib.rs": LIBRARY,
            "crates/a/tests/slow.rs": tests,
            "crates/a/tests/window.rs": WINDOW,
            "docs/page.md": page,
            "devlog/testing/ignored-tests.md": RECORD.format(
                tests=TESTS_TABLE, docs=DOCS_TABLE, window=WINDOW_COMMAND, **values),
        }
        for name, text in files.items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(text)

    def __enter__(self):
        return self.root

    def __exit__(self, *_):
        self.folder.cleanup()


class CheckTests(unittest.TestCase):
    def test_a_complete_record_has_no_problems(self):
        with Workspace() as root:
            self.assertEqual(ignored_tests.check(root), [])

    def test_an_ignore_without_a_reason_is_reported(self):
        tests = TESTS.replace('#[ignore = "a measurement"]', "#[ignore]")
        with Workspace(tests=tests) as root:
            problems = ignored_tests.check(root)
        self.assertEqual(len(problems), 1)
        self.assertIn("gives no reason", problems[0])

    def test_a_miri_ignore_over_several_lines_must_be_recorded(self):
        tests = TESTS + '#[test]\n#[cfg_attr(\n    miri,\n    ignore = "reads"\n)]\nfn reads() {}\n'
        with Workspace(tests=tests) as root:
            problems = ignored_tests.check(root)
        self.assertEqual(problems, ["crates/a/tests/slow.rs:15 `reads`: not in the record (miri)"])

    def test_a_group_without_its_reason_is_reported(self):
        with Workspace(why="") as root:
            problems = ignored_tests.check(root)
        self.assertTrue(problems)
        self.assertTrue(all("no Why" in problem for problem in problems))

    def test_a_new_ignored_test_must_be_recorded(self):
        tests = TESTS + '\n#[test]\n#[ignore = "needs a device"]\nfn opens_a_device() {}\n'
        with Workspace(tests=tests) as root:
            problems = ignored_tests.check(root)
        self.assertEqual(len(problems), 1)
        self.assertIn("`opens_a_device`: not in the record", problems[0])

    def test_a_slow_test_that_runs_is_not_an_ignored_one(self):
        extra = ("| `slow_but_active` | `crates/a/tests/slow.rs` | "
                 "`cargo test -p a --test slow -- --ignored` | #1 |\n")
        with Workspace(extra=extra) as root:
            problems = ignored_tests.check(root)
        self.assertEqual(problems, [
            "crates/a/tests/slow.rs `slow_but_active`: runs by default now; "
            "remove it from the record (ignore)"])

    def test_a_documentation_example_moved_to_another_heading_is_reported(self):
        page = PAGE.replace("## Feature\n", "## Bodies\n")
        with Workspace(page=page) as root:
            problems = ignored_tests.check(root)
        self.assertEqual(problems, [
            "docs/page.md:5 `Bodies`: an ignored documentation example that the record "
            "does not list",
            "docs/page.md `Feature`: no ignored documentation example there now; "
            "update the record"])


class RowTests(unittest.TestCase):
    def test_a_missing_command_is_reported_and_the_row_left_out(self):
        extra = "| `slow_but_active` | `crates/a/tests/slow.rs` |\n"
        with Workspace(extra=extra) as root:
            problems = ignored_tests.check(root)
            found = ignored_tests.find(root, "slow_but_active")
        self.assertEqual(len(problems), 1)
        self.assertIn("a row of tests needs", problems[0])
        self.assertEqual(found, "")

    def test_a_malformed_command_or_added_cell_is_reported(self):
        for values, text in [({"command": "run it by hand"}, "not a `cargo test` command"),
                             ({"added": "PR 12"}, "is not #<number>"),
                             ({"written": "someone"}, "is not #<number>")]:
            with self.subTest(values=values), Workspace(**values) as root:
                problems = ignored_tests.check(root)
                self.assertTrue(any(text in problem for problem in problems), problems)

    def test_a_miri_entry_is_run_without_ignored(self):
        with Workspace(miri=MIRI + " -- --ignored") as root:
            problems = ignored_tests.check(root)
            found = ignored_tests.find(root, "writes_a_file")
        self.assertTrue(any("--ignored only for an ignored test" in p for p in problems))
        self.assertEqual(found, "")
        with Workspace() as root:
            found = ignored_tests.find(root, "writes_a_file")
        self.assertIn(f"run: {MIRI}", found)
        self.assertIn("reason in the code: writes a file", found)


class LogTests(unittest.TestCase):
    LOG = textwrap.dedent("""\
        test time_of_a_thing ... ignored, a measurement
        test slow_but_active ... ok
        test writes_a_file ... ok
        test opens_a_window                                  ... ignored
        test crates/a/src/lib.rs - (line 3) ... ignored
        test crates/a/src/lib.rs - make (line 12) ... ignored
        test crates/a/src/lib.rs - page (line 11) ... ignored
        test crates/a/src/lib.rs - page (line 17) ... ignored
        test crates/a/src/lib.rs - page (line 21) ... ignored
        """)

    def test_each_ignored_entry_of_a_log_has_a_record(self):
        with Workspace() as root:
            problems, counts = ignored_tests.check_log(root, self.LOG)
        self.assertEqual(problems, [])
        self.assertEqual(counts, {"test": 2, "doc": 5})

    def test_an_entry_without_a_record_is_reported(self):
        log = self.LOG + "test crates/a/src/lib.rs - page (line 30) ... ignored\n"
        with Workspace() as root:
            problems, _ = ignored_tests.check_log(root, log)
        self.assertEqual(problems, [
            "no record for: test crates/a/src/lib.rs - page (line 30) ... ignored"])

    def test_a_recorded_test_that_ran_is_reported(self):
        with Workspace() as root:
            problems, _ = ignored_tests.check_log(root, "test time_of_a_thing ... ok\n")
        self.assertEqual(problems, [
            "time_of_a_thing: ran in this log, but the record says it is ignored"])

    def test_each_example_of_a_mixed_page_finds_its_own_group(self):
        cases = [("page (line 11)", "doc-feature", "docs/page.md:5, under `Feature`"),
                 ("page (line 17)", "doc-window", "docs/page.md:11, under `Window #1`"),
                 ("page (line 21)", "doc-window", "docs/page.md:15, under `Window #2`")]
        with Workspace() as root:
            for item, group, place in cases:
                found = ignored_tests.find(root, f"test crates/a/src/lib.rs - {item} ... ignored")
                with self.subTest(item=item):
                    self.assertEqual(found.count(" group `"), 1, found)
                    self.assertIn(f"doc group `{group}`", found)
                    self.assertIn(place, found)

    def test_a_stale_line_of_a_log_finds_no_decision(self):
        stale = "test crates/a/src/lib.rs - page (line 12) ... ignored"
        with Workspace() as root:
            found = ignored_tests.find(root, stale)
            problems, _ = ignored_tests.check_log(root, stale + "\n")
            path = ignored_tests.find(root, "docs/page.md")
        self.assertEqual(found, "")
        self.assertEqual(problems, [f"no record for: {stale}"])
        self.assertEqual(path.count(" group `"), 2, path)
        self.assertIn("doc group `doc-feature`", path)
        self.assertIn("docs/page.md:15, under `Window #2`", path)

    def test_a_decision_is_found_from_a_line_of_a_log(self):
        with Workspace() as root:
            found = ignored_tests.find(root, "test time_of_a_thing ... ignored, a measurement")
            window = ignored_tests.find(root, self.LOG.split("\n")[3])
        self.assertIn("ignore group `measure`", found)
        self.assertIn(f"run: {COMMAND}", found)
        self.assertIn("history: git blame -M -C -L 2,2 -- crates/a/tests/slow.rs", found)
        self.assertIn("ignored when: !has_display()", window)
        self.assertIn("crates/a/tests/window.rs:3", window)


class RepositoryTests(unittest.TestCase):
    def test_the_record_of_the_repository_matches_its_code(self):
        self.assertEqual(ignored_tests.check(REPOSITORY), [])

    def example_of_physics(self, heading):
        """The line of an ignored example of the page about physics, and the line of a log for
        it. Read from the page, whose lines move with every change of it."""
        _, docs, pages = ignored_tests.scan(REPOSITORY)
        page, file, included_at = pages["systems_physics"]
        line = next(line for line, key in docs[page] if key == heading)
        place = f"book::systems_physics (line {included_at + line - 1})"
        return line, f"test {file} - {place} ... ignored"

    def test_real_log_lines_find_their_decision(self):
        two_d, two_d_log = self.example_of_physics("Physics in 2D")
        _, groups_log = self.example_of_physics("Collision groups")
        cases = [
            (two_d_log, f"docs/systems/physics.md:{two_d}, under `Physics in 2D`"),
            (groups_log, "doc group `doc-fragment`"),
            ("test sprites::many::time_of_many_bullets ... ignored, a measurement",
             "CARGO_PROFILE_RELEASE_LTO=false"),
            ("test new_project_game::req_editor_275_first_and_repeat_play ... ignored, compiles "
             "four fresh games and presents real viewport frames", "--test editor"),
        ]
        for line, text in cases:
            with self.subTest(line=line):
                found = ignored_tests.find(REPOSITORY, line)
                self.assertEqual(found.count(" group `"), 1, found)
                self.assertIn(text, found)

    def test_a_stale_real_log_line_finds_no_decision(self):
        _, log = self.example_of_physics("Physics in 2D")
        at = int(log.split("(line ")[1].split(")")[0])
        stale = log.replace(f"(line {at})", f"(line {at + 1})")
        self.assertEqual(ignored_tests.find(REPOSITORY, stale), "")


if __name__ == "__main__":
    unittest.main()
