# REQ-ASSET-005: A system can ask whether an asset is loading, loaded or failed

| Field | Value |
|---|---|
| ID | REQ-ASSET-005 |
| Area | Assets |
| Priority | High |
| Status | Proposed |
| Source | Issue #346; decision 10 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

A system SHALL be able to read, for a handle, whether its asset is loading, loaded or failed.

## Rationale

Only the renderer knows what is loaded, and it tells no one. A game cannot show a loading screen, and cannot tell a model that is late from one that is missing.

## Acceptance criteria

1. A resource of the world answers for a handle with one of: loading, loaded, failed.
2. The answer for a handle that an entity got in this frame (REQ-ASSET-003) is never "unknown": it is loading, loaded or failed.
3. The state failed holds the reason as text.
4. When the state is loaded, the same resource gives the data of the asset. When it is not, it gives none.
5. A system can get the handle of a name without an entity, and ask with it.
6. The loading that changes the states is a system in a phase of the frame. The system of the phase `Draw` reads no file.

## Verification

Tests named `req_asset_005_*` in `vibe-engine`, with a `vibe_core::App`, no window and a reader that is given by the test (REQ-ASSET-004). They read the state before and after frames, for a file that is good and for one that is missing. Criterion 6 is an inspection.

## Notes

"Loaded" says that the data is in the store. The copy on the GPU is made by the renderer when it first needs it.

Until REQ-ASSET-009 is done, the loading system waits for the file, so a game sees "loading" only for a short time.
