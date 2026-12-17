"""Offline publication policy and recovery tests. Never call Cloudflare."""

from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile, ZipInfo

import deploy
import prepare


class ArtifactTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.manifest = dict(repository=prepare.REPO, event="push", ref="refs/heads/develop",
                             revision="abc", run="4", version="next", environment="docs-next",
                             sites={})
        for group, short in prepare.SITES.items():
            path = self.root / (group + ".zip")
            with ZipFile(path, "w") as archive:
                archive.writestr("_headers", prepare.HEADERS)
                archive.writestr("revision.txt", "abc")
                archive.writestr("index.html", "Development")
            self.manifest["sites"][group] = dict(host=short + ".vibe-engine.com",
                                                  archive=path.name,
                                                  sha256=sha256(path.read_bytes()).hexdigest())

    def verify(self):
        (self.root / "manifest.json").write_text(json.dumps(self.manifest))
        prepare.verify(self.root, "abc", "4")

    def test_pair(self):
        self.verify()
        for group in prepare.SITES:
            self.assertTrue((self.root / group / "index.html").is_file())

    def test_wrong_run_or_origin(self):
        for key in ["run", "revision", "ref", "event", "repository", "environment"]:
            with self.subTest(key=key), patch.dict(self.manifest, {key: "wrong"}):
                with self.assertRaisesRegex(ValueError, "provenance"):
                    self.verify()
        self.manifest["sites"]["handbook"]["host"] = "dev.vibe-engine.com"
        with self.assertRaisesRegex(ValueError, "host"):
            self.verify()

    def test_modified_bytes(self):
        (self.root / "handbook.zip").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "digest"):
            self.verify()

    def test_unsafe_inputs(self):
        for name in ("../escape.js", "/index.html", ".env", "worker.py", "a\\b.js"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                prepare.validate_entry(ZipInfo(name))
        link = ZipInfo("link.html")
        link.external_attr = 0o120777 << 16
        with self.assertRaises(ValueError):
            prepare.validate_entry(link)

    @patch("prepare.github")
    def test_reject_pr_and_failure(self, github):
        row = dict(status="completed", path=".github/workflows/ci.yml", event="push",
                   head_branch="develop", head_sha="abc", id=2, conclusion="success",
                   repository=dict(full_name=prepare.REPO))
        github.return_value = {"workflow_runs": [row]}
        self.assertEqual(prepare.select("ci", "abc"), "2")
        for update in (dict(event="pull_request"), dict(conclusion="failure"), dict(head_sha="old")):
            with patch.dict(row, update), self.assertRaises(ValueError):
                prepare.select("ci", "abc")


class SwitchTests(unittest.TestCase):
    def setUp(self):
        self.previous = dict(handbook="h1", manual="m1")
        self.candidates = dict(handbook="h2", manual="m2")
        self.active = self.previous.copy()
        self.writes = []
        for name in ("current", "smoke", "deployment", "record"):
            mock = patch.object(deploy, name)
            setattr(self, name, mock.start())
            self.addCleanup(mock.stop)
        self.deployment.side_effect = self.change

    def change(self, group, version=None):
        if version:
            self.writes.append(version)
            self.active[group] = version
        return self.active[group]

    def switch(self, rehearse=False):
        deploy.switch(self.previous, self.candidates, "old", "new", rehearse)

    def test_publish(self):
        self.switch()
        self.assertEqual(self.active, self.candidates)
        self.assertEqual(self.writes, ["h2", "m2"])

    def test_rehearsal(self):
        self.switch(True)
        self.assertEqual(self.active, self.previous)
        self.assertEqual(self.writes, ["h2", "h1"])

    def test_stale_before_switch(self):
        self.current.side_effect = ValueError("stale")
        with self.assertRaisesRegex(ValueError, "stale"):
            self.switch()
        self.assertFalse(self.writes)

    def test_stale_during_switch(self):
        self.current.side_effect = [None, ValueError("stale")]
        with self.assertRaisesRegex(ValueError, "stale"):
            self.switch()
        self.assertEqual(self.active, self.previous)

    def test_failed_live_check_restores_both(self):
        self.smoke.side_effect = [None, ValueError("bad search"), None, None]
        with self.assertRaisesRegex(ValueError, "bad search"):
            self.switch()
        self.assertEqual(self.writes, ["h2", "m2", "m1", "h1"])
        self.assertEqual(self.active, self.previous)

    def test_never_overwrite_an_external_switch(self):
        def changed(*args):
            self.active["manual"] = "external"
            raise ValueError("live check failed")

        self.smoke.side_effect = changed
        with self.assertRaisesRegex(ValueError, "manual recovery"):
            self.switch()
        self.assertEqual(self.active, dict(handbook="h1", manual="external"))


if __name__ == "__main__":
    unittest.main()
