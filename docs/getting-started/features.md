# Features

What the engine can do today. Each section links to the page that describes the feature and its limits.

## Core

| Feature | State |
|---|---|
| Entity component system | `bevy_ecs` 0.15: entities, components, resources, systems, queries |
| App and plugins | A frame of six phases, with an order between systems; startup systems; a fixed step; events |
| Transforms and hierarchy | Parent and child entities; world transforms are computed each frame |
| Scenes | Built in code or loaded from a JSON file; a scene cannot be changed for another while the game runs |
| Assets | glTF models; PNG and JPEG textures |

See [Architecture Overview](../architecture/overview.md) and [Scene Format](../architecture/scene-format.md).

## Rendering

| Area | Features |
|------|----------|
| Lighting | Physically based shading; directional, point and spot lights; light from a built-in sky |
| Shadows | Cascaded shadow maps, point and spot light shadows, contact shadows |
| Materials | Five texture types, transparency, alpha cutoff |
| Effects | SSAO, screen-space reflections, bloom, fog |
| Final image | ACES, AgX, Filmic or Reinhard tone mapping; exposure; FXAA or TAA |

See the [rendering guide](../rendering/overview.md) for how to use them and for their limits. The [feature matrix](../rendering/feature-matrix.md) compares them with everything that a modern rendering engine offers.

## Input

| Device | State |
|---|---|
| Keyboard | Pressed, just pressed and just released, per key |
| Mouse | Position, movement, buttons, scroll wheel |
| Touch | Multiple touches |
| Gamepad | Not supported |

Known input defects and missing parts are recorded as requirements REQ-INPUT-001 to 007 in the [requirements index](../requirements/catalog.md).

## Physics

Rigid bodies and colliders on Rapier 3D, simulated in the fixed step by `PhysicsPlugin`, which is part of `DefaultPlugins`: dynamic, static and kinematic bodies; box, sphere and capsule colliders among others; forces and impulses; gravity scale, damping, locked axes, continuous collision detection and collision groups; collision events; ray casts. Bodies and colliders can come from a scene file.

Not there yet: the drawn pose is not interpolated between two steps, `ContactForceEvent` is never sent, and there are no joints or character controller. See [Physics](../systems/physics.md).

## Audio

Not implemented.

## Editor

A native application for arranging the entities of a scene: a viewport, a hierarchy, an inspector, an asset browser, move, rotate and scale tools, undo and redo, and several scenes open in tabs.

It is at an early stage. The viewport does not use the engine's renderer, the Play button runs nothing, and the Inspector cannot add physics components yet. See the [Editor Overview](../editor/overview.md).

## UI framework

`vibe-ui` is a retained-mode widget toolkit with flexbox and grid layout, written for the editor: containers, panels, buttons, text boxes, trees, property grids, menus, tabs and split panels. The editor now uses egui instead. The toolkit is not connected to the engine, apart from the text of the debug overlay, so a game has no UI yet. See [UI Framework](../systems/ui.md).

## Platforms

The engine is developed on Linux and macOS: CI builds and tests it on Linux, and the renderer is measured on an Apple M5 and on Linux with an NVIDIA card. Windows is expected to work but is not tested. Web and mobile are not supported. See [Technical Specifications](specs.md).
