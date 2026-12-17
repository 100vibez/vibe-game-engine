"""Run python3 -B scripts/test_decision_ids.py to test the decision check."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from requirements_index import decision_problems


class DecisionIds(unittest.TestCase):
    def test_two_branches_take_the_same_number(self):
        with TemporaryDirectory() as directory:
            folder = Path(directory)
            (folder / "README.md").write_text("# Index\n")
            first = folder / "ADR-0001-alpha.md"
            second = folder / "ADR-0001-beta.md"
            first.write_text("# ADR-0001: Alpha\n")
            self.assertEqual(decision_problems(folder), [])
            second.write_text("# ADR-0001: Beta\n")
            self.assertEqual(decision_problems(folder), [
                f"duplicate ADR-0001: {first.name} and {second.name}"
            ])
            renumbered = second.rename(folder / "ADR-0002-beta.md")
            self.assertIn("expected heading", decision_problems(folder)[0])
            renumbered.write_text("# ADR-0002: Beta\n")
            self.assertEqual(decision_problems(folder), [])

    def test_malformed_number(self):
        with TemporaryDirectory() as directory:
            folder = Path(directory)
            (folder / "ADR-1-alpha.md").write_text("# ADR-1: Alpha\n")
            self.assertIn("expected ADR-NNNN-title.md", decision_problems(folder)[0])


if __name__ == "__main__":
    unittest.main()
