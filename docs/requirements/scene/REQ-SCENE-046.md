# REQ-SCENE-046: Two versions of a scene are compared entity by entity into the parts that changed

| Field | Value |
|---|---|
| ID | REQ-SCENE-046 |
| Area | Scene |
| Priority | High |
| Status | Implemented |
| Source | Issue #920, issue #921, issue #922; ADR-0115, steps 1 to 3; ADR-0120 |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

`SceneEdit::between` SHALL compare two versions of a scene by the ids of the entities that the spawner spawns of each, and SHALL give for each entity spawned in both an `EntityEdit` with exactly the parts that differ (name, parent, tags, each of position, rotation and scale, each component set as a JSON merge patch of RFC 7386, each component removed), the entities spawned only after as added, with their data, and the ids of those spawned only before as removed.

## Rationale

A change of the scene in the editor reaches a running game as the values that changed (ADR-0115, option 1.1), so that the game keeps every other value: a body that physics moved keeps its place when its colour changes. The editor's Viewport already compared two versions of a scene for its moves (`SceneRenderer::show`); one comparison serves both.

## Acceptance criteria

1. A changed field of a component gives a merge patch with that field only; a new component comes whole; a component that is gone is in `remove`.
2. Each part of the transform is given only when it changed; the name, the parent (`null` for none) and the tags likewise; an entity whose parts are all the same gives no edit, and the same scene gives no change.
3. An entity that is enabled, or put under an enabled parent, is added; one that is disabled, with its descendants, is removed; an instance of another scene file is removed and added. The added entities come with their data, a parent before the entities under it (REQ-SCENE-048).
4. The edit is written as JSON in the form of ADR-0120, and a part that is left out is read as not changed.
5. `merge_patch` and `apply_merge_patch` follow the examples of RFC 7386.

## Verification

Unit tests `req_scene_046_*` in `crates/vibe-scene/src/edits/tests.rs`. The Viewport's moves use the comparison: the tests of `crates/vibe-engine/src/render/scene_renderer/tests.rs`.

## Notes

The settings of the scene (the ambient light and the fog) are not compared as components of the entity that carries them: they are in the edit's `settings`, whole (REQ-SCENE-049).
