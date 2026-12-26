# REQ-CORE-023: A game in the editor's Viewport takes the settings of the scene and the render settings of the project

| Field | Value |
|---|---|
| ID | REQ-CORE-023 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #922; ADR-0115, step 3; ADR-0120 |
| Crates | `vibe-engine` |

## Requirement

A game made with `Game` that plays in the editor's Viewport SHALL, before its next frame, put each setting of the `settings` of a `ToGame::Edit` into the resource of its world that the setting becomes when the scene is spawned, taking the setting of the scene back for `null` as when the scene never had it, and SHALL put the render settings of a `ToGame::RenderChoices` into the slots of its `RenderConfigResource`; a setting or render settings that it cannot use SHALL be a warning on its output that leaves the value as it was, and the rest SHALL apply; the editor SHALL refuse a game of version 4 of the channel.

## Rationale

The ambient light and the fog of a scene are resources of the game's world (`AmbientLight`, `FogSettings`), which the renderer reads at each frame; a changed `RenderConfigResource` makes the renderer build its frame again at its next frame (ADR-0115, "What exists"). So a change of either needs no build and no new start. The render settings go into the slots of the configuration with `RenderChoices::apply_to`, as the project's file does when the game starts (ADR-0045): the features that the game added, the output and the debug settings stay. A game of version 4 would leave the settings of an edit out without a word, and could not read `RenderChoices`.

## Acceptance criteria

1. A change of the fog's density and of the ambient light's colour and intensity is in the game's resources after its next frame; a field that the data leaves out has its default, as when the scene is spawned.
2. An edit with a value is in force, also over a scene that was loaded later with the same setting; the value of that scene comes back when the edit is taken back. An edit whose setting is `null` takes the setting of the scene back: the resource has the value of another loaded scene or open world with the setting, else what the program had set before, or is removed when the program had set none (REQ-SCENE-025, criterion 8). Undo puts the setting back. While the scene of Play is not loaded, an edit of a setting is a warning and changes nothing.
3. A setting that the game does not know, data that its type cannot read, and a field that its type does not have are each a warning, beginning "An edit of the scene", and the other settings apply.
4. A setting of an edit that comes before the first frame is put over the scene's after that frame.
5. Bloom and contact shadows turned off and on are in `RenderConfigResource` after the next frame; the output that the game set in code stays.
6. Render settings that the renderer refuses (`RenderConfig::validate`) are a warning, and the configuration stays as it was.
7. Both messages are lines of JSON of the form of ADR-0120; `CHANNEL_VERSION` is 5 or later (6 since REQ-CORE-025), and a hello of version 4 is refused.

## Verification

Unit tests `req_core_023_*` in `crates/vibe-engine/src/editor_channel/settings_tests.rs`, with a `Game` and the loop's `Player`.
