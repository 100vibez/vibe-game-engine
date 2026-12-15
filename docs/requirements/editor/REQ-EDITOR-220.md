# REQ-EDITOR-220: A game names the icon and the colour of the kind of its component

| Field | Value |
|---|---|
| ID | REQ-EDITOR-220 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #794; `docs/decisions/ADR-0094-the-kind-of-a-component-of-a-game.md` |
| Crates | `vibe-scene`, `vibe-editor` |

## Requirement

The description of a component type of a game SHALL be able to name an icon and a colour for the kind of the entities that have the component, and the editor SHALL show those entities with that icon and colour in the Hierarchy and on their marker in the viewport, and with a default kind of its own when the game names none.

## Rationale

The kind of an entity comes from its components (REQ-EDITOR-110). The engine's components each say a kind; a component of a game said nothing, so in the demo's courtyard the door, the pressure plate, the pickups and the exit were one kind, the script icon on a grey disc, which looks like the old markers and like nothing the design page draws (`docs/editor/design.md`, "Viewport": "the kind's icon on a disc of its colour"). The editor runs no code of the game, so the game says the kind in the description it writes for the editor (ADR-0028).

## Acceptance criteria

1. `ComponentType` has an optional kind, an icon and a colour named by texts, which `ComponentType::shown_as` sets; the file of component types writes it and reads it back, leaves it out when it is not set, and stays at version 1.
2. An entity whose kind comes from a component of the game (REQ-EDITOR-110, criterion 1) that names a kind with an icon of the editor's table, by its official name, and a colour of a kind, by the name of its token without `kind.`, shows that icon in that colour on its row and on its marker.
3. The named kind comes after the camera, the lights, the sky and the character, and before the trigger, the instance of a scene and the mesh.
4. A component of the game that names no kind, or an icon or a colour that the editor does not know, gives the default kind of the game: the puzzle piece on `kind.gameplay`.
5. Every colour that a game can name meets the contrast targets of the colours of kinds (REQ-EDITOR-090): 3:1 on `bg.panel`, and 4.5:1 for `text.on-kind` on it.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_220_a_type_names_the_kind_of_its_entities` in `crates/vibe-scene/src/component_types.rs` |
| 2, 3, 4 | `req_editor_220_*` in `crates/vibe-editor/src/shell/hierarchy/kind.rs`; `req_editor_220_a_marker_has_the_kind_that_the_game_names` in `crates/vibe-editor/tests/viewport_tools/overlays.rs` |
| 5 | `req_editor_090_marks_and_outlines_meet_their_contrast_targets` in `crates/vibe-editor/tests/theme.rs` |

## Notes

The demo's components name no kind yet and show the default. A game names a kind with `ComponentType::of::<Door>("Door").shown_as("door-open", "gameplay")` given to `Game::describe_component`.
