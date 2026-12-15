# REQ-EDITOR-213: The Inspector writes choices as words

| Field | Value |
|---|---|
| ID | REQ-EDITOR-213 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #793; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL show each choice of a drop-down in words, while the scene keeps the name that a game reads.

## Rationale

The kind of a rigid body was shown as the scene stores it, "KinematicPositionBased", and the shapes made from a model as "ModelTriMesh" and "ModelConvexHull". REQ-EDITOR-120 writes the names of fields as words; their values were left as identifiers.

## Acceptance criteria

1. The kinds of a rigid body are shown as "Dynamic", "Static", "Kinematic (position)" and "Kinematic (velocity)".
2. The shapes of a collider made from a model are "Model (triangles)" and "Model (convex hull)"; the other shapes keep their one-word names.
3. A choice that a component type lists is shown as words by the rules of REQ-EDITOR-120 ("TopLeft" is "Top Left").
4. Choosing a shown choice writes the name that the scene stores, which a game reads.
5. The names of entities and the paths of assets in their lists are shown as they are.

## Verification

| Criterion | Test |
|---|---|
| 1, 4 | `req_editor_072_the_kind_of_a_body_is_chosen_from_a_list` in `crates/vibe-editor/tests/inspector_physics.rs` |
| 2, 4 | `req_phys_025_the_editor_offers_the_shapes_made_from_models` in the same file |
| 3 | `req_editor_213_choices_are_words` in `crates/vibe-editor/src/shell/inspector/words.rs` |
| 5 | `req_editor_075_*` and `req_editor_076_*` in `crates/vibe-editor/tests/game_components/` |
