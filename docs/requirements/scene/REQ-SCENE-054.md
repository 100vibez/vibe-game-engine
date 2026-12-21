# REQ-SCENE-054: Removing units shares the frame budget with loading

| Field | Value |
|---|---|
| ID | REQ-SCENE-054 |
| Area | Scene |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #713, [removal measurements](https://github.com/100vibez/vibe-game-engine/issues/713#issuecomment-7894293803), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/713#issuecomment-7897073864) |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

The engine SHALL share the placement budget with removal of whole units when a packed cell goes out of range, a packed world closes or a game explicitly chooses gradual removal of a loaded scene from a pack.

## Rationale

After placing units, the engine can still remove several entire cells in one frame. In the release measurement on #713, closing four cells and one always-loaded entity took a median 3.215 ms for removal alone. Removing two cells during placement added a median 1.534 ms over the allowance after deducting the excess from placement alone. No sampled frame missed 60 Hz.

For ordinary scenes of 3,120 entities, removal plus positive paired increases in physics cleanup, extraction pruning and renderer object updates exceeded 2 ms once in 30 runs after foreground loading and 29 times in 30 after background loading. Those extra costs fall outside the allowance. The evidence supports offering a choice while keeping the immediate calls that games rely on (REQ-SCENE-025 and the decision recorded in REQ-SCENE-044).

## Acceptance criteria

1. Before game systems run, act on the preceding frame's requests and check the removal distance of REQ-SCENE-037 for resident and loading cells, including enabled layers. Stop placement into unwanted parts and closing worlds before placing another unit. Discard late reads. After placement, a world that just opened still requests its wanted cells in that frame.
2. Placement under REQ-SCENE-039 and REQ-SCENE-044 and gradual removal share one `WorldLoadSettings::budget` across worlds and scenes, read each frame. Count elapsed main-thread unit work including spawn and ID bookkeeping. Finish the current unit even on overrun. Start no further unit once the allowance is used. If work is ready, do at least one unit, exactly one at zero budget.
3. While both kinds of work stay ready, alternate units across frame boundaries, starting with removal when both first become ready. Otherwise use the remaining allowance for the ready kind. Keep placement order. Serve eligible removals by the frame the engine first acts on the request or detects the cell beyond or at removal distance. Within a frame serve scene requests in request order, then worlds in opening order and cells in header order. Repeated requests keep their place.
4. Remove the surviving members of each original placement unit together, including joined roots and their children (REQ-SCENE-034, 039, 040 and 044). Moving a member does not change its unit. Skip members already gone. Preserve foreign children by detaching them, and preserve other spawns and entities created by the game. Remove dependants before the always-loaded parents or targets they need.
5. Before systems run in the frame that removes a unit, its members disappear from queries, the spawn and ID map together. Remaining units stay live and visible to systems, physics and extraction. The next physics step and next extraction reflect the removal. A surviving spawn handle lists only remaining members and becomes invalid when the spawn ends. Existing IDs retain duplicate protection.
6. In an open world a cell reports removal in progress from the distance check until the last unit leaves, then `NotLoaded`. An unwanted cell being removed does not hold up readiness or its enabled layer. With no other work the world is ready and that layer is `Loaded`. A failed cell retains its error.
7. Finish removing the entire cell even if a load point returns. While the cell is wanted again, the world is unready and the affected enabled layer reports `Loading`, including the frame that removes the last unit. In the next frame check the current load points and layer. Request a fresh copy only if still wanted under the load distance rule. A point in the margin alone does not qualify.
8. Closing a packed world may span frames, including a close during opening. Stop new reads, finish removing all cells, then remove the always-loaded part. While closing, the world reports closing, is unready and counts as not open for cell and layer access and retries. Games can still query surviving entities but cannot inspect individual cell progress through the closing world. The last unit makes it `Closed`. Empty removals complete immediately.
9. When a packed world close is followed by an open of the same pack entry, even in one frame, the new request stays `Waiting` without reading or placing until the first frame after the old opening reports `Closed`. Closing the waiting request cancels it. A new opening inherits no previous work. Text worlds still close and reopen in request order in one frame.
10. A game can opt into gradual removal of one fully loaded scene from a pack, whether loaded in the foreground or background. Decide at the call using the current scene state and earlier removal requests. Return refusal immediately if an immediate or gradual removal of that request is already queued, even in the same frame. Also refuse other states and other sources. A refusal changes nothing. Otherwise return acceptance immediately. From the next request phase the scene reports removal in progress and leaves `Scenes::loaded`. It reports `Removed` when the last unit leaves, immediately if empty.
11. Refuse a later additive load or background change to the same scene pack entry while gradual removal is pending, including requests made later in the same frame. Decide in request order before consuming the budget, even if the old scene could finish that frame. The new request reports failure with the reason once and adds nothing. After `Removed` a new request proceeds normally. A different entry still follows ordinary duplicate-ID checks against the IDs present when it spawns.
12. Ordinary `Scenes::remove` still finishes removal in the next request phase, including any remaining units of a gradual removal. An immediate remove followed by a load can still reuse the IDs in that phase. A successful scene change clears remaining units of the scenes it replaces at the atomic handover. A failed change leaves independent removals running. Turning a layer off still clears its remaining content before the next game systems. No queued removal can affect a later spawn.

