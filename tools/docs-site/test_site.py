"""Regression checks for the local documentation pilot."""
import json
import re
import tempfile
import unittest
from html.parser import HTMLParser
from pathlib import Path

import build


class References(HTMLParser):
    def __init__(self):
        super().__init__()
        self.targets = set()
        self.links = set()

    def handle_starttag(self, tag, attrs):
        values = dict(attrs)
        if "id" in values:
            self.targets.add(values["id"])
        for attr in ("href", "src"):
            if attr in values:
                self.links.add(values[attr])


class SiteTests(unittest.TestCase):
    def test_artifacts(self):
        with tempfile.TemporaryDirectory() as tmp:
            manual = Path(tmp) / "manual"
            handbook = Path(tmp) / "handbook"
            build.manual(manual, "a" * 40)
            build.handbook(handbook, "a" * 40)
            self.check_links(manual)
            self.check_links(handbook)
            for path in manual.iterdir():
                self.assertNotRegex(path.read_bytes(), rb"REQ-[A-Z]+-\d{3}|docs/requirements/")
            catalog = (handbook / "index.html").read_text()
            records = re.findall(r'<details id="([^"]+)"', catalog)
            areas, errors = build.requirements_index.collect()
            self.assertFalse(errors)
            self.assertCountEqual(records, [p.stem for group in areas.values() for p, _ in group])
            self.assertFalse((handbook / "tasks.json").exists())
            tasks = json.loads((manual / "tasks.json").read_text())
            self.assertEqual(len(tasks), 3)
            for task in tasks:
                page = (manual / task["route"]).read_text()
                self.assertIn(" ".join(task["argv"]), page)
                self.assertIn(task["source"], page)
                self.assertIn(task["expected"], page)

    def check_links(self, root):
        for page in root.glob("*.html"):
            html = References()
            html.feed(page.read_text())
            for link in html.links:
                if link.startswith("#"):
                    self.assertIn(link[1:], html.targets)
                elif not link.startswith("https://"):
                    self.assertEqual((root / link).resolve().parent, root.resolve())
                    self.assertTrue((root / link).is_file(), link)


if __name__ == "__main__":
    unittest.main()
