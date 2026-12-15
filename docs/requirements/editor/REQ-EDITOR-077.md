# REQ-EDITOR-077: The tags of an entity are added and removed in the Inspector

| Field | Value |
|---|---|
| ID | REQ-EDITOR-077 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #573 |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL show the tags of the selected entity, and let the user add a tag and remove one, each as one step that can be undone, so that a game finds the entity by the tags set there.

## Rationale

A scene entity has tags, which a game reads in the component `Tags` (`crates/vibe-scene/src/tags.rs`). The editor kept them when it saved a scene, and did not show them.

## Acceptance criteria

1. Under the name of the entity the Inspector has its tags as chips (REQ-EDITOR-125), in their order, each with a button named "Remove the tag" and the tag, and a text field "New tag".
2. Enter, or a click elsewhere, adds the text of the field as a tag at the end, without the spaces at its ends, and empties the field. Escape adds nothing.
3. An empty text and a tag that the entity has already add nothing, and are no undo step.
4. A click on the button of a tag removes it.
5. A game that spawns the scene gives the entity the tags in their order.
6. Each addition and each removal is one undo step; undo of a removal puts the tag back in its place.
7. In play mode, while the scene cannot be changed (REQ-EDITOR-261), the field and the buttons are disabled, and the session changes no tag.

## Verification

Tests in `crates/vibe-editor/tests/game_components/tags.rs`, named `req_editor_077_*`, with `egui_kittest`. Criterion 5 spawns the scene and compares the component `Tags`.

## Notes

The session operations are `EditorSession::add_entity_tag` and `remove_entity_tag`. A tag cannot be renamed; it is removed and added. The tags of several entities cannot be changed together.
