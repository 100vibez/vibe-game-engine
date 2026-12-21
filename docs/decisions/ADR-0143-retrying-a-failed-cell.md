# ADR-0143: Retrying one failed cell of an open world

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1193) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-SCENE-052](../requirements/scene/REQ-SCENE-052.md), issue #714 |

## Context

A temporary read error can leave a hole in a packed world. The engine keeps
the error so that a damaged entry does not cause a read and a log message
every frame. The game decides when to try again. A cell at one level, x and z
can have separate content in several layers and outside any layer. The same
world can also be opened again with a different request.

## Options considered

1. **One method with an optional layer.** A game can pass the same three
   values it kept when it found the failure. It must pass an explicit
   `None` even in a world without layers.
2. **Two methods, `retry_cell` and `retry_layer_cell`.** These mirror the
   distinction between `Worlds::cells` and `Worlds::layer_cells`. The common
   case has one fewer argument. A game handling both kinds of failure must
   branch on the layer to choose a method, even though the operation and
   the possible answers are identical.

Either interface could return a new enum with `Cleared`, `NotFailed` and
`NoContent` instead of a boolean on success. That would save a lookup for
callers diagnosing a refusal. Criterion 2 needs only an immediate answer
to whether the request took effect. Keep that answer a boolean and let
callers that need more detail use the existing cell queries.

## Decision

Choose one method on `Worlds` in `vibe-engine`:

```rust,ignore
pub fn retry_cell(
    &mut self,
    world: WorldRequest,
    cell: Cell,
    layer: Option<&str>,
) -> Result<bool, SceneError>
```

Check the opening first. Unless its state is `Open`, return
`SceneError::WorldNotOpen`. Resolve a supplied name within that opening,
returning `SceneError::NoSuchLayer` for an unknown name, as for turning
a layer on. `None` selects only the content outside layers. Both errors
are negative answers under criterion 3 and change nothing.

Widen the documentation and message of the public `SceneError::WorldNotOpen`
in `vibe-scene` to cover operations on a closed or otherwise unopened world.
The current message assumes a layer operation even when no layer was named.
The variant stays the same, but callers that display its text will see a
different message.

Return `Ok(false)` without changing anything if that content is absent
or is in any state other than `Failed`. A world opened from text has no
packed cells. For a failure, clear the error, set just that part to
`NotLoaded` and return `Ok(true)` immediately. This consumes one failure.
It neither starts a read nor promises that the cell will load.

Mark the opening as awaiting the next check of load points, so that
`Worlds::is_ready` returns false even for a retry in an off layer. Mark the
selected layer unseen if it is on. An enabled layer then reports `Loading` and a
disabled one still reports `Off`. Clear the mark on the opening when
`keep_near` checks its cells before game systems. Multiple requests for
different failures share this check. Closing the opening discards its marks.

## Consequences

The usual distance and layer rules determine which cells start fresh reads.
The existing read IDs, nearest-first ordering, frame budget and rollback
apply without a second queue or changes to the pack. A new failure can be
retried immediately. Games that never ask keep the existing behaviour.

The caller cannot distinguish absent content from a cell that no longer
needs a retry by the boolean alone. It can inspect `cells` or `layer_cells`
if it needs that distinction. A game that needs the old error for diagnostics
must keep it before asking. Readiness now depends on a pending check even
when no read is in flight.

Update the descriptions of `Worlds` and `CellState::Failed` that say a
failure lasts until close. Reconcile REQ-SCENE-037 criteria 10–11 and its
no-retry note, and the layer and readiness notes of REQ-SCENE-038, with
the explicit retry exception in the implementation pull request for #714.
