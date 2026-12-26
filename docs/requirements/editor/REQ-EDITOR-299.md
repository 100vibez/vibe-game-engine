# REQ-EDITOR-299: The editor names assets by identity and shows their paths

| Field | Value |
|---|---|
| ID | REQ-EDITOR-299 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Decision of the maintainer on 26 December 2026 (issue #1465); step 2 of [ADR-0189](../../decisions/ADR-0189-assets-are-named-by-identity.md) |
| Crates | `vibe-editor`, `vibe-engine`, `vibe-scene` |

## Requirement

A scene that the editor saves SHALL name every asset by its identity, and the editor SHALL show the path that the asset has now.

## Rationale

The engine finds an asset by its identity after its file moved (REQ-ASSET-014). That helps only the scenes that use identities. A person chooses files and reads paths, so the identity belongs in the file and the path on the screen.

## Acceptance criteria

1. **Which values.** The names of assets in a scene are: the fields that the type of a component declares as an asset, of the engine and of a game; the model of a `Mesh`; the scene of an instance; and these fields in the overrides of an instance. A text in any other field is never changed, also when it is the path of an asset. Every field of the engine from which a build takes an asset is declared.
2. **Choosing.** The list of an asset field, a drop on the field, and a drop into the Viewport or the Hierarchy write the identity with the present path (ADR-0189). Undo and redo give the values before and after. A file that has no `.vmeta` yet is named by its path until the scene is saved.
3. **Showing.** The Inspector shows the present path of the asset, for a value with an identity and for one with a path. An identity that gives no asset is shown as missing, with the path in its name.
4. **Every view finds the asset.** The picture of the Viewport, a click on an entity, the outline, the preview of a collider, the size of a sprite, the sun of a sky picture and the picture of a scene in the Assets pane are the same for an identity as for a path. While nothing changes on the disk, drawing reads no `.vmeta`.
5. **Saving.** A save writes each name of an asset as its identity with its present path, also one that was a path.
   - A file without a `.vmeta` gets one at that save.
   - A path whose file is missing stays as it is. A warning names it and the scene, and the save succeeds.
   - A second save without a change gives the same bytes.
   - The save adds no undo step, and the scene has no unsaved changes after it.
6. **Converting a project.** The program of the editor has an option that converts the scenes of a project without a window.
   - It changes the names of assets, as criterion 5 does, and no other byte of a file.
   - It finds the scenes in the folders of the content as the engine finds assets (REQ-ASSET-014, criterion 14), so also those that a link leads to. A link to a scene stays a link.
   - It can be run twice. The second run changes no file.
   - It says for each scene how many names it changed, and names each one that it could not resolve, with its scene and entity. When there is one, the exit code is not zero.
   - A scene that cannot be read is reported and stays as it is. The others are converted.
7. **A scene named by a game.** A component of a game can name a scene by identity. The engine loads it, and opens it as a world, from a file and from a build, also after the file moved.
8. **The demo.** All its scenes name their assets by identity, the next level of an exit too. Its playthrough passes.
9. **The manual** says which names stay paths: the names of scenes and assets in the code of a game, and `startup.default_scene` in the project file. It says that these have to be changed by hand when the file moves outside the editor, and that a move in the editor changes the start scene.

## Verification

Tests named `req_editor_299_*`:

| Criterion | How |
|---|---|
| 1 | `crates/vibe-scene/src/asset_names.rs`: one field of each place, and a text equal to a path in a field that is no asset. `crates/vibe-engine/tests/declared_assets.rs` compares the declared fields with those that a build follows. The scene and the changes of an instance and a field of a game, through a save and through the conversion: `crates/vibe-editor/src/session/asset_root/tests/odd_names.rs` |
| 2, 3, 5 | `crates/vibe-editor/src/session/asset_root/tests.rs`: a session on a temporary project, with the file read back; a file that is moved between two saves; undo. The list and a drop on a field of the Inspector, and a file that another program moved, which the field shows once the window has the focus: `crates/vibe-editor/tests/game_components/identities.rs`. A drop of a picture, and of a file that the field does not take: `crates/vibe-editor/tests/assets/fields.rs` |
| 4 | The picture of the Viewport by path, by identity while the `.vmeta` cannot be read, and after a move: `crates/vibe-editor/tests/viewport_renderer/identities.rs`. A click, the preview of a collider and the size of a sprite: `crates/vibe-editor/src/session/asset_root/tests.rs`. The outline: `identities.rs` beside the picture of the Viewport. The sun of a sky picture: `crates/vibe-editor/tests/identity_views.rs`. The pictures of scenes in the Assets pane: `crates/vibe-editor/src/shell/assets/scenes/tests.rs` |
| 6 | `crates/vibe-editor/tests/asset_names.rs`: the option on a project with a scene in a format of its own, a missing file and a scene that cannot be read; two runs; a linked folder and a linked scene. `odd_names.rs`, for this criterion and for 5: an identity in capital letters, a name with `#`, a path with `..`, an absolute path, a damaged `.vmeta` and a folder that cannot be written |
| 7 | `crates/vibe-engine/tests/asset_identity.rs`, from files and from packs |
| 8 | The tests of the demo |
| 9 | Read in the pull request |

## Notes

- Names in the code of a game, and `startup.default_scene` in the project file, stay paths. Moving a file from the editor is REQ-EDITOR-276, which changes the start scene.
- A person can write a path into a scene by hand at any time. The next save converts it.
