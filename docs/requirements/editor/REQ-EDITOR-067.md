# REQ-EDITOR-067: Components are added and removed in the Inspector

| Field | Value |
|---|---|
| ID | REQ-EDITOR-067 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #207; issue #335; issue #573 |
| Crates | `vibe-editor` |

## Requirement

The Inspector pane SHALL let the user add to the selected entity each of the components Camera, Collider, DirectionalLight, Material, Mesh, PointLight, RigidBody, Skybox, SpotLight, TextInWorld and TextOnScreen that the entity does not have, with the default values of the engine, and remove any component of the entity, each as one step that can be undone.

## Rationale

The Inspector changes the values of components that exist (REQ-EDITOR-014), but a light, a camera or a sky could be put into a scene only by writing its JSON file by hand.

## Acceptance criteria

1. Under the component sections the Inspector has an Add Component menu. Its items are, of Camera, Collider, DirectionalLight, Material, Mesh, PointLight, RigidBody, Skybox, SpotLight, TextInWorld and TextOnScreen, those that the entity does not have. When it has all of them, and the game describes no other component that it lacks (REQ-EDITOR-073), the menu is disabled.
2. A click on an item adds that component to the entity with the default values of the engine's type of the same name, and the section of the component is shown.
3. A game that spawns the scene gives the entity each added component and reports no field that it does not know.
4. Each component section has Remove Component in its menu (REQ-EDITOR-122), whose button has the accessible name of the section and "menu". A click on the item removes the component. A component that the editor cannot add can be removed too.
5. Adding and removing are one undo step each and mark the scene as changed. Undo of a removal brings the component back with its values.
6. In play mode, while the scene cannot be changed (REQ-EDITOR-261), the menu and the buttons are disabled, and the session adds and removes nothing.

## Verification

Tests in `crates/vibe-editor/tests/inspector_components.rs`, named `req_editor_067_*`: with `egui_kittest` for the menu and the buttons, and with `SceneSpawner::spawn_reporting` and the names that a game registers for criterion 3. The snapshot `tests/snapshots/inspector_entity.png` shows the buttons.

## Notes

The session operations are `EditorSession::addable_components`, `add_component` and `remove_component`. `RigidBody` and `Collider` were added to the list with issue #335; their values are changed as REQ-EDITOR-072 says. `TextInWorld` and `TextOnScreen` were added with issue #573. `AmbientLight` and `FogSettings` are settings of a scene and not components of an entity.

The engine describes its components (ADR-0028), so their colours, directions, pictures and choices have fields of their kind (REQ-EDITOR-074). The shape of a new `Mesh`, which is a cube, and the projection of a new `Camera` are variants of an enum with data, and are shown as their fields: the name of the shape is a text. The viewport draws the scene with an added light, mesh, material or sky as a game does (REQ-EDITOR-068), and a marker for a light or a camera (REQ-EDITOR-071). It does not draw colliders.
