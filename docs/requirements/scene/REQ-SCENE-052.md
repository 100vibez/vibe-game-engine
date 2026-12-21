# REQ-SCENE-052: A game can retry a failed cell in an open world

| Field | Value |
|---|---|
| ID | REQ-SCENE-052 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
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

Windowless tests in `crates/vibe-engine/tests/world_retry.rs` use the switchable reader in `crates/vibe-engine/tests/world_retry/reader.rs` to hold reads, return errors or damaged bytes and serve the original entry again.

- **1–3** — `req_scene_052_one_failure`, `req_scene_052_only_the_named_content` and `req_scene_052_text_has_no_cells` check error persistence, logging, refusal and isolation across layers and worlds.
- **4–5** — `req_scene_052_game_system_retries_before_the_next_check`, `req_scene_052_when_wanted` and `req_scene_052_off_layer` check immediate readiness, the next frame, distance boundaries, absent load points, close before the check and disabled layers.
- **5–7** — `req_scene_052_fresh_attempt` and `req_scene_052_nearest_first` check background reads, ordering, frame budgets, damaged bytes, spawn rollback, error counts, IDs and the final spawn handle.
- **6** — `req_scene_052_dropped_attempt` and `req_scene_052_close_or_disable_during_retry` check removal, layer changes and reopening while a result is delayed.

## Notes

ADR-0143 defines `Worlds::retry_cell` and its return values. [REQ-SCENE-037](REQ-SCENE-037.md) criteria 10–11 and [REQ-SCENE-038](REQ-SCENE-038.md) describe readiness and layer state after a retry. The [REQ-SCENE-039](REQ-SCENE-039.md) loading rules and [REQ-SCENE-041](REQ-SCENE-041.md) memory bounds still apply. Retrying does not replace the pack, reopen the always loaded part or retry a text scene.
