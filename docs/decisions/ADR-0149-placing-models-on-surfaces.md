# ADR-0149: Placing models on surfaces in the viewport

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1205) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-EDITOR-279](../requirements/editor/REQ-EDITOR-279.md), issue #674 |

## Context

A lamp needs to land on a wall even if the wall is locked. Its origin is the
point to place. The editor knows the mesh triangles it uses for picking. In
Play the game may have moved them since the scene was saved or the displayed
frame was drawn.

## Options

1. Read depth and normals from the rendered picture. This would require new
   data from the game and a way to see past the objects being moved. Shading
   normals can also differ from the face that should support a lamp.
2. Keep the triangle from the existing ray test. Choose the visible meshes
   separately for placement. In Play ask for the places as a click does.
   This also works without a GPU and keeps the existing rules for back faces.

## Decision

Use option 2. Take the nearest hit, with later entities first on ties.
Transform the face normal by the inverse transpose and face it towards the
camera. Turn the starting +Y or +Z onto it by the shortest arc. At exactly
opposite directions choose a perpendicular axis. Keep the choice in the
session, initially Off. Store the rotation in the same command as the drop.

Latch Shift and the alignment at the start of a 3D Move drag outside Play.
Exclude the selected roots and their descendants. Refuse the whole drag if a
root's parent matrix cannot be inverted. Recompute from the starting transforms
on every movement. Only the lead turns. Pass its translation through the usual
group drag so the other roots move the same distance in world space.

During Play keep the ray of the displayed frame, model path, active tab,
alignment and release time. Use the existing AskPlaces exchange (REQ-CORE-027).
Waiting for the answer can place a model on a moving surface at its newer
position. Reusing the last selection report would miss unselected surfaces.
The game always sends one immediate answer per request in channel order, so
count successful requests and replies together for both picks and drops.
Discard obsolete replies even when a newer operation is waiting. Cancel a
pending drop on replacement, tab change, Stop or two seconds without a reply.
Check elapsed time when the editor receives the reply. Restart Scene replaces
the active scene's spawn, so discard its outstanding drop too.
Changing input ownership after release leaves the request valid.

## Consequences

The editor repeats the mesh test during a Shift drag. Large meshes can make
this more expensive than an axis drag. A nonuniform parent scale can shear
a turned child. The origin may leave the model partly inside a wall.
There is no scene format or channel change. If the game ever skips, combines
or reorders replies, both sides will need explicit request identifiers.
