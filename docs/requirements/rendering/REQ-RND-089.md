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

A decal draws nothing of its own: it changes the surfaces in its box (REQ-RND-087). In the Viewport a decal cannot be seen where it covers nothing, and its box cannot be seen at all. Unless the Viewport draws the box, a decal cannot be placed by eye.

## Acceptance criteria

1. The decal is a component of the scene format. A scene with decals is saved and read back with every value of every decal equal. A runtime scene built from it gives the same decals (REQ-SCENE-028). (CPU)
2. The editor creates an entity with a decal from its Create menus, those of the Hierarchy and of the Viewport, next to Empty Entity, Cube, Plane and Sphere. The Inspector shows every field of the decal and changes each one, as one step that can be undone. (CPU)
3. The textures and values of a decal's material are set in the Inspector as those of a `Material` are set. (CPU)
4. When a decal is selected, the Viewport shows the edges of its box and the axis along which it projects. They are not part of the scene, and they are not drawn in a game. (GPU)
5. The tools of the Viewport move, turn and scale a decal as they do any entity. Its box and its picture follow in the next frame of the Viewport. (CPU for the tools, GPU for the picture)
6. In the Hierarchy a decal is a kind of its own. In the order of kinds of REQ-EDITOR-110, criterion 1, it comes right after the probe, and its component is the decal. Its icon is that of a material (`icons::MATERIAL`), in the colour of the token `kind.material`. (CPU)
7. A decal entity has a marker in the Viewport, as a reflection probe does (REQ-EDITOR-149, criterion 5), when the entity itself draws no mesh or sprite (REQ-EDITOR-149, criterion 1) and no descendant of it draws (criterion 2). A decal draws nothing of its own. (CPU)
8. The same scene shows the same decals in the Viewport, in Play in the Viewport, in Play in a window, and in a built game that reads only its packs. Their pictures are those of REQ-RND-087. The packs of the built game hold the textures of the decals' materials. (GPU)

## Verification

- Criterion 1: a test `req_rnd_089_a_scene_keeps_its_decals` in `crates/vibe-engine/tests/`, which saves, reads and builds a scene with decals and compares every value.
- Criteria 2, 3, 5, 6 and 7: tests with `egui_kittest` in the tests of the Hierarchy, the Inspector and the Viewport of `crates/vibe-editor/tests/`, named `req_rnd_089_*`. They cover both Create menus, the kind and its icon, and the marker: a decal alone, a decal on an entity with a mesh, and a decal with a child that draws.
- Criterion 5, the picture: a test on the GPU that moves, turns and scales a decal with the tools and compares the next frame of the Viewport with the picture of the decal at its new place.
- Criterion 4: a test of the Viewport that compares a picture with the decal selected and one without the selection. The picture of the game (`crates/vibe-engine/tests/render_features/decals.rs`) has no lines of the box.
- Criterion 8: one scene with decals, drawn four ways: by the renderer of the Viewport, in Play in the Viewport, in Play in a window, and by a game built from the scene that reads only its packs. The four pictures are compared as the picture tests of REQ-RND-087 compare. A test of the build checks that the packs hold the textures of the decals.

## Notes

When this is built, the decal is added to four lists of other requirements, by the pull request that builds it:

- the Create menus of REQ-EDITOR-010, criterion 3, and of REQ-EDITOR-053, criterion 4;
- the order of kinds and their icons, in REQ-EDITOR-110, criteria 1 and 2;
- the list of entities with markers, in REQ-EDITOR-149, criterion 5.

The name of the component, its fields and their defaults are chosen in the design and listed in the pull request. A decal can share a material with other decals. A material file that many surfaces share (REQ-SCENE-051, proposed) is not required here.

Placing a decal by a click on a surface, so that its box lies against that surface, would make placing faster. It is not part of this requirement.
