"""Regression checks for the development Worker packages."""

import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from zipfile import ZipFile

from docs_workers import HOSTS, PAGES, package, rewrite


class WorkerTests(unittest.TestCase):
    def test_sibling_and_api(self):
        links = '[guide](../../manual/start.md?q=1#here) <a href="../../api/index.html">'
        self.assertEqual(rewrite("handbook", "deep/example.html", links),
                         '[guide](https://docs-next.vibe-engine.com/start.md?q=1#here) '
                         '<a href="https://docs-next.vibe-engine.com/api/index.html">')
        self.assertEqual(rewrite("manual", "reference/api.html", links),
                         '[guide](../start.md?q=1#here) <a href="../api/index.html">')

    def test_unchanged(self):
        links = '[here](#top) [other](https://example.org/) <a href="../guide.html">'
        self.assertEqual(rewrite("manual", "deep/page.html", links), links)

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / "revision.txt").write_text("abc")
        for group in HOSTS:
            dest = self.root / "next" / group
            (dest / "pagefind").mkdir(parents=True)
            (dest / "pagefind/pagefind-entry.json").write_text("{}")
            (dest / "index.html").write_text("<head></head><nav></nav><div>Home · next</div>")
            (dest / "index.md").write_text("# Home")
            (dest / "llms.txt").write_text(PAGES + group + "/index.md")
            (dest / "routes.json").write_text(json.dumps([
                dict(path="index.html", revision="abc", version="next")]))
        (self.root / "next/api").mkdir()
        (self.root / "next/api/index.html").write_text("<h1>API</h1>")

    def test_split(self):
        package(self.root, self.root, "abc")
        manifest = json.loads((self.root / "manifest.json").read_text())
        for group, host in HOSTS.items():
            site = manifest["sites"][group]
            path = self.root / site["archive"]
            self.assertEqual(site["sha256"], hashlib.sha256(path.read_bytes()).hexdigest())
            with ZipFile(path) as archive:
                self.assertIn(b"Development", archive.read("index.html"))
                self.assertIn(host.encode(), archive.read("llms.txt"))
                self.assertIn(b"noindex", archive.read("_headers"))
                self.assertEqual("api/index.html" in archive.namelist(), group == "manual")
                self.assertEqual(archive.read("revision.txt"), b"abc\n")

    def test_wrong_revision(self):
        with self.assertRaisesRegex(ValueError, "rebuild"):
            package(self.root, self.root, "xyz")

    def test_symlink(self):
        (self.root / "next/manual/leak.txt").symlink_to(self.root / "revision.txt")
        with self.assertRaisesRegex(ValueError, "unexpected publication"):
            package(self.root, self.root, "abc")


if __name__ == "__main__":
    unittest.main()
