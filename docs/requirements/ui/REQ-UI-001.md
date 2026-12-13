# REQ-UI-001: A game can show a menu of buttons and labels, from its code or from a scene

| Field | Value |
|---|---|
| ID | REQ-UI-001 |
| Area | UI |
| Priority | High |
| Status | Verified |
| Source | Issue #579; item G11 of `devlog/roadmap/demo-game.md`; [ADR-0029](../../decisions/ADR-0029-game-ui.md) |
| Crates | `vibe-engine` |

## Requirement

A game SHALL be able to show a menu of buttons and labels by adding a component to an entity, in code and in a scene file.

## Rationale

The engine could show text on the screen (REQ-TEXT-005), but nothing that reacts to input. The demo game needs a main menu, a pause menu and a prompt.

## Acceptance criteria

1. The component has a list of items, each a button with a name and a label, or a label. They are shown in the order of the list.
2. A scene file with the component can be loaded and saved without loss. A field that the file leaves out has its default.
3. The build step writes the component of a runtime scene as bytes (REQ-SCENE-026).
4. A menu can be hidden, shown again and removed while the game runs. A hidden menu is not drawn and takes no input.

## Verification

| Criterion | Tests |
|---|---|
| 1 | `crates/vibe-engine/tests/ui_menus.rs`: every test spawns its menus from code; `req_ui_003_a_menu_sends_the_button_that_the_keys_press` presses the button below the first. `crates/vibe-engine/src/ui/tests.rs`: `req_ui_002_items_are_in_a_column_in_the_panel` |
| 2 | `crates/vibe-engine/tests/ui_scene.rs`: `req_ui_001_a_scene_file_gives_the_menu_back`, `req_ui_001_a_field_that_a_scene_leaves_out_has_its_default` |
| 3 | The same file: `req_ui_001_a_runtime_scene_has_the_menu_as_bytes` |
| 4 | `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_003_only_the_menu_in_front_reacts` and `req_ui_004_a_modal_menu_takes_all_input_from_the_game` hide a menu. `crates/vibe-engine/src/render/text/tests.rs`: `req_ui_005_a_frame_without_a_menu_makes_nothing_for_boxes` |

## Notes

**As built (issue #579).** The component is `Menu` in `crates/vibe-engine/src/ui/menu.rs`. A scene names it `Menu` (`crates/vibe-engine/src/scene_components.rs`).
