# REQ-EDITOR-215: The Mesh section chooses a shape or a model

| Field | Value |
|---|---|
| ID | REQ-EDITOR-215 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #793; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL show the source of a mesh as a drop-down of the shapes that the engine makes and of a model, with the sizes of the shape or the model's field under it.

## Rationale

The Mesh section showed its source as JSON is stored: a "Source" row with no field, and under it an "Asset" text field with the path of the model, cut at the end of the field without an ellipsis ("Content/Fetched/Models/lai"). Changing a cube into a model, or one model for another, meant typing a path.

## Acceptance criteria

1. The first row, "Shape", is a drop-down of Cube, Plane, Sphere, Capsule, Cylinder and Model, showing the current one.
2. A model has a second row, "Model": the asset field of REQ-EDITOR-121 for the models of the project (`.gltf`, `.glb`), which shows the name of the file (cut with an ellipsis) and the path in its tooltip, and takes a model dropped from the Assets pane.
3. A sphere has a row for its subdivisions, a capsule and a cylinder for their radius and height, as number fields.
4. Choosing another shape writes the source that a game reads, with the sizes of a new one; choosing Model keeps the model's field empty until one is chosen. Each choice is one undo step.
5. A source that the engine cannot read is shown as text and kept until another is chosen.

## Verification

| Criterion | Test |
|---|---|
| 1, 2, 4 | `req_editor_215_the_source_of_a_mesh_is_chosen` in `crates/vibe-editor/tests/inspector/components.rs` |
| 3 | `req_editor_215_the_sizes_of_a_shape_are_numbers` in the same file |
| 5 | `req_editor_215_an_unknown_source_is_kept` in the same file |
