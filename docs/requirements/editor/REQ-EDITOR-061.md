# REQ-EDITOR-061: The viewport takes the colour of an entity from Material.base_color

| Field | Value |
|---|---|
| ID | REQ-EDITOR-061 |
| Area | Editor |
| Priority | High |
| Status | Proposed |
| Source | Issue #46; `EntityRenderer::prepare` in `crates/vibe-editor/src/entity_renderer.rs` |
| Crates | `vibe-editor` |

## Requirement

The editor's viewport SHALL draw an entity that has a `Material` component in the colour of the component's `base_color` field, which is the colour field of the scene format.

## Rationale

`EntityRenderer::prepare` reads the field `color` of the `Material` data and nothing else. An entity whose `Material` has no `color` is drawn grey.

The colour field of the format is `base_color` (`Material` in `crates/vibe-renderer/src/material.rs`, `docs/architecture/scene-format.md`). The engine does not read `color`: the field of that name in the struct is deprecated and has `#[serde(skip_deserializing)]`.

The two programs therefore never agree. A scene that a game draws in colour, such as `examples/game-from-scene/assets/main.scene.json`, is all grey in the editor. A scene that the editor draws in colour, such as `assets/scenes/test_scene.json`, has white materials in a game.

## Acceptance criteria

1. An entity with `"Material": {"base_color": [1.0, 0.2, 0.2, 1.0]}` is drawn with the colour `[1.0, 0.2, 0.2, 1.0]`, made brighter while the entity is selected, as today.
2. An entity with a `Material` without `base_color` is drawn white, which is the default of `base_color` in the format.
3. An entity without a `Material` is drawn in the editor's default colour, grey, as today.
4. The field `color` is not read: an entity with `"Material": {"color": [1.0, 0.0, 0.0, 1.0]}` is drawn white, as a game draws it.
5. A change of `base_color` in the Inspector changes the colour in the viewport in the next frame.

## Verification

To be written: the choice of the colour is moved out of `prepare` into a function that takes an entity and returns the colour, so that it can be tested without a GPU. Unit tests named `req_editor_061_*` beside it in `crates/vibe-editor/src/entity_renderer.rs` cover criteria 1 to 4. Criterion 5 is covered by a test with `egui_kittest` in `crates/vibe-editor/tests/inspector.rs`, or by inspection if the viewport's picture cannot be read in a test.

## Notes

After REQ-SCENE-012 the editor itself writes no `Material` with `color`. Scenes saved before that, and `assets/scenes/test_scene.json` (REQ-SCENE-015), still have it.

Alternatives considered:

- The engine accepts `color` as a second name for `base_color` (a `serde` alias). The format would keep two names for one field for good, and the deprecated field `color` of `Material` shows that the direction of the code is `base_color`.
- The viewport reads `base_color` and falls back to `color`. Old scenes would keep their look in the editor, but the editor would again show something that a game does not. Criterion 4 rules this out; drop the criterion to allow it.
- The editor rewrites `color` to `base_color` when it opens a scene. A migration is worth it only if scenes in the old shape exist outside the repository.

The viewport draws every entity as a cube, with or without a `Mesh`. That is not changed here (issue #125).
