# REQ-EDITOR-011: The Inspector shows the values of the selected entity

| Field | Value |
|---|---|
| ID | REQ-EDITOR-011 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #69; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

When one entity is selected, the Inspector pane SHALL show its name, its Enabled flag, its transform and the values of its components; for any other selection it SHALL say what is selected.

## Rationale

The Inspector is where the user reads the values of an entity. The old interface shows the same sections (Entity, Transform, one section per component) and a summary for several entities; it lists the components in the order of a hash map, which changes from run to run.

## Acceptance criteria

1. With one entity selected, the pane shows a Name field with the entity's name, an Enabled checkbox with its flag, and a Transform section with Position, Rotation and Scale, each as X, Y and Z fields.
2. Rotation is shown as Euler angles in degrees, applied in the order X, Y, Z.
3. Each component of the entity has a section titled with its name, open by default; the sections are in alphabetical order. Each field of a component is shown on a row with its name.
4. A selected asset takes precedence even without an open scene (REQ-EDITOR-292). With neither a valid entity nor an asset selected, the pane says "Nothing selected" (REQ-EDITOR-125). A selected entity that is no longer in the scene counts as not selected.
5. With several entities selected, the pane says how many ("3 entities selected") and shows no Name field; their shared fields are REQ-EDITOR-124.
6. With an asset selected, the pane shows the path of the asset and no entity fields. The path starts at the project's folder when the asset is inside the open project; otherwise it is the whole path.
7. The picture of the pane with an entity selected matches a stored snapshot.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/inspector/`, named `req_editor_011_*`. The snapshot is `tests/snapshots/inspector_entity.png`.

## Notes

An asset shows its name, kind, path and read-only details (REQ-EDITOR-292). Several entities are edited together as REQ-EDITOR-124 says.
