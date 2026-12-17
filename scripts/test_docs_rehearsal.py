"""Offline publication fixtures. No release or GitHub credentials needed."""

import json
from pathlib import Path
import tempfile
import unittest

from docs_rehearsal import retain, switch


class Rehearsal(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.store = Path(work.name) / "store"
        self.root = Path(work.name) / "site"
        self.report = dict(version="1.0.0", revision="a"*40, passed=True, blocked=0, problems=[])
        self.fixture()

    def fixture(self):
        for name in ("index.html", "api/vibe_engine/index.html", "LICENSE.txt"):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("fixture")
        for group in ("manual", "handbook"):
            folder = self.root / group
            (folder / "pagefind").mkdir(parents=True, exist_ok=True)
            (folder / "pagefind/pagefind-entry.json").write_text(json.dumps(self.report["version"]))
            (folder / "index.html").write_text("guide")
            (folder / "index.md").write_text("guide")
            (folder / "llms.txt").write_text(self.report["revision"])
            (folder / "routes.json").write_text(json.dumps([dict(self.report, path="index.html")]))

    def stage(self):
        return retain(self.store, self.root, self.report, self.report["revision"])

    def test_promote_and_restore(self):
        first = self.stage()
        switch(self.store, "1.0.0", first)
        pointer = self.store / "stable.json"
        previous = pointer.read_bytes()
        self.report.update(version="1.0.1", revision="b"*40)
        self.fixture()
        second = self.stage()
        switch(self.store, "1.0.1", second)
        self.assertNotEqual(previous, pointer.read_bytes())
        switch(self.store, "1.0.0", first)
        self.assertEqual(previous, pointer.read_bytes())

    def test_cannot_replace(self):
        self.stage()
        with self.assertRaisesRegex(ValueError, "already retained"):
            self.stage()

    def test_modified_index(self):
        checksum = self.stage()
        (self.store / "1.0.0/handbook/pagefind/pagefind-entry.json").write_text("{}")
        with self.assertRaisesRegex(ValueError, "candidate changed"):
            switch(self.store, "1.0.0", checksum)
        self.assertFalse((self.store / "stable.json").exists())

    def test_unknown_manifest(self):
        self.stage()
        with self.assertRaisesRegex(ValueError, "unexpected manifest"):
            switch(self.store, "1.0.0", "b"*64)

    def test_stale(self):
        with self.assertRaisesRegex(ValueError, "stale evidence"):
            retain(self.store, self.root, self.report, "c"*40)
        self.report.update(revision="d"*40)
        with self.assertRaisesRegex(ValueError, "stale route"):
            self.stage()

    def test_pending_scope(self):
        self.report.update(passed=False, problems=["scope awaits review"])
        with self.assertRaisesRegex(ValueError, "incomplete"):
            self.stage()


if __name__ == "__main__":
    unittest.main()
