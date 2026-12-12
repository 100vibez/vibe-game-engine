# REQ-SCENE-011: The editor stores the path of a model relative to the project folder

| Field | Value |
|---|---|
| ID | REQ-SCENE-011 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #46; `create_mesh_entity` in `crates/vibe-editor/src/commands/asset.rs` |
| Crates | `vibe-editor` |

## Requirement

The path that the editor writes for a model file in a scene SHALL be relative to the folder of the open project (the folder that holds the project file) and SHALL use `/` between its parts.

## Rationale

`create_mesh_entity` writes `asset_path.to_string_lossy()`. The path comes from the Assets pane (`drop_asset` in `crates/vibe-editor/src/shell/viewport/mod.rs`), which holds the full path of each file. A saved scene therefore names a location on the machine of its author, such as `/home/ann/games/demo/Content/Models/robot.glb`. The scene does not work after the project is moved, cloned or built on another machine. `docs/editor/asset-browser.md` lists this as a known limitation.

The engine passes the text of `MeshSource::Asset` to the file system as it is (`load_model` in `crates/vibe-engine/src/render/mesh_cache.rs`), so a relative path is relative to the working directory. A path relative to the project folder is found by a game that is started in the project folder, with no change to the engine.

## Acceptance criteria

1. In a project at `<root>`, `EditorSession::add_model` for `<root>/Content/Models/robot.glb` writes the path `Content/Models/robot.glb`.
2. The written path has no drive letter, no leading `/`, no `..` part and no `\`.
3. The same scene, saved in a copy of the project at another location, names the same path.
4. `add_model` for a file that is not inside the project folder, or with no project open, adds no entity, and a notice says why.
5. The name of the entity is still the file name without its extension (REQ-EDITOR-030).

## Verification

Tests named `req_scene_011_*` in `crates/vibe-editor/tests/scene_format.rs`. They drive an `EditorSession` without a window on a project in a temporary directory and read the component from the scene document. The path of the model is built with the separator of the platform that runs the test. For criterion 3, two projects at two locations give the same component.

## Notes

Depends on REQ-SCENE-010 for the shape of the component.

Alternatives considered:

- A path relative to the content folder (`Models/robot.glb`). A project can have several content folders (`content_dirs` in `crates/vibe-assets/src/project/paths.rs`), so the path would not say which one, and the engine would need to know the content folders to open the file.
- The id of the asset from the asset registry (the `.vmeta` files). It survives renaming and moving the file. The engine does not read the registry today, and `MeshSource::Asset` holds a path. It can replace this requirement when the runtime gets an asset system.
- A path relative to the scene file. The engine would have to resolve it against the location of the scene, which `scene_embedded` and `scene_document` of `Game` do not have.

The texture fields of `Material` also hold paths. The editor does not write them today; when it does, the same rule should apply.

The existing test `req_editor_030_a_model_is_added_as_one_step_but_not_during_play` calls `add_model` with a relative path; criterion 4 changes what it has to set up.

Changed by REQ-ASSET-015: the requirement named the project file `vibe.project.toml`. The project file is now `<name>.vproject`, so the requirement says "the project file".
