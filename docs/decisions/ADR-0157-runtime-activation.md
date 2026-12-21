# ADR-0157: Suspending a live branch at a frame boundary

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1214) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-CORE-028](../requirements/core/REQ-CORE-028.md), issue #908 |

## Context

The Archive needs the same lamp handles before and after the player throws
the switch. The game can enter it during Input. Even one frame of light
before the switch is visible. An ordinary change, by contrast, must reach
each system on the same frame, even when there is no physics step.

## Options considered

1. **Remove and spawn again.** This saves memory while a branch is absent.
   Restoring runtime edits, handles, voice positions and game components
   would require keeping a second copy and fixing up references.
2. **Check the ancestry during queries.** This avoids changing component
   storage but visits every lamp each frame, even in a dark room. Different
   systems could observe different parents in one frame.
3. **Keep a local choice and mark effectively inactive entities.** Changing a
   branch moves its members between storage tables. Steady active queries can
   skip entire tables. A game can still find suspended entities by name or ID.

## Decision

Use option 3. Keep the scene loader's existing omission of disabled branches.
Retaining them would allocate components and handles for authored exclusions
in every level. The Archive can instead load an enabled branch and call
`World::start_inactive` during construction, before its first query, on
startup or in the Input system that spawns it. This costs storage for the
lamps the switch needs and preserves their IDs. An omitted branch has no
runtime handle. Play edits retain their existing removal behaviour.

* `World::set_active(entity, on)` queues an ordinary request and returns
  whether the handle is live. Resolve the last applied request per handle
  before the next Input, using the final hierarchy. Ignore stale generations.
  `start_inactive(entity)` returns false for a missing entity or one from a
  previous phase or fixed step. Immediate changes are reported at the next
  boundary too, even when the effective marker already matches. Both operations also have deferred forms on `Commands`.
  Initialize before participation, in the same batch as the spawn.
* `World::is_locally_active` reads the choice. `World::is_active` includes
  ancestry. Missing handles return false. Use the `Active` query filter for
  simulation. Ordinary queries include both groups. The engine owns the
  `Inactive` marker. Never insert or remove it directly.
* New children inherit immediately. Reparenting an existing child schedules
  its branch for the next boundary. Install all local choices before resolving
  descendants, so opposing changes cannot briefly restore a collider.
* Standalone worlds advance with `World::apply_activation`. An app does this
  once before Input. `App::before_input` lets integrations consume
  `World::activation_changes` before game systems. Remove physics handles
  without sending a separation event. Restore the current pose and velocity
  before queries. Rebuild contacts on the next step.
* Hold the audio cursor independently of explicit pause. A held voice still
  occupies a slot. Suspension is not an end. Displacement still ends the
  voice. Process pending requests before releasing the hold.
* Filter rendering inputs before collection. Keep lamp order stable across
  table moves. Leaving the picture discards the object's prior pose just as
  removal does. Global transform updates can still reflect edits while off.

## Consequences

The switch pays for revisiting the affected subtrees and checking ancestors.
Changing many overlapping branches can visit a descendant more than once.
Game systems must choose active-only queries where suspension matters.
A plate must ignore inactive occupants without waiting for an exit event.
Audio already submitted to the device cannot be recalled. The authored
file, pack format and shader interfaces stay unchanged.
