# REQ-EDITOR-110: The Hierarchy shows the kind of each entity with an icon

| Field | Value |
|---|---|
| ID | REQ-EDITOR-110 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #665; `docs/editor/design.md`, "Hierarchy" |
| Crates | `vibe-editor` |

## Requirement

The Hierarchy SHALL show, on the row of each entity, the icon of the entity's kind, taken from its components, and SHALL dim the row of an entity that a game leaves out because it or an ancestor is not enabled.

## Rationale

The rows of the Hierarchy were names only, so a camera, a light and a wall looked the same (tracker #661). The design page gives each kind an icon whose shape carries the meaning and a colour that helps a glance (`docs/editor/design.md`, "Hierarchy" and "Icons").

## Acceptance criteria

1. The kind is the first that applies of: camera (`Camera`), light (`DirectionalLight`, `PointLight`, `SpotLight`, `AmbientLight`, each with its own icon), sky (`Skybox`), probe (`ReflectionProbe` or `ProbeVolume`), sound (`AudioSource` or `AudioListener`), character (`CharacterController` or `CharacterController2d`), the kind that a component of the game names (REQ-EDITOR-220), trigger (a `Collider` or a `Collider2d` whose `sensor` is true), instance of a scene, mesh (`Mesh`), sprite (`Sprite`), tile layer (`TileLayer`), component of the game (a component that the engine does not register), collider (`Collider`, `Collider2d` or `TileColliders`), empty.
2. Each kind has an icon of the editor's icon font in the colour of the kind's token: `kind.gameplay` for the trigger and the component of the game, whose icon is the puzzle piece unless the game names another (REQ-EDITOR-220), `kind.physics` for the collider, `kind.texture` for the sprite (the image) and the tile layer (the grid of nine), `kind.sky` for the reflection probe, `kind.sound` for the sound, and the grey of `kind.other` for the empty entity only.
3. An entity that is not enabled, or that is under one that is not, shows its name in `text.disabled` and its icon at 45% of its colour.
4. The rows match a stored snapshot that shows the kinds and a disabled entity.

## Verification

Unit tests `req_editor_110_*` and `req_editor_220_*` in `crates/vibe-editor/src/shell/hierarchy/kind.rs` (criteria 1 and 2); the kinds of 2D also in `req_editor_149_a_collider_of_2d_has_the_marker_of_one_of_3d` in `crates/vibe-editor/tests/viewport_tools/markers.rs`, through the kind that the Inspector names; the kinds of a level of 2D also in `req_editor_110_the_layers_and_the_sprites_of_a_level_have_kinds_of_their_own` in `crates/vibe-editor/tests/hierarchy/layers.rs`, through the kind that the Inspector names, with the snapshot `tests/snapshots/hierarchy_layers.png` of the platformer's level, checked by eye. Criteria 3 and 4: the snapshot `tests/snapshots/hierarchy_states.png` of `req_editor_110_the_rows_match_the_snapshot` in `crates/vibe-editor/tests/hierarchy/rows.rs`, checked by eye.

## Notes

The kind "door or trigger" of the design page is a sensor collider: whether a component of the game is a door is not known to the engine.

**Physics in 2D (issue #902).** An entity whose only collider or character is of the 2D crate had no kind of its own: the editor registers the 2D components as the engine's, and the kinds looked for the 3D names. A 2D collider and a 2D character now have the kinds of 3D, as does the header of the Inspector ([ADR-0116](../../decisions/ADR-0116-the-2d-character-and-one-way-colliders-in-scenes-and-the-editor.md)).

**Sprites and tile layers (issue #918).** An entity with only a `Sprite` or only a `TileLayer`, such as each layer of `examples/platformer/assets/level.vscene`, was of no kind of its own: the crosshair of an empty entity. A sprite and a tile layer are drawn, so they come with the mesh: after the instance of a scene and before a component of the game that names no kind, as a mesh does. A character with a sprite stays a character, and a layer with `TileColliders` stays a tile layer, as a mesh with a collider stays a mesh. `TileColliders` without its layer is a collider. The icon of the tile layer is Phosphor's `grid-nine` (`TILE_LAYER`), added to `scripts/editor_icons.py`; the sprite has the image (`TEXTURE`) that its component already had in the Inspector.
