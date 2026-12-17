"""Rehearse publishing and restoring two complete local candidates."""

import json
from pathlib import Path
import tempfile
import unittest

from docs_package import GROUPS, stage


class Delivery(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.site = self.root / "docs-site"
        self.write("doc/vibe_engine/index.html", "api")
        self.write("book/index.html", '<a class="header" href="#start">Start</a>')
        self.write("docs-site/index.html", "choose")
        for group in GROUPS:
            for name in ("index.html", "llms.txt"):
                self.write(f"docs-site/{group}/{name}", group)
        self.write("docs-site/manual/introduction.html", '<h1 id="start">Start</h1>')
        self.prepare("a")

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def prepare(self, revision):
        for group in GROUPS:
            data = [dict(revision=revision, version="next", path="index.html")]
            if group == "manual":
                data.append(dict(data[0], path="introduction.html"))
            self.write(f"docs-site/{group}/routes.json", json.dumps(data))
            self.write(f"docs-site/{group}/pagefind/pagefind-entry.json", revision)

    def build(self, revision="a"):
        path = self.root / revision
        path.mkdir()
        stage(self.root, path, revision)
        return path

    def test_restore(self):
        self.write("docs-site/unrelated.txt", "exclude")
        first = self.build()
        self.prepare("b")
        second = self.build("b")
        for root, expected in [(first, "a"), (second, "b"), (first, "a")]:
            self.assertEqual((root / "revision.txt").read_text().strip(), expected)
            self.assertIn("location.hash", (root / "index.html").read_text())
            self.assertFalse((root / "next/unrelated.txt").exists())
            for group in GROUPS:
                index = root / "next" / group / "pagefind/pagefind-entry.json"
                self.assertEqual(index.read_text(), expected)

    def test_stale(self):
        with self.assertRaisesRegex(ValueError, "wrong build"):
            self.build("b")

    def test_missing_anchor(self):
        self.write("docs-site/manual/introduction.html", "lost")
        with self.assertRaisesRegex(ValueError, "missing headings"):
            self.build()

    def test_missing_route(self):
        self.write("book/lost.html", "lost")
        with self.assertRaisesRegex(ValueError, "unmapped"):
            self.build()

    def test_link_outside_site(self):
        (self.site / "manual/link").symlink_to(self.root)
        with self.assertRaisesRegex(ValueError, "unexpected"):
            self.build()


if __name__ == "__main__":
    unittest.main()
