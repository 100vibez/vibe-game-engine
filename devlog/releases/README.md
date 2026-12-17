# Checking release evidence

Run these commands from the repository root with Python 3.10 or later.

```sh
python3 -B scripts/test_release_report.py
python3 -B scripts/release_report.py
python3 -B scripts/release_report.py --json > /tmp/coverage.json
```

The report orders blocked requirements by priority and then puts unfinished work
first. For 1.0, start with the Critical rows. Resolve proposed scope with the
release owner, complete implementation and collect criterion results before
marking a requirement Verified. Rejected and superseded records are omitted.
A Verified record still needs a fresh result for every applicable target.

## Review the scope

The initial [scope](1.0/scope.json) leaves the decision open. In a reviewed PR,
set review to the approving PR number, such as "#42", and add each supported
combination under targets. A target entry looks like this fictional example.

```json
{
  "desktop": {
    "os": "Linux",
    "backend": "Vulkan",
    "features": ["physics-2d"],
    "included": ["REQ-TEST-001"],
    "excluded": {
      "REQ-TEST-002": {
        "reason": "The optional importer is disabled",
        "proof": "See the approved build manifest in PR #42"
      }
    }
  }
}
```

Account for every active requirement per target. Include at least one per
target. Reviewers must check the approval, feature set and exclusion evidence.
The offline tool checks their presence and consistency.

## Collect results

Keep the bundle outside the clean checkout. Use a JSON array with one object
per target, requirement and numbered criterion. Include the following fields.

| Field | Value |
|---|---|
| target, id, criterion | Scope key, requirement ID and one-based integer |
| revision | Full lowercase commit SHA of the candidate |
| check | Test name or inspection procedure |
| result | passed, skipped or failed |
| artifact | Relative file under the manifest directory |
| sha256 | Lowercase SHA-256 of that retained file |

Run the gate on the exact candidate with its tracked scope.

```sh
python3 -B scripts/release_report.py --strict --evidence /path/to/evidence.json
```

Exit 0 means the supplied coverage is complete. Exit 1 indicates gaps and
exit 2 indicates invalid inputs. Retain the report, manifest and logs together.
The checksum detects changed bytes. The release reviewer still needs to confirm
the origin of the bundle, the actual target and what each check demonstrates.
Follow the [release process](../process/sdlc.md#47-release) for the other gates.

See the [first release rehearsal](1.0/rehearsal.md) for the support proposal, evidence order and local rollback checks.
