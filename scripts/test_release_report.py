"""Small offline G6 fixtures. No workspace or GitHub changes."""

import hashlib
from pathlib import Path
import tempfile
import json
import unittest

import release_report as gate


class ReportTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.manifest = self.root / "evidence.json"
        self.key = "REQ-TEST-001"
        self.revision = "a" * 40
        self.active = {self.key: dict(criteria=2, status="Verified", priority="High")}
        self.target = dict(os="Linux", backend="Vulkan", features=[], included=[self.key],
                           excluded={})
        self.scope = dict(version="1.0.0", review="#42", targets={"desktop": self.target})
        (self.root / "log").write_bytes(b"fixture")
        self.rows = [
            dict(id=self.key, target="desktop", criterion=i, check=f"test_{i}",
                 revision=self.revision, result="passed", artifact="log",
                 sha256=hashlib.sha256(b"fixture").hexdigest()) for i in [1, 2]
        ]

    def report(self):
        self.manifest.write_text(json.dumps(self.rows))
        return gate.report(self.scope, self.revision, self.active, self.manifest)

    def test_complete(self):
        self.assertTrue(self.report()["passed"])

    def test_missing_result_on_another_target(self):
        self.scope["targets"]["second"] = dict(self.target, backend="Metal", os="macOS")
        report = self.report()
        self.assertFalse(report["passed"])
        self.assertEqual(report["requirements"][0]["targets"]["second"]["results"][1], "missing")

    def test_missing_criterion(self):
        self.rows.pop()
        self.assertFalse(self.report()["passed"])

    def test_skipped_or_failed(self):
        for result in ["skipped", "failed"]:
            self.rows[0]["result"] = result
            self.assertFalse(self.report()["passed"])

    def test_stale(self):
        self.rows[0]["revision"] = "b" * 40
        self.assertFalse(self.report()["passed"])

    def test_artifact_tampered_or_missing(self):
        path = self.root / "log"
        path.write_bytes(b"changed")
        self.assertFalse(self.report()["passed"])
        path.unlink()
        self.assertFalse(self.report()["passed"])

    def test_artifact_escape(self):
        self.rows[0]["artifact"] = "../log"
        with self.assertRaisesRegex(ValueError, "outside bundle"):
            self.report()

    def test_conflicting_results(self):
        self.rows.append(dict(self.rows[0], result="failed"))
        with self.assertRaisesRegex(ValueError, "duplicate evidence"):
            self.report()

    def test_implemented_is_not_verified(self):
        self.active[self.key]["status"] = "Implemented"
        self.assertFalse(self.report()["passed"])

    def test_omitted_requirement_and_exclusion_proof(self):
        other = "REQ-TEST-002"
        self.active[other] = self.active[self.key]
        self.assertFalse(self.report()["passed"])
        self.target["excluded"][other] = dict(reason="Feature disabled", proof="")
        with self.assertRaisesRegex(ValueError, "needs reason and proof"):
            self.report()
        self.target["excluded"][other]["proof"] = "Package inspection #43"
        self.assertTrue(self.report()["passed"])
        self.rows.append(dict(self.rows[0], id=other))
        with self.assertRaisesRegex(ValueError, "outside scope"):
            self.report()

    def test_empty_target_does_not_pass(self):
        self.target["included"].clear()
        self.target["excluded"][self.key] = dict(reason="No implementation", proof="Review #44")
        self.rows.clear()
        self.assertFalse(self.report()["passed"])

    def test_unreviewed_scope(self):
        self.scope["review"] = None
        self.assertFalse(self.report()["passed"])

    def test_criteria_numbering(self):
        for items in ["", "1. a\n3. b", "1. a\n1. b"]:
            with self.assertRaisesRegex(ValueError, "numbered criteria"):
                gate.criterion_count("## Acceptance criteria\n" + items, self.key)

    def test_duplicate_keys(self):
        self.manifest.write_text('{"revision": 1, "revision": 2}')
        with self.assertRaisesRegex(ValueError, "duplicate key"):
            gate.read(self.manifest)


if __name__ == "__main__":
    unittest.main()
