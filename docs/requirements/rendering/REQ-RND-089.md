# REQ-RND-089: A decal is an entity of a scene, placed, turned and scaled in the editor like any other

| Field | Value |
|---|---|
| ID | REQ-RND-089 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #818 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-editor` |

## Requirement

A decal SHALL be a component of an entity that a scene stores and that the editor creates, shows and changes like the other components, so that a level places its decals in the editor and a game draws them as the editor shows them.

## Rationale

The issue asks for decals "placed and scaled in the editor like any entity". A level has many of them, and they are placed by eye against the walls and floors that they mark. A decal that only code can make does not serve the demo's levels, which are scenes made in the editor (#795).

A decal draws nothing of its own: it changes the surfaces in its box (REQ-RND-087). In the Viewport a selected decal cannot be seen where it covers nothing, and its box cannot be seen at all. Unless the Viewport draws the box, a decal cannot be placed by eye.

## Acceptance criteria

1. The decal is a component of the scene format. A scene with decals is saved and read back with every value of every decal equal. A runtime scene built from it gives the same decals (REQ-SCENE-028).
2. The editor creates an entity with a decal from its Create menus, next to Empty Entity, Cube, Plane and Sphere. The Inspector shows every field of the decal and changes each one, as one step that can be undone.
3. The textures and values of a decal's material are set in the Inspector as those of a `Material` are set.
4. When a decal is selected, the Viewport shows the edges of its box and the axis along which it projects. They are not part of the scene, and they are not drawn in a game.
5. The tools of the Viewport move, turn and scale a decal as they do any entity. Its box and its picture follow in the next frame of the Viewport.
6. The Hierarchy shows a decal with a kind and an icon of its own (REQ-EDITOR-110).
7. The same scene shows the same decals in the Viewport, in Play in the Viewport, in Play in a window, and in a built game: their pictures are those of REQ-RND-087.

## Verification

- Criterion 1: a test `req_rnd_089_a_scene_keeps_its_decals` in `crates/vibe-engine/tests/`, which saves, reads and builds a scene with decals and compares every value.
- Criteria 2, 3, 5 and 6: tests with `egui_kittest` in the tests of the Hierarchy, the Inspector and the Viewport of `crates/vibe-editor/tests/`, named `req_rnd_089_*`.
- Criterion 4: a test of the Viewport that compares a picture with the decal selected and one without the selection. The picture of the game (`crates/vibe-engine/tests/render_features/decals.rs`) has no lines of the box.
- Criterion 7: one picture of a scene with decals, drawn by the renderer of the Viewport and by that of a built game, compared as the picture tests of REQ-RND-087 compare.

## Notes

The rules for markers say that only an entity that draws nothing has a marker (REQ-EDITOR-149). Whether a decal is such an entity is left to the pull request that builds it, and is listed there for the maintainer.

The name of the component, its fields and their defaults are chosen in the design and listed in the pull request. A decal can share a material with other decals. A material file that many surfaces share (REQ-SCENE-051, proposed) is not required here.

Placing a decal by a click on a surface, so that its box lies against that surface, would make placing faster. It is not part of this requirement.
