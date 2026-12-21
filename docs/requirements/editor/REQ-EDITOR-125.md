# REQ-EDITOR-125: The Inspector has a header of the selection and an empty state

| Field | Value |
|---|---|
| ID | REQ-EDITOR-125 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #666; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL show, above the sections, a header of the selected entity with its Enabled box, the icon of its kind, its name and its tags, and with nothing selected an empty state that says what to do.

## Rationale

The Inspector started with a Name label and field, an Enabled check box on its own line and a Tags section; with nothing selected it said "Nothing is selected" in grey in the middle of the pane.

## Acceptance criteria

1. The first row has the Enabled box, the icon of the kind of the entity in the colour of its kind (camera, light, sky, character, mesh, sprite, tile layer, collider, empty, or another entity), and the name as a field over the rest of the row.
2. Under it the kind is written in words; its tooltip has the id of the entity.
3. The tags are chips under the name, each with a button that removes it, followed by a short field that adds one.
4. A selected asset takes precedence even without an open scene (REQ-EDITOR-292). With neither a valid entity nor an asset selected, the pane shows the select icon in a circle, "Nothing selected" and "Select an entity in the Viewport or the Hierarchy to see and change its components."

## Verification

| Criterion | Test |
|---|---|
| 2, 3 | `req_editor_125_the_header_has_the_kind_with_the_id_and_the_tags` in `crates/vibe-editor/tests/inspector/grid.rs`; `req_editor_077_*` in `crates/vibe-editor/tests/game_components/tags.rs` |
| 4 | `req_editor_011_*` in `crates/vibe-editor/tests/inspector/main.rs`; the snapshot `tests/snapshots/default_layout.png` |
| 1 | Inspection of screenshots of the editor with the demo project; the tile layer and the sprite in `req_editor_110_the_layers_and_the_sprites_of_a_level_have_kinds_of_their_own` in `crates/vibe-editor/tests/hierarchy/layers.rs` |

## Notes

The design puts a short id beside the kind. In a picture of the pane the id differs from run to run, so it is in the tooltip.
