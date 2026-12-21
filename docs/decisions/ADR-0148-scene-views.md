# ADR-0148: Keep both viewport cameras beside the mode of each scene

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1207) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-EDITOR-282](../requirements/editor/REQ-EDITOR-282.md), issue #748. Extends [ADR-0110](ADR-0110-the-2d-mode-is-a-view-of-the-user.md) |

## Context

A tab can have a 3D orbit and a 2D view of the plane. An editor that knows
only the mode must still be able to read it. Its reader expects a map from
paths to strings in `scenes` and ignores other fields.

## Options considered

- Replacing each mode string with an object would break the old reader.
- A second file would need a separate write and a second set of paths to
  reconcile on a rename.
- Two optional maps in the same file let older editors read the modes and
  let a damaged camera be skipped independently of the rest.

## Decision

Use the third option in `.vibe/Saved/scene_views.json`. All three maps use
the same project-relative scene paths. An absent entry means a first visit
in that mode. For example, after looking straight down in 3D and then
panning in 2D, a file can contain:

```json
{
  "scenes": { "Content/Level.vscene": "2d" },
  "orbit": {
    "Content/Level.vscene": {
      "target": [0, 0, 0], "distance": 10, "yaw": 0, "pitch": 1.5707964,
      "projection": "Orthographic"
    }
  },
  "plane": { "Content/Level.vscene": { "centre": [2, 1], "height": 8 } }
}
```

The orbit stores world coordinates, distance in scene units and angles
in radians. Projection is `Perspective` or `Orthographic`. Axis labels
follow from orientation and projection as they do on screen. The plane
stores X and Y and the visible height in scene units. Validate each
camera separately against REQ-EDITOR-282 criteria 1 and 8. Flight speed
belongs to the session.

## Consequences

The editor reads the file once on opening a project. Saving a visited
scene's view records its mode too, including 3D, so the kept mode takes
precedence over a later change to `editor_view`. A tab keeps both
views in memory, including while untitled. Saving to a project file
replaces that path's views. An older editor can discard both maps if
it rewrites the file. The next visit then uses the mode alone.

When [asset moves](ADR-0142-moving-an-asset-and-its-references.md) are
available, their writer must rekey both maps with the mode and update
the loaded state. Only the effective mode participates in conflicts.
