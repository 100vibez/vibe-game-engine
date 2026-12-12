# REQ-EDITOR-061: The viewport takes the colour of an entity from Material.base_color

| Field | Value |
|---|---|
| ID | REQ-EDITOR-061 |
| Area | Editor |
| Priority | High |
| Status | Superseded |
| Source | Issue #46; `EntityRenderer::prepare` in `crates/vibe-editor/src/entity_renderer.rs` |
| Crates | `vibe-editor` |

## Requirement

The editor's viewport SHALL draw an entity that has a `Material` component in the colour of the component's `base_color` field, which is the colour field of the scene format.

## Rationale

`EntityRenderer::prepare` reads the field `color` of the `Material` data and nothing else. An entity whose `Material` has no `color` is drawn grey.

The colour field of the format is `base_color` (`Material` in `crates/vibe-renderer/src/material.rs`, `docs/scenes/scene-format.md`). The engine does not read `color`: the field of that name in the struct is deprecated and has `#[serde(skip_deserializing)]`.

The two programs therefore never agree. A scene that a game draws in colour, such as `examples/game-from-scene/assets/main.vscene`, is all grey in the editor. A scene that the editor draws in colour, such as `assets/scenes/test_scene.json`, has white materials in a game.

## Acceptance criteria

1. An entity with `"Material": {"base_color": [1.0, 0.2, 0.2, 1.0]}` is drawn with the colour `[1.0, 0.2, 0.2, 1.0]`, made brighter while the entity is selected, as today.
2. An entity with a `Material` without `base_color` is drawn white, which is the default of `base_color` in the format.
3. An entity without a `Material` is drawn in the editor's default colour, grey, as today.
4. The field `color` is not read: an entity with `"Material": {"color": [1.0, 0.0, 0.0, 1.0]}` is drawn white, as a game draws it.
5. A change of `base_color` in the Inspector changes the colour in the viewport in the next frame.

## Verification

The choice of the colour is the function `entity_color` in `crates/vibe-editor/src/entity_color.rs`, which takes an entity and needs no GPU. Unit tests named `req_editor_061_*` beside it cover criteria 2 to 4, and criterion 1 without the brightening. The brightening of a selected entity, and criterion 5, are checked by inspection of `EntityRenderer::prepare` in `crates/vibe-editor/src/entity_renderer.rs`: it calls `entity_color` for every entity in every frame, from the scene document that the Inspector changes.

## Notes

**Superseded by REQ-EDITOR-068** (issue #321): the engine's renderer draws each entity with its whole material, so its colour is the one that a game shows, and an entity without a `Material` is drawn as a game draws it. The mark of a selected entity is an outline (REQ-EDITOR-071, criterion 3). `EntityRenderer` and `entity_color.rs`, which the text above names, no longer exist, and neither do their tests.

After REQ-SCENE-012 the editor itself writes no `Material` with `color`. Scenes saved before that still have it. `assets/scenes/test_scene.json` had it until REQ-SCENE-015.

Alternatives considered:

- The engine accepts `color` as a second name for `base_color` (a `serde` alias). The format would keep two names for one field for good, and the deprecated field `color` of `Material` shows that the direction of the code is `base_color`.
- The viewport reads `base_color` and falls back to `color`. Old scenes would keep their look in the editor, but the editor would again show something that a game does not. Criterion 4 rules this out; drop the criterion to allow it.
- The editor rewrites `color` to `base_color` when it opens a scene. A migration is worth it only if scenes in the old shape exist outside the repository.
