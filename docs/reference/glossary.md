# Glossary

The words of the engine, each with one meaning. Code, requirements and documents use these words and no others for the same thing ([ADR-0012](../decisions/ADR-0012-ecs-border.md), decision 12).

## The rule for a name

- A name says what the thing is, in plain words.
- A word of the field is fine: one that papers and textbooks use, such as "entity", "mesh" or "shadow map".
- A word that one product made up is not used, even when many people know it.
- A new word of the engine is added to this page in the pull request that brings it in, and the pull request lists it as a choice for the maintainer.

## The running game

| Word | Meaning |
|---|---|
| World | Everything that exists in a running game: its entities, their components, and the resources |
| Entity | One thing of the world. It has no data of its own; it is what components belong to. `Entity` names it while the game runs, and is not written to files |
| Entity id | The lasting name of an entity, a UUID in the component `EntityId`. Files and tools use it |
| Component | Data of one kind that an entity can have, such as `Transform` |
| Resource | One value of a kind for the whole world, such as `Time` |
| System | A function that reads and changes the world. The engine runs the systems of an app in each frame |
| Startup system | A system that runs once, before the first frame |
| Query | What a system uses to go over the entities that have certain components |
| Commands | Changes to the world that a system asks for and that are done after it has run |
| Event | A value that says that something happened. One system sends it and others read it |
| Plugin | A unit that adds resources and systems of one part of the engine, or of a game, to an app |
| Pose | A position and a rotation, without a scale |
| Drawn pose | Where the picture shows a body: between its poses before and after the last fixed step. `Transform` has the pose after it |
| App | The world together with its systems and its window loop |
| Game | The short way to make an app with every part of the engine in it: `Game::new()` |

## Scenes

| Word | Meaning |
|---|---|
| Scene | A set of entities with their components, kept as data: a level, or a part that is used many times |
| Scene file | A scene as JSON text, the form that people and the editor change |
| Component registry | The one place that knows each component type by name: how it is read from a file, written, and put on an entity |
| Spawn | To make the entities of a scene, or one entity, in the world |
| Instance of a scene | A [scene placed inside another](../scenes/scene-format.md#a-scene-inside-a-scene) with changes local to that placement. |
| Build step | The [packaging step](../shipping/package.md) that turns editable scenes and assets into runtime data. |
| Runtime form | A scene or an asset as the build step wrote it |
| Cell | A grid region of a [packed world](../scenes/scene-driven-games.md#a-world-that-is-loaded-in-parts) that can load independently. |
| Load point | A position, such as the player’s camera, around which a packed world loads cells. |

## Assets

| Word | Meaning |
|---|---|
| Asset | Data that a game loads from a file: a texture, a mesh, a material, a sound, a scene |
| Handle | A value that refers to an asset. Many components can hold a handle to the same asset |
| Asset pack | One file that holds many assets in their runtime form (`.vpack`) |
| Project | The folder of a game: its assets, its scenes and its settings |

The words of the renderer are in the [rendering documents](../rendering/overview.md).

## Words that are not used

| Not this | But this | Why |
|---|---|---|
| prefab | scene, or instance of a scene | Any scene can be placed inside another. There is no second kind of thing |
| cook, cooked | build, built; build step | The plain word for the same work |
| streaming source | load point | Says what it is: a point that the world is loaded around |
