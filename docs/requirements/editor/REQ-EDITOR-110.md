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

1. The kind is the first that applies of: camera (`Camera`), light (`DirectionalLight`, `PointLight`, `SpotLight`, `AmbientLight`, each with its own icon), sky (`Skybox`), reflection probe (`ReflectionProbe`), sound (`AudioSource` or `AudioListener`), character (`CharacterController`), the kind that a component of the game names (REQ-EDITOR-220), trigger (a `Collider` whose `sensor` is true), instance of a scene, mesh (`Mesh`), component of the game (a component that the engine does not register), collider (`Collider`), empty.
2. Each kind has an icon of the editor's icon font in the colour of the kind's token: `kind.gameplay` for the trigger and the component of the game, whose icon is the puzzle piece unless the game names another (REQ-EDITOR-220), `kind.physics` for the collider, `kind.sky` for the reflection probe, `kind.sound` for the sound, and the grey of `kind.other` for the empty entity only.
3. An entity that is not enabled, or that is under one that is not, shows its name in `text.disabled` and its icon at 45% of its colour.
4. The rows match a stored snapshot that shows the kinds and a disabled entity.

## Verification

Unit tests `req_editor_110_*` and `req_editor_220_*` in `crates/vibe-editor/src/shell/hierarchy/kind.rs` (criteria 1 and 2). Criteria 3 and 4: the snapshot `tests/snapshots/hierarchy_states.png` of `req_editor_110_the_rows_match_the_snapshot` in `crates/vibe-editor/tests/hierarchy/rows.rs`, checked by eye.

## Notes

The kind "door or trigger" of the design page is a sensor collider: whether a component of the game is a door is not known to the engine.
