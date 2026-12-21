# ADR-0018: A program with its own window draws a scene through `SceneRenderer`, and the editor depends on `vibe-engine`

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-12: the pull request that added this record (#501) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-12 |
| Serves | REQ-RND-036, REQ-EDITOR-068. Issue #321 |

## Context

The viewport of the editor draws coloured cubes. REQ-EDITOR-068 asks for the picture that a game draws. Four things are in the way:

- The code that turns a scene into a picture is in `vibe-engine`, and is not public. `HeadlessRenderer` is, but it makes a device and a texture of its own and looks through a camera of the scene. The editor can show only a texture of its own device.
- The renderer needs a device with more than the default limits: 8 groups of bindings, and compressed textures where the GPU has them. The function that asks for such a device is private in `vibe-renderer`.
- A world is spawned from a scene once. The editor changes the scene all the time.
- `vibe-editor` does not depend on `vibe-engine`.

## Options considered

### 1. Make the parts public

`spawn_scene_document`, `extract_scene_data` and `RenderState::render_graph_frame` become public, and the editor puts them together as `HeadlessRenderer` does.

- No new type.
- The order of the steps (transforms, reading the world, loading, drawing, pictures that failed) is written twice. It changes with the renderer, and a mistake shows as an editor that differs from the game.
- The functions take a `World`, which is a type of the ECS library underneath (ADR-0012).

### 2. Give `HeadlessRenderer` a device and a target from outside

- One type for both uses.
- It is made for tests and tools: it owns its target, reads the picture back and gives an image. The editor needs none of that, and every one of its functions would have two meanings.

### 3. A type that draws a scene into a texture of the caller

`SceneRenderer` owns the world and the renderer. `HeadlessRenderer` becomes a small type around it that adds the device, the texture and the reading back.

- The steps of a frame without a game are written once.
- One more public type.

### 4. The editor draws through `Game`

- The engine's plugins, its frame loop and its window would run inside the editor, which has a frame loop and a window of its own (ADR-0002), and the systems of a game would run while the scene is edited.

## Decision

Option 3.

- **`vibe_engine::render::SceneRenderer`** has five functions: `new`, `show` (a `SceneDocument`), `look_from` (a position, a rotation and a `Camera`), `resize` and `draw` (a view of a texture, and the seconds since the last picture). None takes or gives a type of the ECS library. `draw` takes a `wgpu::TextureView`: the caller is a crate of the workspace (ADR-0016), or a program that uses the same `wgpu` as the engine.
- **`RenderContext::request_device`** becomes public, and **`RenderContext::on_device`** makes a context from what the caller has. A program asks for its device with the first and gives it to the second, so the limits are written in one place.
- **Changes of the scene.** The caller gives the whole scene whenever it may have changed, and the renderer compares it with the one it shows. When only transforms differ, it moves the entities. Any other change spawns the scene again. The caller does not say what changed, so it cannot forget to.
- **The editor depends on `vibe-engine`.** It comes with the pull request that implements REQ-EDITOR-068. The editor then builds everything that a game builds, and what it draws is what a game draws. `vibe-engine` does not depend on the editor, and the editor still runs no `Game`.

## Consequences

- The picture of the editor and that of the tests come from the same code. A test compares them byte by byte (REQ-RND-036, criterion 1).
- Dragging an entity costs a comparison and a move. Changing a material or a light spawns all entities again in each step of the change, and the renderer makes its table of objects again. The models, the pictures and their copies on the GPU are kept. If this is too slow for a large scene, `show` can change single entities with `SceneSpawner::update_entity`; its callers do not change.
- Reading files happens while `draw` runs. The first picture of a scene with large models is late, and the interface of the editor waits for it.
- A scene is kept twice, in the caller and in the renderer, to find what changed.
- `vibe-editor` takes longer to build, because it waits for `vibe-engine` and `vibe-physics`.

## Not decided here

- How the caller learns which files could not be read (REQ-EDITOR-068, criterion 7). Decided in ADR-0020.
- Drawing over the picture with its depth: the grid and the outline of the selection (REQ-EDITOR-071). Decided in ADR-0020.
- Several views of one scene in one frame.
