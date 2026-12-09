# REQ-ASSET-008: An asset that fails is reported once and is not read again

| Field | Value |
|---|---|
| ID | REQ-ASSET-008 |
| Area | Assets |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #346; decision 10 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

The engine SHALL report the failure of an asset once, with its name and the reason, and SHALL not read the asset again.

## Rationale

The renderer does this today for the files it loads: it writes one line to the log and remembers the failure. The behaviour is kept when loading moves out of the renderer, and it is stated so that it is not lost.

## Acceptance criteria

1. A file that is missing, cannot be read or cannot be decoded sets its asset to failed. The program goes on.
2. One line is written to the log for the asset, with the name and the reason. It is written once, however many entities use the asset and however many frames pass.
3. A failed asset is not read again while the program runs.
4. An entity whose model failed is not drawn. Other entities are drawn.
5. A texture that failed is replaced by the default texture of its kind, and the entity is drawn.

## Verification

Tests named `req_asset_008_*` in `vibe-engine`, with a reader that counts and that fails for a name. Criterion 2 is tested by counting the events of REQ-ASSET-006 and by an inspection of the log. Criteria 4 and 5 are tested on the list of what the renderer collects.

## Notes

Loading a changed file again while the game runs is not decided (ADR-0013, "Not decided here"). When it comes, it is the one way for a failed asset to be read again.
