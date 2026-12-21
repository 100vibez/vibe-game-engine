# REQ-SCENE-052: A game can retry a failed cell in an open world

| Field | Value |
|---|---|
| ID | REQ-SCENE-052 |
| Area | Scene |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #714, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/714#issuecomment-7897067484) |
| Crates | `vibe-engine` |

## Requirement

The engine SHALL let the game clear one cell's failure so that the cell can load again when wanted, without closing the world.

## Rationale

A read can fail temporarily. Today a failed cell stays empty until the world closes, even if its layer is turned off and on. In `crates/vibe-engine/src/open_worlds/cells.rs`, `keep_near` skips failed cells. Letting the game decide when to try again avoids repeatedly reading a damaged entry or logging the same failure every frame.

## Acceptance criteria

1. A game system can ask to retry one failed cell of an open packed world. It identifies the opening of the world, the cell (level, x and z), and either no layer or one named layer. Only that content is affected, even when other layers or worlds have the same cell coordinates.
2. Until asked, a failed cell keeps its error. Time, leaving and returning to range, and switching a layer off and on cause no new attempt or log entry. The game may ask once per failure, with no delay or limit on successive failures. The caller learns immediately whether the request took effect.
3. A request takes effect only for `Failed`. A missing cell or layer, a world that is not open, a text world and every other cell state give a negative answer without changing anything. This includes a second request before another failure.
4. On success of the request the error clears and the cell is immediately `NotLoaded`. The request itself reads and spawns nothing. Until the engine next checks the cells (once a frame, before game systems), `Worlds::is_ready` is false and an affected layer that is on reports `Loading`. An off layer stays `Off`.
5. At that check the normal rules apply. A cell inside the load distance with its layer on, or with no layer, starts one fresh read and reports `Loading`. A cell outside that distance (including exactly at it or in the removal margin), without a load point or in an off layer stays `NotLoaded` without holding up readiness. It loads when first wanted, without another request. Closing the world before the check discards the request.
6. A retry follows the usual nearest-first order, background reading, frame budget and removal rules. A dropped attempt leaves no units or IDs and a late result cannot affect a later load or reopening. On success the last unit makes the cell `Loaded` with one spawn. Readiness and layer state follow the ordinary rules again.
7. On read, validation or spawn failure, all units and IDs of that attempt are gone, the cell is `Failed` with the new error and that failure is logged once. A failed cell alone keeps neither the world nor its enabled layer waiting.

## Verification

Planned windowless tests in `crates/vibe-engine/tests/world_retry.rs`, each for content without a layer and for a named layer, using small packs. Follow the tests in `world_loading.rs` and `world_layers_on.rs` for holding reads and `open_world.rs` for counting log entries. The gate in `town_pack/yard.rs` only holds reads. Add a test reader that can fail a selected entry, return damaged bytes or serve its original content on demand.

- **1–3** — `req_scene_052_one_failure`: fail one entry, count reads and error logs across frames, travel and layer switches. Check immediate answers for duplicate, missing, stale and inapplicable requests. Compare other cells, layers at the same coordinates and a second open world.
- **4–5** — `req_scene_052_when_wanted`: check cell, layer and world before the next frame, during a held read and after release. Move the load point before the check, test both distance boundaries, remove the point, disable and re-enable a layer, and close before the check.
- **5–7** — `req_scene_052_fresh_attempt`: fail a read, return invalid bytes, then supply the original entry on successive requests. Count one error per failure. Check read order and thread, one unit per frame at zero budget, final handle, IDs and readiness. Separately force a later unit to fail spawning as in `world_parts.rs` and check rollback and another attempt.
- **6** — `req_scene_052_dropped_attempt`: leave removal range, switch off a layer or close during a held retry. Deliver the stale result after a new load was requested. Check entities and IDs also when dropped after the first unit.

## Notes

Before implementation, reconcile [REQ-SCENE-037](REQ-SCENE-037.md) criteria 10–11 and its no-retry note, and the layer and readiness notes of [REQ-SCENE-038](REQ-SCENE-038.md). Retain [REQ-SCENE-039](REQ-SCENE-039.md) loading rules and [REQ-SCENE-041](REQ-SCENE-041.md) memory bounds. Retrying does not replace the pack, reopen the always loaded part or retry a text scene. Design review determines the public interface and how to distinguish refusal reasons. Implementation must update the descriptions of `Worlds` and `CellState::Failed` that rule out retries.
