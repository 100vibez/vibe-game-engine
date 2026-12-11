# REQ-EDITOR-068: The viewport draws the scene with the engine's renderer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-068 |
| Area | Editor |
| Priority | High |
| Status | Proposed |
| Source | Issue #125 |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

The viewport SHALL draw the active scene with the renderer that a game uses, from the editor's camera: each entity with the mesh and the material that a game draws it with, lit by the lights of the scene, under its sky.

## Rationale

The editor draws the scene with its own small renderer (`crates/vibe-editor/src/entity_renderer.rs`). Every enabled entity is a unit cube in one flat colour (REQ-EDITOR-061) under a fixed light, whatever its `Mesh`, its model file, its textures, the lights of the scene or its sky. A light, a camera or an empty entity is a cube as well, and a plane or a sphere from the Create menu looks like a cube. What the user arranges in the editor is therefore not what the game shows, and a change of a material, a light or the sky shows nothing in the viewport (REQ-EDITOR-067, Notes).

## Acceptance criteria

1. With the overlays of REQ-EDITOR-071 turned off, the picture of the viewport is the picture that `HeadlessRenderer` makes of the same scene, at the same size, with the same renderer configuration and a scene camera with the same position, rotation, field of view and near and far planes as the editor's camera. The two pictures differ in no more than 0.5 % of their pixels by more than 2 levels of 255 in any channel.
2. Criterion 1 holds for a scene with the primitives Cube, Plane and Sphere, a `Mesh` from a model file with textured materials, a directional light, a point light and a sky.
3. An entity is drawn only when a game would draw it: an entity without a `Mesh`, such as a light, a camera or an empty entity, adds nothing to the picture of the scene; a disabled entity adds nothing.
4. A change of the scene by any operation of the editor (Inspector, gizmo, Hierarchy, Create menu, undo, redo, opening another scene tab) is in the picture of the next frame.
5. A scene that has no light is drawn lit by a light of the editor, so that its meshes can be seen. The light is not part of the scene: it is not saved, it is not in the Hierarchy, and it is gone as soon as the scene has a light of its own.
6. When nothing changes, the editor presents no new frame (REQ-EDITOR-005, criterion 4), and the picture it shows then is the one that criterion 1 compares, after the frames that the renderer's temporal effects need to settle.
7. A `Mesh` whose model file cannot be read leaves its entity out of the picture and puts a message that names the file in the Console; the rest of the scene is drawn.

## Verification

Tests on a GPU or a software driver with no window, in `crates/vibe-editor/tests/viewport_renderer.rs`, named `req_editor_068_*`. Criteria 1 to 3: the scene is drawn by `ViewportTarget` and by `HeadlessRenderer` and the pictures are compared pixel by pixel. Criterion 4: the picture changes after each operation and equals the picture of a fresh viewport of the changed scene. Criterion 5: a scene with one cube and no light has pixels of the cube brighter than the background, and the saved scene has no light. Criterion 6 is covered by `req_editor_005_idle_window_draws_no_frames` in `crates/vibe-editor/tests/window.rs` and by comparing the settled picture in criterion 1. Criterion 7: a scene with a missing model file is drawn and the Console has the message.

## Notes

What blocks it, as of `develop` at `1528638`:

- **Solved by REQ-RND-036** (`SceneRenderer`, `docs/decisions/ADR-0018-scene-renderer.md`): `vibe-engine` had no public way to draw a scene into a texture of the caller, on the caller's device, from a camera that is not in the scene. `HeadlessRenderer` (`crates/vibe-engine/src/render/headless.rs`) creates its own device (`RenderContext::new_headless`) and its own target, and looks through the `Camera` entities of the scene (`move_camera`). `spawn_scene_document`, `extract_scene_data` and `RenderState::render_graph_frame` are `pub(crate)`. The egui renderer can show only a texture of its own device, so the engine has to draw on the editor's device. The fields of `RenderContext` are public, so a context can be made from the editor's adapter, device and queue without a second device. The new entry point must not take types of `bevy_ecs` (ADR-0012) and must not grow `crates/vibe-engine/src/render/state.rs`, which is at its line limit.
- The editor requests its device with `wgpu::DeviceDescriptor::default()` (`crates/vibe-editor/src/window/gpu.rs`), which allows 4 bind groups. The engine's renderer needs 8, and block-compressed textures where the adapter has them (`RenderContext::request_device` in `crates/vibe-renderer/src/context.rs`, public since REQ-RND-036). The editor has to request its device with it.
- `vibe-editor` does not depend on `vibe-engine`. Adding the dependency changes `Cargo.lock`, which is a shared file and is changed under its own issue.
- **Solved by REQ-RND-036**: the engine spawns a world from a `SceneDocument` once, and the editor changes the document by commands. `SceneRenderer::show` takes the changed document and brings the world up to date (criterion 4).
- With temporal anti-aliasing a picture needs several frames to settle; criterion 6 asks the viewport to draw them before it stops.

Since pull request #420 (ADR-0015) the editor draws egui with its own painter (`crates/vibe-editor/src/window/egui_painter/`) instead of `egui-wgpu`. The editor's wgpu version no longer follows egui. None of the points above is changed by it.

This replaces the drawing of `EntityRenderer`. When it is implemented: REQ-EDITOR-003 (Notes), REQ-EDITOR-024 (criterion 5, the cube), REQ-EDITOR-028 (criterion 1, the cubes) and REQ-EDITOR-061 (the flat colour and its brightening) are changed or superseded in the same pull request. Picking and the gizmo follow REQ-EDITOR-069, the marking of the selection REQ-EDITOR-071.

The editor's camera has no exposure or post-processing of its own: the configuration is that of a game started with the default `RenderConfig`. Taking it from the project is a separate requirement.

The work is tracked in issue #321.
