# REQ-EDITOR-072: The values of RigidBody and Collider are changed in the Inspector

| Field | Value |
|---|---|
| ID | REQ-EDITOR-072 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #335 |
| Crates | `vibe-editor` |

## Requirement

The Inspector pane SHALL let the user choose the kind of a `RigidBody` and the shape of a `Collider` from a list, and change the sizes, the sensor switch, the friction, the restitution and the density of a `Collider`, so that a game reads every value that is set there.

## Rationale

A game reads both components from a scene (REQ-SCENE-003). The general fields of the Inspector (REQ-EDITOR-014) cannot change them: the kind of a body is a text with no field names, and the shape of a collider is an object, which is only shown as text. A body could therefore be put into a scene only by writing its JSON file by hand.

## Acceptance criteria

1. The section of `RigidBody` has a list with `Dynamic`, `Static`, `KinematicPositionBased` and `KinematicVelocityBased`, which shows the current one. A click on another sets it.
2. The section of `Collider` has a list with the shapes `Box`, `Sphere`, `Capsule`, `Cylinder` and `Cone`, which shows the current one, and a number field for each size of that shape. The list also has the shapes made from a model, `ModelTriMesh` and `ModelConvexHull`, which have no size (REQ-PHYS-025). A click on another shape sets it. The sizes that both shapes have under the same name stay; the others are 0.5.
3. The section of `Collider` has a checkbox for `sensor` and number fields for `friction`, `restitution` and `density`. A field that the scene leaves out shows the default of `vibe_physics::Collider`.
4. A size can be set to 0.001 or more, `friction` and `density` to 0 or more, and `restitution` to a value from 0 to 1. A value outside of these that the scene already has is shown, and stays until the user changes it.
5. A game that spawns the scene after any of these changes reads the component with the value that was set, and reports no problem.
6. A change replaces that one value. The other values of the component stay as they are, also those that the type does not have, and a field that the scene leaves out is not written by a change of another.
7. Each choice and each typed number is one undo step, and so is one drag. The scene editability rules of REQ-EDITOR-261 apply during Play: fields remain editable during Play in the Viewport, and the fields are disabled while Play in a Window or without a game locks the scene.
8. A `ConvexHull` or a `TriMesh` is shown with its name and the number of its points or triangles. Data that a game cannot read is shown as text. Both stay until the user chooses another shape or kind.

## Verification

Tests in `crates/vibe-editor/tests/inspector_physics.rs`, named `req_editor_072_*`, with `egui_kittest`. For criterion 5 they spawn the scene with `SceneSpawner::spawn_reporting` and the two names that `vibe_engine::component_registry` registers, and compare the `vibe-physics` components.

## Notes

Adding and removing the two components is REQ-EDITOR-067.

The choices and the defaults come from the types of `vibe-physics`, on which the editor depends for this. The editor still simulates nothing: play mode runs no physics (REQ-EDITOR-029).

REQ-EDITOR-280 adds local position and rotation to the Inspector and a wire of the selected collider over the 3D scene picture. The points of a `ConvexHull` and of a `TriMesh` cannot be changed.
