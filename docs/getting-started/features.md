# Features

What the engine can do today. Each section links to the page that describes the feature and its limits.

## Core

| Feature | State |
|---|---|
| Entity component system | Entities, components, resources, systems, queries, on an ECS library that is private to the engine |
| App and plugins | A frame of six phases, with an order between systems; startup systems; a fixed step; events |
| Transforms and hierarchy | Parent and child entities; world transforms are computed each frame |
| Scenes | Built in code or loaded from `.vscene` files, with instances of other scenes, and packed for a build. A game loads and changes scenes without stopping a frame |
| Ending | A game asks to end with `EndRequest`; the app closes the window after that frame |
| Assets | glTF models; PNG and JPEG textures; sounds; settings of an asset in a `.vmeta` file beside it; packs |

See [Architecture Overview](../architecture/overview.md), [The App and the Frame Loop](../architecture/app-and-frame-loop.md), [Scene Format](../scenes/scene-format.md) and [Scene-Driven Games](../scenes/scene-driven-games.md).

## Rendering

| Area | Features |
|------|----------|
| Lighting | Physically based shading; directional, point and spot lights in [physical units](../rendering/light-units.md); light from a built-in sky, and the air between the camera and the surfaces (aerial perspective) |
| [Indirect light](../rendering/ibl.md#indirect-light) | Light probes updated with rays, off by default, with volumes of denser probes for rooms; reflection probes placed by hand |
| Shadows | Cascaded shadow maps, point and spot light shadows, contact shadows |
| Materials | Five texture types, transparency, alpha cutoff |
| [Sprites](../rendering/sprites.md) | Pictures and parts of pictures in the world, with their own colours, sorted by depth, many of them drawn at once; sprites that face the camera; layers that follow the camera by a part. A camera that keeps pixel art sharp at every size of the window. Sprites are not lit |
| [Sheets and frame lists](../rendering/sheets.md) | Cells and named parts of a picture in a text file, and lists of frames with times that sprites play |
| [Tile maps](../rendering/tile-maps.md) | Layers of tiles from a text file, each one entity, drawn in blocks; a game changes single tiles |
| Effects | SSAO, screen-space reflections, bloom, fog lit by the sun and the sky |
| Final image | ACES, AgX, Filmic or Reinhard tone mapping; exposure set by hand or automatic, and local to bright regions; FXAA or TAA |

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

Rigid bodies and colliders on Rapier 3D, simulated in the fixed step by `PhysicsPlugin`, which is part of `DefaultPlugins`: dynamic, static and kinematic bodies; box, sphere and capsule colliders among others; forces and impulses; gravity scale, damping, locked axes, continuous collision detection and collision groups; collision events, and an event with the point, the normal, the impulse and the relative speed when a contact starts with force; ray casts; characters that walk, climb steps and slopes, jump and push boxes. The picture shows a moving body between its last two steps, so it moves evenly at any rate of the display. Bodies and colliders can come from a scene file.

Physics in 2D runs on Rapier 2D in the same way, with its own components, a character controller, colliders solid from one side and colliders made from the tiles of a tile map; its components can come from a scene file too.

Not there yet: a contact that lasts, such as sliding or rolling, has no event of its own; there are no joints; one-way colliders are in 2D only. See [Physics](../systems/physics.md).

## Audio

Sounds and music from WAV and Ogg Vorbis files, played once or in a loop, decoded at once or while they play, by `AudioPlugin`, which is part of `DefaultPlugins`: volume and pitch for each sound, volumes for music, effects and all sounds, and sounds placed in the world, quieter with distance and from the left or the right of the listener on the camera. The components `AudioSource` and `AudioListener` can come from a scene file. Without a sound device a game runs and plays nothing.

The files of sounds are assets: read and decoded on the loading threads, shared between sources, removed when no source uses them, and read from packs; a source plays once its sound is loaded. With the default buffer of the device, a sound is heard about 36 ms after it is asked for on Linux; a game can change the buffer. At most 32 sounds play at once by default, a number that a game can change: when more start, the quietest effect, or one of a lower priority, gives way and fades out, and music never does.

The engine can also compute a sound while it plays: an `AudioSource` that names a `.vsound` file plays one voice described in it, a little different at each play, with the same volumes, groups and place in the world as a file. It computes the hit on a surface from a `.vsurface` file, a speed, a size and a seed; nothing plays a hit yet.

Not there yet: no MP3, FLAC or Opus; no effects such as reverb or Doppler; no music of notes in patterns; hits are not played. See [Audio](../systems/audio.md).

## Editor

A native application for making the scenes of a game: a viewport that draws as the game does, in 3D or in a 2D mode; a hierarchy, an inspector that edits the components the game defines, an environment pane for the sky, sun, fog and exposure, an asset browser; move, rotate and scale tools, undo and redo, and several scenes open in tabs.

Play builds the program of the game and runs it in the viewport. The scene stays editable while it plays, and each edit reaches the running game, as do changed content files and shaders. The editor builds the game in the background when its code changes, and File > Build makes the game as players get it. See the [Editor Overview](../editor/overview.md) and [Projects and Scenes](../editor/projects-and-scenes.md).

## User interface

The editor's interface is drawn with egui. Games have menus of their own: the component `Menu` is a column of buttons and labels on a panel, in code or in a scene file, with a look that the game sets. The mouse and the keyboard move the focus and press the buttons, the game gets the name of the pressed button and each move of the focus as events and can give its own keys to the menus, and a shown menu keeps the input that it uses from the game. Games can also show text at a place on the screen with `TextOnScreen` and at an entity in the world with `TextInWorld`; the engine has its own fonts and layout (`vibe-text`). Not there yet: gamepads, layouts other than a column, sliders, text fields and scrolling. See [User Interface](../systems/ui.md) and [Text](../systems/text.md).

## Platforms

The engine is developed on Linux and macOS: CI builds and tests it on Linux, and the renderer is measured on an Apple M5 and on Linux with an NVIDIA card. Windows is expected to work but is not tested. Web and mobile are not supported. See [Technical Specifications](specs.md).
