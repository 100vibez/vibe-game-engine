# REQ-ASSET-006: An event says when an asset is loaded or failed

| Field | Value |
|---|---|
| ID | REQ-ASSET-006 |
| Area | Assets |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #346; decision 10 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

The engine SHALL send an event when an asset becomes loaded and when an asset fails.

## Rationale

A system that waits for an asset would have to ask in every frame. Rule 5 of ADR-0012 asks that a reader reads what changed.

## Acceptance criteria

1. When an asset becomes loaded, one event is sent with its handle and its name.
2. When an asset fails, one event is sent with its handle, its name and the reason.
3. Each change of state gives one event, however many entities use the asset.
4. A system that runs after the loading system reads the event in the same frame. When it reads the event, the state of REQ-ASSET-005 is already the new one.
5. A frame in which no state changed sends no event.

## Verification

Tests named `req_asset_006_*` in `vibe-engine`, with a system that collects the events of each frame.
