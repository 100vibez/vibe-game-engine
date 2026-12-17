# Vibe Game Engine

Vibe is a Rust engine for 2D and 3D games. Build a scene in code or in the editor, then add game behaviour with Rust systems. The editor uses the engine renderer and can show the running game in its viewport.

This book follows development toward the first release. Use the [platform table](getting-started/specs.md#platforms) to check which systems have been tested.

## Where to start

| If you want to | Read |
|---|---|
| Run an example and write a first program | [Quick Start](getting-started/quick-start.md) |
| Create a 2D or 3D project and connect Rust to the editor | [Your first project](getting-started/first-project.md) |
| Test a standalone build | [Package and launch](shipping/package.md) |
| Change engine revisions or recover from a missing asset | [Upgrade a project](shipping/migrate.md) or [Troubleshooting](reference/troubleshooting.md) |
| Make a game with sprites, menus and sound | [A Small 2D Game](getting-started/a-small-2d-game.md) |
| See what the engine can do today | [Features](getting-started/features.md) |
| Know the technology, the crates and the supported platforms | [Technical Specifications](getting-started/specs.md) |
| Use the scene editor | [Editor Overview](editor/overview.md) |

## The rest of this book

| Section | Contents |
|---|---|
| Architecture | [How the engine is put together](architecture/overview.md), [the app and the frame loop](architecture/app-and-frame-loop.md) and the [entity component system](architecture/ecs.md) |
| Scenes | The [scene file format](scenes/scene-format.md), [building a game from scenes](scenes/scene-driven-games.md) and the [features of a scene system](scenes/scene-features.md) |
| Rendering | [What the renderer draws](rendering/overview.md) and how to use [materials](rendering/materials.md), [shadows](rendering/shadows.md), [sky lighting](rendering/ibl.md) and [post-processing](rendering/post-processing.md) |
| Systems | [Audio](systems/audio.md), [Input](systems/input.md), [Physics](systems/physics.md), [Text](systems/text.md) and [User Interface](systems/ui.md) |
| Reference | [API documentation](reference/api.md) generated from the source |
| Requirements | [What the engine must do](requirements/README.md), with the state of each requirement in the [index](requirements/catalog.md) |

The requirements describe intended behaviour. Check the status of each record before relying on it. The [features guide](getting-started/features.md) is the starting point for what you can use today.
