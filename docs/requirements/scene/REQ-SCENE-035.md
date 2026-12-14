# REQ-SCENE-035: An entity of a world can be always loaded, or belong to a named layer

| Field | Value |
|---|---|
| ID | REQ-SCENE-035 |
| Area | Scene |
| Priority | Medium |
| Status | Accepted |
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

| Criterion | Test |
|---|---|
| 1 | `req_scene_035_a_marked_entity_is_always_loaded_with_everything_under_it`, `req_scene_035_the_always_loaded_part_is_there_before_any_cell`; in a game, `req_scene_035_a_game_has_the_always_loaded_entities_wherever_it_is` |
| 2 | Open |
| 3 | `req_scene_035_a_mark_under_a_mark_is_an_error_that_names_both`, `req_scene_035_a_component_that_reaches_everywhere_is_no_mark`. Open for a mark that names a layer |
| 4 | `req_scene_035_an_entity_over_a_marked_one_is_always_loaded_alone` |
| 5 | `req_scene_035_a_sun_and_a_sky_are_always_loaded_without_a_mark`, `req_scene_035_a_type_that_does_not_say_so_has_a_place`, `req_scene_035_a_game_says_that_a_type_of_its_own_is_always_loaded` |
| 6 | `req_scene_035_an_entity_with_a_setting_of_the_scene_is_always_loaded`; in a game, `req_scene_035_a_game_has_the_always_loaded_entities_wherever_it_is` |
| 7 | `req_scene_035_the_mark_is_kept_when_a_scene_is_written_and_read`, `req_scene_035_an_instance_adds_the_mark_and_takes_it_away` |
| 8 | `req_scene_035_the_report_says_why_each_entity_is_always_loaded`, `req_scene_035_the_report_of_the_pack_has_the_always_loaded_entities`. Open for the layers |
| 9 | `req_scene_035_a_scene_that_is_spawned_as_a_scene_spawns_every_entity` |

`req_scene_035_a_reference_treats_a_marked_entity_as_always_loaded` checks the rule of REQ-SCENE-040 for an entity that is always loaded for its mark.

## Notes

How a mark is written, as a field of the entity or as a component, and its names are chosen in the pull request and listed there for the maintainer.

An entity is always loaded for one of four reasons: its mark, a component that reaches everywhere, a marked entity under it, or a size that does not fit the grid (REQ-SCENE-034). The report says which.

Content of a layer always has a place: a layer that is always loaded is not part of this requirement. A game makes such content in code, or keeps it in a scene of its own (REQ-SCENE-025).

### As built (issue #639)

The mark "always loaded": criteria 1, 4 to 7 and 9, and criteria 3 and 8 for this mark. **Open, so the status is `Accepted`:**

- Criterion 2: an entity cannot name a layer yet.
- Criterion 3 for a mark that names a layer, under or over another mark.
- Criterion 8: the report has no layers.
- REQ-SCENE-040, criterion 6, which needs the layers.

**The mark is a component**, not a field of the entity: `AlwaysLoaded` of `vibe-scene`, without data. A text scene writes it among the components of the entity:

```json
{ "id": "…", "name": "Music", "components": { "AlwaysLoaded": {} } }
```

- `ComponentRegistry::register_builtins` registers it under the name `AlwaysLoaded`, so every program that reads scenes knows it.
- Reading and writing keep it as any component (criterion 7), and an instance adds it with `add` and takes it away with `remove` (REQ-SCENE-020, criterion 3). The build step reads the marks after the entities of every instance are put in, so it sees what the instance made of them.
- The description of the component types for the editor has it, as it has every built-in type.
- A spawned entity has the component, in a world and in a scene. Nothing reads it there (criterion 9).

**The build step** reads the marks in `WorldParts::of`, before it looks at sizes. An entity is always loaded for what it has itself in one of three ways:

| The entity has | It is always loaded | `WhyAlwaysLoaded` |
|---|---|---|
| The component `AlwaysLoaded` | With every entity under it | `Marked` |
| A component of a type that reaches everywhere | With every entity under it | `ReachesEverywhere` |
| A setting of the scene | Alone | `HasSetting` |

An entity with more than one of these has the reason that is higher in the table. Every entity under a marked entity, or under one with a component that reaches everywhere, has the reason `UnderAlwaysLoaded`. An entity that has an entity of the table somewhere under it, and is none itself, is always loaded alone, with the reason `OverAlwaysLoaded` (criterion 4). The entities under an entity that is always loaded alone are looked at one by one, as REQ-SCENE-034 does for an entity that is too large. The reasons of REQ-SCENE-034 and REQ-SCENE-040 stay as they were, so `WorldParts::always_loaded` has one of nine reasons for each entity, and its length is the number of criterion 8.

**A mark under a mark** (criterion 3) is `SceneError::MarkUnderMark`, with the id and the name of both entities. `WorldParts::of` and `BuiltWorld::build` return it, and the build of a pack stops with it. Only two entities with the component are an error. A `DirectionalLight` under a marked entity, a marked entity under a `DirectionalLight`, and an entity with both are built: the first of the two that is met from the top is the one that the report names as the reason.

**A type that reaches everywhere** (criterion 5) says so in its registration: `ComponentRegistry::always_loaded::<T>()`, after the type is registered. A game says it with `Game::always_loaded_component::<T>()`. The built-in registration says it for `DirectionalLight` and `Skybox`.

**The settings** (criterion 6). A setting of the scene is data that an entity carries, and a game reads the settings of a world from its always loaded part. So the entity that carries an `AmbientLight` or a `FogSettings` is always loaded, wherever it is. It is so alone: the setting says nothing about the entities under it, and each of them keeps its place in the grid. Before this issue such an entity was in the cell of its place, and the game did not find its settings.

**References** (REQ-SCENE-040, criteria 4 and 5) treat every entity that is always loaded in the same way, whatever the reason: a reference to a marked entity joins nothing, and a unit that a marked entity names is always loaded.

**In the pack and in a game** nothing changed: the marked entities are in the always loaded part of the world, which a game has in its running world while the world is open. A marked entity and the entities under it are one unit of that part, so they appear in one frame (REQ-SCENE-039).

**The report type has a new name.** The entry of the report for one entity was `AlwaysLoaded`. It is `AlwaysLoadedEntity` now, and `AlwaysLoaded` is the component.

**Limits.**

- A sun under the entity that holds a whole world makes that entity always loaded, alone, and nothing more. A mark on that entity makes the whole world always loaded. Nothing warns of it; the report shows it.
- A `PointLight` or a `SpotLight` without an end to its range is always loaded for its size (REQ-SCENE-034), not for its type.
- An entity that is not enabled is not spawned (REQ-SCENE-004), so its mark counts for nothing.

Tests: `crates/vibe-scene/tests/world_marks/` for the build step, the writing and the instances, `crates/vibe-engine/tests/world_marks.rs` for a pack and a game with a load point 200 units from the marked content, and one test in `crates/vibe-engine/src/game/tests.rs` for the method of `Game`.
