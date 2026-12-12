# REQ-SCENE-035: An entity of a world can be always loaded, or belong to a named layer

| Field | Value |
|---|---|
| ID | REQ-SCENE-035 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

A text scene SHALL be able to mark an entity as always loaded or as part of a named layer, and the build step SHALL keep the mark for the entity and for every entity under it.

## Rationale

Not all content has a place. The sun, the sky and an entity that holds the state of the game have to be there wherever the player is. Other content depends on what happened in the game and not on where the player is: the village before the fire and the village after it. A grid knows nothing of either, and a text scene has no way to say it.

## Acceptance criteria

1. An entity of a text scene can be marked as always loaded. It and every entity under it are in no cell: they are in the always loaded part of the world.
2. An entity of a text scene can name one layer. It and every entity under it belong to that layer. They are divided into units and put into cells as other content is (REQ-SCENE-034), apart from the content of other layers and of no layer.
3. An entity under a marked entity that has a mark of its own is an error of the build, which names both entities.
4. An entity that has a marked entity somewhere under it, and is not marked itself, is always loaded, alone (REQ-SCENE-034, criterion 4). So the entity over marked content is in the world whenever that content is.
5. An entity with a `DirectionalLight` or a `Skybox` is treated as marked always loaded: these reach everywhere. A component type of a game can say the same in its registration (REQ-SCENE-006).
6. The settings of the scene, `AmbientLight` and `FogSettings`, belong to the always loaded part.
7. A mark is kept when a scene is read and written (REQ-SCENE-017), and an instance can change it (REQ-SCENE-020).
8. The report of the build has the number of entities that are always loaded, and the name of each layer with the number of its units.
9. A scene that is loaded as a scene, and not opened as a world, spawns every entity. The marks have no effect there.

## Verification

Tests named `req_scene_035_*` in `vibe-scene`: a marked entity with children; a layer with units in two cells that also have other content; a mark under a mark; an entity that is not marked over one that is; a sun and a sky without a mark; a mark that an instance changes; a file that is read and written; the same scene spawned as a scene.

## Notes

How a mark is written, as a field of the entity or as a component, and its names are chosen in the pull request and listed there for the maintainer.

An entity is always loaded for one of four reasons: its mark, a component that reaches everywhere, a marked entity under it, or a size that does not fit the grid (REQ-SCENE-034). The report says which.

Content of a layer always has a place: a layer that is always loaded is not part of this requirement. A game makes such content in code, or keeps it in a scene of its own (REQ-SCENE-025).