## Verification

Windowless tests named `req_scene_054_*` in `crates/vibe-engine/tests/removal_budget.rs` unless noted below. The design is in ADR-0160.

| Criteria | Checks |
|---|---|
| 1 | `world_loading.rs` checks a gated read, departure during placement and requests on opening under REQ-SCENE-039. `world_retry.rs` checks dropped attempts and failures under REQ-SCENE-052. |
| 2 | `the_world_waits_only_if_the_point_returns` counts five units down to zero. `the_margin_does_not_restart_a_read` changes the allowance. The internal `charge_id_cleanup_before_testing_the_allowance` in `open_worlds/loading.rs` checks exact and overrun boundaries with a controlled clock. |
| 3 | `alternate_and_keep_removal_order_across_frames` checks 16 turns across a scene and two worlds with ready background work. |
| 4–5 | `original_units_survive_reparenting` covers both load paths, joined roots, a missing child and a foreign child. Check IDs and handle membership in the five-unit test. `each_fixed_step_sees_the_remaining_colliders` checks physics. `extract_only_surviving_units` in `render/extraction/tests.rs` checks the next extraction without a GPU. |
| 6–7 | The five-unit and margin tests check return, fresh IDs and read counts. `layer_off_finishes_its_removal_and_can_load_fresh` checks both layers. The tests in `world_retry/removal.rs` check a retained error and the returning layer on the final removal frame. |
| 8–9 | `close_four_cells_then_their_parent`, `close_before_reopening`, the close during opening in `world_loading.rs` and the immediate text control in `world_layers_text.rs`. |
| 10–11 | `only_a_loaded_packed_scene_accepts_one_request`, `request_order_controls_reload_before_spending_the_budget`, `empty_removal_takes_no_turn_and_only_live_ids_still_conflict` and both `gradual_removal_refuses_a_background_read_without_cancelling_it` and `one_error_per_refused_reload` in `scene_in_background_ends.rs`. |
| 12 | Immediate removal followed by load, `failed_immediate_spawn_restores_the_draining_ids`, `a_successful_change_clears_the_rest_of_a_scene` and the two-layer test. |

Repeat the paired release measurement on #713 as supporting evidence. Report placement, removal, physics cleanup, renderer updates and full frames separately. The default 2 ms allowance is a scheduling rule. One large unit can still overrun it.

## Notes

A packed world waits for the previous opening to close before reopening. Do not reload the same scene until gradual removal reports `Removed`.

REQ-SCENE-037, 039, 044, 025 and 045 now account for shared work, voluntary removal and handover. REQ-SCENE-038 criterion 5 stays tied to wanted cells. A closing world rejects retries (REQ-SCENE-052). A dropped attempt releases all its IDs when removal completes. The first world of REQ-SCENE-053 follows the same close rule.

Layer switch-off, atomic handover, immediate scene removal, failure rollback and direct `SceneSpawner::despawn` stay outside the allowance. The measurement covered fixed colliders, one resident shared model and one offscreen machine.
