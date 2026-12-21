# ADR-0160: Share the placement budget with removal of whole units

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1216) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | REQ-SCENE-054, REQ-SCENE-025, REQ-SCENE-037, REQ-SCENE-039, REQ-SCENE-044 and REQ-SCENE-045. Issue #713 |

## Context

[Closing a packed world](https://github.com/100vibez/vibe-game-engine/issues/713#issuecomment-7894293803) took over 3 ms on one machine even though placement has a 2 ms budget. Removing complete cells after placement could spend that allowance twice. A game can move an entity or change its parent after placement. Reconstructing the units from the live hierarchy would split groups that refer to each other.

## Decision

Keep the original members of each unit under its spawn handle. Packed scenes loaded in one frame use the same groups as background loads. The pack already records which roots belong together. Its format stays the same.

`SceneSpawner::has_units` checks for pending bookkeeping without walking the spawn. `SceneSpawner::despawn_last_unit` pops the last group, detaches children outside it and removes the surviving members and their ID entries. Its return value says whether more units remain. An empty spawn needs only its handle retired. Direct `despawn` still takes the whole spawn. Handles keep their original identity until the last unit leaves.

In Input, act on scene requests in order, then on world requests. Stop placing unwanted parts before taking completed reads. Append newly eligible removals to one queue in scene request order, then world opening order, then cell header order. Queue the always loaded part last. Use handles to distinguish old work from new spawns. Alternate removal and placement across frames while both are ready. Removal takes the first turn. Finish each unit including ID cleanup before checking elapsed time. Check for new reads after placement so newly opened worlds request cells immediately.

- A cell in `CellState::Removing` finishes draining even if a point returns. Only renewed demand holds readiness. Check the load distance again in the frame after the last unit leaves.
- A packed world in `WorldState::Closing` disappears from cell and layer access. Reopening its normalized pack entry waits until the frame after `Closed`. Closing the waiting request cancels it. Text worlds keep immediate request order.
- `Scenes::remove_gradually` accepts a fully loaded packed scene once. The request enters `SceneState::Removing(handle)` at dispatch. Additive loads and background changes to the same entry fail until `Removed`. A game can already wait for that state. Immediate removal or a successful handover clears the remainder. For immediate scene changes the engine temporarily releases the remaining IDs of draining scenes during dispatch. A failed spawn restores those IDs so their removals continue normally.

## Alternatives and consequences

A separate time slice for teardown would still allow combined work to exceed the configured budget. Keeping a whole cell until every unit fits could prevent progress indefinitely. Hiding a part immediately would make handle membership disagree with live physics and rendering. Instead, ordinary queries see all surviving units. Games that switch scenes atomically can keep using the existing immediate calls.

The spawn retains unit boundaries and links to external parents. This costs storage per unit. Exhaustive matches must handle the three new states. One large unit can still overrun. The allowance excludes background reads, subsequent physics and extraction, rollback, layer switch-off and immediate operations.
