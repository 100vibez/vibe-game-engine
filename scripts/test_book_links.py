"""Regression cases for the rendered book. Run python3 -B scripts/test_book_links.py."""

import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from book_links import rewrite
from check_book import errors


class BookLinks(unittest.TestCase):
    def test_chapter_and_source_links(self):
        routes = {"requirements/README.md": "requirements/index.md"}
        sources = {"decisions/example.md": "https://example.org/revision/decisions/example.md"}
        text = "[about](../requirements/README.md#about) [`choice`](../decisions/example.md#why)"
        self.assertEqual(
            rewrite(text, "editor/help.md", routes, sources),
            "[about](../requirements/index.md#about) [`choice`](https://example.org/revision/decisions/example.md#why)",
        )
        with self.assertRaisesRegex(ValueError, "missing from the current commit"):
            rewrite(text, "editor/help.md", routes, {})

    def test_preserve_code_examples_and_external_links(self):
        text = ("`[x](decisions/example.md)`\n```md\n[x](decisions/example.md)\n```\n"
                "[external](https://example.org/file.md)")
        self.assertEqual(rewrite(text, "intro.md", {}, {}), text)

    def test_renderer_feature_design_is_distinct_from_getting_started(self):
        sources = {"rendering/features.md": "https://example.org/revision/rendering/features.md"}
        text = "[Features](features.md)"
        self.assertEqual(rewrite(text, "getting-started/help.md", {}, sources), text)
        self.assertIn(sources["rendering/features.md"], rewrite(text, "rendering/help.md", {}, sources))

    def test_html_targets_and_fragments(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "index.html").write_text(
                '<a href="omitted.html">Missing</a><a href="#renamed">Broken</a>'
                '<img src="absent.png"><a href="../outside">Escape</a>'
                '<a href="/project/topic/?a=1#%61bout">Works</a>'
            )
            (root / "topic").mkdir()
            (root / "topic/index.html").write_text('<h1 id="about">About</h1>')
            problems = list(errors(root, "/project/"))
            self.assertEqual(len(problems), 4)
            self.assertIn("omitted.html (missing file)", problems[0])
            self.assertIn("#renamed (missing anchor)", problems[1])
            self.assertIn("absent.png (missing file)", problems[2])
            self.assertIn("../outside (outside book)", problems[3])


if __name__ == "__main__":
    unittest.main()
