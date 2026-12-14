# REQ-SCENE-013: Create Cube, Plane and Sphere in the editor add the mesh and the material of that shape

| Field | Value |
|---|---|
| ID | REQ-SCENE-013 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #46; `CREATE_CHOICES` in the Hierarchy pane (now `crates/vibe-editor/src/shell/hierarchy/menu.rs`); `EditorSession::create_entity` in `crates/vibe-editor/src/session/entities.rs` |
| Crates | `vibe-editor` |

## Requirement

The Create choices Cube, Plane and Sphere of the editor SHALL add an entity with the `Mesh` and `Material` components that the scene builder gives the same shape (`spawn_cube`, `spawn_plane` and `spawn_sphere` in `crates/vibe-scene/src/builder.rs`).

## Rationale

The Create menu of the Hierarchy pane offers Empty Entity, Cube, Plane and Sphere. All four call `EditorSession::create_entity` with a name, and `CreateEntityCommand` adds an entity with no components. The comment on `CREATE_CHOICES` says so: "They differ in name only". The editor's viewport draws every entity as a cube, so the three shapes look right enough there. A game draws nothing for them, because the entity has no `Mesh`.

The editor has no other way to add a component to an entity, so a scene made in the editor alone cannot show a shape in a game.

The scene builder already has one definition of the three shapes, in the form the spawner reads. Using it keeps one definition.

## Acceptance criteria

1. Create > Cube adds an entity named "Cube" whose `Mesh` and `Material` components are equal, as JSON values, to those of an entity made by `spawn_cube`. The same holds for Plane with `spawn_plane` and for Sphere with `spawn_sphere`.
2. The scene is saved by the session, loaded with `SceneDocument::load` and spawned with `SceneSpawner::spawn`. The three entities have a `vibe_renderer::Mesh` with the source `Primitive(Cube)`, `Primitive(Plane)` and `Primitive(Sphere { .. })`, and each has a `vibe_renderer::Material`.
3. Create > Empty Entity still adds an entity with no components.
4. Each creation is one undo step: one undo removes the entity with its components.

## Verification

Tests named `req_scene_013_*` in `crates/vibe-editor/tests/scene_format.rs`, which drive an `EditorSession` without a window and spawn the saved file into a `World`, and `req_scene_013_create_plane_from_the_menu_adds_a_mesh_and_a_material` with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/context_menu.rs`, which chooses Create > Plane in the menu.

## Notes

This changes what REQ-EDITOR-010 states in its criterion 3 and its Notes ("The four choices of Create differ in the name only"). The pull request that implements this requirement updates that file.

A primitive without a `Material` is not drawn by the engine (REQ-RND-009, criterion 6), so the `Material` is part of the requirement.

Today the builder gives a white material to the cube and the sphere, a grey one to the plane, and 16 subdivisions to the sphere. The requirement follows the builder and does not fix these values.

The editor's viewport reads the colour from `Material.color` today. REQ-EDITOR-061 makes it read `base_color`, so that the new entities show their colour there.

The Entity menu of the menu bar has Create Empty only. Whether it also offers the shapes is not part of this requirement.

Alternative considered: remove the three choices until the editor can add components. Rejected: a scene made in the editor would stay invisible in a game.
