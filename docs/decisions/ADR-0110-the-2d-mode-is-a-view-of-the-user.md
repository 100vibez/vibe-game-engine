# ADR-0110: The 2D mode of a scene is a view of the user, kept with the project's saved state

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#886) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | [REQ-EDITOR-148](../requirements/editor/REQ-EDITOR-148.md). Issue #855. Replaces decision A of [ADR-0080](ADR-0080-the-2d-mode-of-the-viewport.md) |

## Context

ADR-0080 kept the mode of the viewport (3D or 2D) in the `metadata` of the scene file (option A), so that a level made in 2D opens in 2D for everyone. A switch therefore marked the scene as changed. The second user review (#855, item 6) found that a user who only looks at a scene in 2D is asked to save it, and that the save writes a change that the user did not make to the level: a view is a setting of the user, as hiding and locking are (ADR-0053), not a change of the scene. Shipped editors keep the view of a scene with the user's own state of the project, not in the scene.

The options of ADR-0080 still stand. Option B (a file per user in `.vibe/Saved`) was set aside because a fresh clone opens every 2D level in 3D.

## Decision

**Option B, with the scene's file as the start.**

- A switch is kept with the open scene and in `scene_views.json` in the project's `.vibe/Saved` folder, by the path of the scene in the project. It does not mark the scene as changed and does not change the scene's document.
- When a scene opens, its mode is the one kept for it; a scene with none kept opens in the mode that its file names (`"editor_view": "2d"` in its `metadata`, as ADR-0080 wrote it), and else in 3D. A file that names the mode is therefore still how a template or a team says that a level is 2D; the editor no longer writes it.
- An untitled scene keeps its mode in memory; once it is saved to a file in the project, the mode is kept for that file.

## Consequences

- Looking at a scene in 2D never asks for a save, and a diff of a scene never shows a switch.
- Scenes that ADR-0080 marked as 2D keep opening in 2D; a user who switches one to 3D keeps 3D for that scene, and the file is not changed.
- Two users can see one scene in different modes.
