# Features

What the engine can do today. Each section links to the page that describes the feature and its limits.

## Core

| Feature | State |
|---|---|
| Entity component system | Entities, components, resources, systems, queries, on an ECS library that is private to the engine |
| App and plugins | A frame of six phases, with an order between systems; startup systems; a fixed step; events |
| Transforms and hierarchy | Parent and child entities; world transforms are computed each frame |
| Scenes | Built in code or loaded from a JSON file; a scene cannot be changed for another while the game runs |
| Assets | glTF models; PNG and JPEG textures |

See [Architecture Overview](../architecture/overview.md) and [Scene Format](../scenes/scene-format.md).

## Rendering

| Area | Features |
|------|----------|
| Lighting | Physically based shading; directional, point and spot lights; light from a built-in sky |
| Shadows | Cascaded shadow maps, point and spot light shadows, contact shadows |
| Materials | Five texture types, transparency, alpha cutoff |
| [Sprites](../rendering/sprites.md) | Pictures and parts of pictures in the world, with their own colours, sorted by depth. A camera that keeps pixel art sharp at every size of the window |
| [Sheets and frame lists](../rendering/sheets.md) | Cells and named parts of a picture in a text file, and lists of frames with times that sprites play |
| [Tile maps](../rendering/tile-maps.md) | Layers of tiles from a text file, each one entity, drawn in blocks; a game changes single tiles |
| Effects | SSAO, screen-space reflections, bloom, fog |
| Final image | ACES, AgX, Filmic or Reinhard tone mapping; exposure; FXAA or TAA |

See the [rendering guide](../rendering/overview.md) for how to use them and for their limits. The [feature matrix](../rendering/feature-matrix.md) compares them with everything that a modern rendering engine offers.

## Input

| Device | State |
|---|---|
| Keyboard | Pressed, just pressed and just released, for every key that the window library names |
| Mouse | Position, movement of the pointer, motion of the mouse itself, buttons, scroll wheel; the cursor held and hidden in the window |
| Points of the world | The ray that is seen at a point of the window, the plane that it meets, and the place of a point of the world in the window, with both kinds of camera |
| Touch | Multiple touches |
| Gamepad | Not supported |
| Actions | Named actions that are pressed, or have a value from two or four keys or from the motion of the mouse; their bindings read from a file |
| Recording | The input of a run recorded frame by frame to a file, and played again in place of the devices with a fixed time step |

See [Input](../systems/input.md). Missing parts are listed there, and recorded as requirements of the area `INPUT` in the [requirements index](../requirements/catalog.md).

## Physics

Rigid bodies and colliders on Rapier 3D, simulated in the fixed step by `PhysicsPlugin`, which is part of `DefaultPlugins`: dynamic, static and kinematic bodies; box, sphere and capsule colliders among others; forces and impulses; gravity scale, damping, locked axes, continuous collision detection and collision groups; collision events; ray casts; characters that walk, climb steps and slopes, jump and push boxes. The picture shows a moving body between its last two steps, so it moves evenly at any rate of the display. Bodies and colliders can come from a scene file.

Not there yet: no event reports the force of a contact, and there are no joints. See [Physics](../systems/physics.md).

## Audio

Sounds and music from WAV and Ogg Vorbis files, played once or in a loop, decoded at once or while they play, by `AudioPlugin`, which is part of `DefaultPlugins`: volume and pitch for each sound, volumes for music, effects and all sounds, and sounds placed in the world, quieter with distance and from the left or the right of the listener on the camera. The components `AudioSource` and `AudioListener` can come from a scene file. Without a sound device a game runs and plays nothing.

The files of sounds are assets: read and decoded on the loading threads, shared between sources, removed when no source uses them, and read from packs; a source plays once its sound is loaded.

Not there yet: no MP3, FLAC or Opus, and no effects such as reverb or Doppler. See [Audio](../systems/audio.md).

## Editor

A native application for arranging the entities of a scene: a viewport, a hierarchy, an inspector, an asset browser, move, rotate and scale tools, undo and redo, and several scenes open in tabs.

It is at an early stage. Its viewport draws a scene as a game does, but the Play button runs nothing yet. See the [Editor Overview](../editor/overview.md).

## User interface

The editor's interface is drawn with egui. Games have menus of their own: the component `Menu` is a column of buttons and labels on a panel, in code or in a scene file, with a look that the game sets. The mouse and the keyboard move the focus and press the buttons, the game gets the name of the pressed button as an event, and a shown menu keeps the input that it uses from the game. Games can also show text at a place on the screen with `TextOnScreen` and at an entity in the world with `TextInWorld`; the engine has its own fonts and layout (`vibe-text`). Not there yet: gamepads, layouts other than a column, sliders, text fields and scrolling. See [User Interface](../systems/ui.md) and [Text](../systems/text.md).

## Platforms

The engine is developed on Linux and macOS: CI builds and tests it on Linux, and the renderer is measured on an Apple M5 and on Linux with an NVIDIA card. Windows is expected to work but is not tested. Web and mobile are not supported. See [Technical Specifications](specs.md).
