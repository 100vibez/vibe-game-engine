# REQ-SCENE-051: Surfaces linked to one project material follow its saved values

| Field | Value |
|---|---|
| ID | REQ-SCENE-051 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #671, part of #558 |
| Crates | `vibe-scene`, `vibe-assets`, `vibe-engine`, `vibe-editor` |

## Requirement

A scene SHALL resolve an entity's or a placed model mesh's link to a shared project material consistently in the editor, in Play and in a built game.

## Rationale

Copying the plaster fields into twelve walls gives twelve independent values. Even sharing the same picture leaves twelve scales. Models add a second problem. In `crates/vibe-engine/src/render/model.rs` meshes are grouped by material, so a group can include more than the mesh the author picked.

## Acceptance criteria

1. A link survives scene save and reload. With no local changes every material field comes from the shared file. Changing that file alone changes the values it supplies on every linked surface across scenes, including nested scene instances, without resaving those scenes. An identical inline material and a different shared file with identical initial values stay independent.
2. On a model without a whole-entity override, a link to one source mesh covers every primitive of that mesh at every node using it on that placement only. The target is the source mesh, independent of how primitives are grouped by material for drawing. Other meshes keep their imported materials even if they used the same material as the chosen mesh. A link for the whole model alone covers every primitive at every node. The model file and other placements are unchanged. Scenes without links keep their existing primitive, whole-entity and imported behavior under REQ-RND-009 and REQ-SCENE-012.
3. Moving the project as a unit or starting it from another working directory preserves both the material and its pictures, including pictures in another content folder. Neither link may read outside the project. During Viewport Play, a saved shared change, including asset Undo or Redo, updates all loaded users after successful reread without restarting. Stop and scene Undo leave the saved file intact (REQ-EDITOR-290). Play in a Window receives no live notifications under REQ-EDITOR-269. Picture changes still reach them under REQ-ASSET-029. A fresh Play session reads the latest saved values.
4. A rebuilt game with only the packs and no source content gives the same material values, picture content and mesh assignments as loose files. A change to just the material or just one picture reaches the next build. Reusing previous build results gives the same outcome as a clean build. An existing standalone build keeps its original values.
5. On first load a missing or invalid material, missing picture or unresolved mesh target reports the offending reference and reason. The game continues. A failed asset is reported once across users and frames and a failed picture uses the default texture of its kind under REQ-ASSET-008. No unrelated file or mesh is substituted. During Viewport Play a failed reread retains the last good appearance, warns once for that change and recovers on a valid change under REQ-ASSET-029. A build with a broken dependency or unresolved target fails with a diagnostic naming it.
6. Where project moves are supported, moving a material preserves every scene link and moving a picture preserves every use in material files, including files unused by the open scene. Reusing the old name cannot redirect a link. If either edge cannot be tracked safely, the move is refused before changes. The refusal, recovery and history safeguards of REQ-EDITOR-276 apply to both edges.

## Verification

Planned `req_scene_051_*` tests in `crates/vibe-engine/tests/shared_materials.rs` unless indicated otherwise:

- For 1–2 and 4 create two scenes with eight and four linked walls, a nested instance, independent controls and two placements of a model. Use one mesh with two primitives at two visibly separate nodes. Give another mesh the same imported material as one primitive. Check both primitives at both nodes on each placement and the neighbor separately. Compare resolved fields and pictures and sample the interior of each surface under fixed lighting against separate inline and imported controls. Use a patterned picture and change scale and colour in the shared file alone. Include a nested instance with an explicit replacement link and verify it follows only that replacement. Check scene and model bytes and repeat with a whole-model link instead.
- For 3–5 use distinct same-named pictures in different folders, relocate the project, change the working directory and exercise game-side rereads after Save, asset Undo and Redo using the changes reported by the editor tests of REQ-EDITOR-290. Test deletion, corrupt data, an escaping path, a removed mesh and repair. Exercise a legacy inline scene with all six optional fields present and another with omitted fields. Check warning counts, retained values and build errors. Compare clean and incremental packs after each valid edit, run with source folders unavailable and check a retained earlier build.
- For 6 extend the planned REQ-EDITOR-276 move tests in `vibe-editor` when moves are available. Cover open clean and dirty scenes, closed scenes, nested overrides, recovery copies, an unused material, old path reuse, stale Undo and Redo and a failed move. Verify references after reopen, Play and rebuild. Until supported, check that unsafe moves are unavailable or refused.

## Notes

REQ-EDITOR-290 covers authoring. At acceptance reconcile REQ-RND-009 criterion 4 with mesh links, REQ-SCENE-020 instance changes and the imported surfaces of #820 and #1159. A scene instance change and a mesh assignment on one model placement are distinct. Include shared files in the reload contract of REQ-ASSET-029 criterion 6. REQ-EDITOR-269 and REQ-CORE-026 give notification alone. Check transitive dependencies against REQ-ASSET-012, REQ-ASSET-013 and REQ-ASSET-024, REQ-SCENE-030 and REQ-SCENE-031 and REQ-EDITOR-082. Coordinate move coverage with #932 and #1135 before enabling it.

The #671 decision record is a G3 prerequisite to implementation. Decide file format, scene naming, versions and migration, including older readers (REQ-SCENE-016). Paths are legible but can be reused. Stable editor identities need tracking and a way to resolve them in packs. Settle the base for relative picture names and how mesh identity survives reimport. Local exceptions preserve variations but can hide later shared edits. Decide precedence, retained fields, removal and the API there. REQ-SCENE-027 and #462 retain the existing inline text fallback for omitted fields and binary case when all are present. As recorded in #1139, revisit that inline encoding only if measurements on real levels show material loading time justifies a change.
