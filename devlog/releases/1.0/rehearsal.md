# Rehearsing a first stable release

This proposal keeps the [scope](scope.json) pending until the release owner
reviews the distribution, targets and requirement dispositions. The existing
[Pages procedure](../../process/docs-delivery.md) handles development previews.

## Support decisions for review

| Decision | Proposal | Evidence before approval |
|---|---|---|
| Distribution | Start with a tagged source checkout and its lockfile | Install into an empty directory, launch a packaged game and retain its licenses |
| Desktop | Qualify Linux with Vulkan first and collect a separate macOS Metal run | Exercise the editor, rendering, input, audio and packaged launches on each proposed machine |
| Other targets | Keep Windows experimental and web and mobile outside the initial support promise | Review each exclusion against the delivered build and record the reason |
| Rust | Record the exact stable compiler used for the candidate | Build a consumer outside the workspace with default features and again with 2D physics |
| Public API | Review the umbrella exports, macros, optional physics integration and all reachable public types | Diff the generated API against the previous candidate and list migrations for removals |
| Saved data | Keep a backup before migration and test the previous editor with the original copy | Open, save and reopen representative projects and scenes. Check asset paths, packed content and the editor game protocol |

The [platform guide](../../../docs/getting-started/specs.md#platforms) describes
current coverage. An available graphics backend alone cannot establish support.
Before freezing the contract, agree on the minimum compiler, feature combinations,
format compatibility window and deprecation period.

## Evidence order

1. Run the [coverage report](../README.md) on the proposed revision. Review
   every active requirement for every target. Keep the queue blocked for
   missing scope, missing results or unsupported exclusions.
2. Check [REQ-RND-019](../../../docs/requirements/rendering/REQ-RND-019.md)
   criteria 5 and 9 first. Retain the isolated lighting comparisons and a
   reference for each measured frame of the motion test. The recorded partial
   results do not meet those criteria.
3. Exercise the [first project](../../../docs/getting-started/first-project.md),
   [packaging](../../../docs/shipping/package.md) and
   [migration](../../../docs/shipping/migrate.md) journeys on each included
   target. Keep the actual output, inspector notes and digests beside the
   evidence manifest. Review third-party license obligations for each artifact.

## Local switch and rollback

Run these commands from a clean checkout after installing the locked site
dependencies. Use an evidence bundle outside the repository. Staging runs the
strict report first, then builds both collections and fresh API documentation.
An incomplete gate exits before creating a version.

```sh
(cd tools/docs-site && npm ci)
python3 -B scripts/test_docs_rehearsal.py
python3 -B scripts/docs_rehearsal.py stage --evidence /path/to/evidence.json
```

Record the printed version and manifest SHA-256 separately. A version directory
can be written once. Review the rendered pages, indexes, revision and license
before switching. The following example assumes both versions have already
passed their gates and the digests have been recorded.

```sh
python3 -B scripts/docs_rehearsal.py switch 1.0.1 "$NEW_DIGEST"
python3 -B scripts/docs_rehearsal.py switch 1.0.0 "$PREVIOUS_DIGEST"
```

Both commands recheck the complete inventory before atomically replacing
`target/docs-rehearsal/stable.json`. This file models the selected version
locally. The commands never change Pages or create tags. The fixture tests
exercise an upgrade and restore before two real versions exist.

## First publication

The release owner must resolve the [release branch setup](../../process/sdlc.md#47-release)
before publishing. Bootstrap main from the reviewed base, protect it, and
enable the intended release merge method. If main is created directly at the
candidate there is no remaining diff for an initial release PR. Record that
bootstrap decision explicitly. Rebuild and recheck the final commit whenever
its SHA changes, including after a merge.

Before authorizing a tag, compare the candidate revision across the source
archive, packages, release notes, checksums, documentation, API and evidence.
Store the verified release outside expiring CI artifacts. Test the final public
URLs and a fresh installation, then switch the production pointer only after
approval. Keep the prior complete package available for rollback.
