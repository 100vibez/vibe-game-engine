# ADR-0020: `SceneRenderer` gives the depth of a picture, and says what is missing in it

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-12: the pull request that added this record (#518) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-12 |
| Serves | REQ-RND-037, REQ-EDITOR-068, REQ-EDITOR-071. Issue #321 |

## Context

The editor draws a scene with `SceneRenderer` (ADR-0018). That record left two things open:

- The editor draws a grid over the picture. Things of the scene have to hide the grid behind them. It also draws a line around what is selected, also where another thing hides it.
- The editor has to tell which files could not be read, and that entities are left out when the GPU has no room for them.

The depth texture of the frame is not fit for the first. It has the size that is drawn (`RenderConfig::render_scale`), not that of the picture, and temporal anti-aliasing moves it by a part of a pixel in each frame. A grid tested against it would tremble. It also has no shape of an entity that is hidden.

## Options considered

### 1. Make the depth texture of the frame public

- No extra drawing.
- The caller has to undo the jitter and the scale. The edges of things tremble or have steps.
- It says nothing about the shape of one entity, so a second way is needed for the selection.

### 2. The renderer calls the program in the middle of a frame

A function of the caller gets the encoder, the colour and the depth before tone mapping.

- The lines of the program are in the light of the scene: exposure, bloom and tone mapping change their colours, and temporal anti-aliasing blurs them.
- The inside of the frame becomes a public surface, and the passes could no longer change freely.

### 3. The renderer draws the grid and the selection

- The engine gets a feature that only an editor needs.

### 4. The renderer draws the depth once more, when it is asked to

`SceneRenderer::draw_depth` draws the objects of the last picture into a depth texture of the caller, from the same camera without the jitter. `draw_depth_of` does it for chosen entities only.

- The frame does not change, and a program that does not ask pays nothing.
- The caller chooses the size.
- The objects are drawn once more. It is depth only, with the same table and the same draw calls as a shadow map.

### For what is missing

The renderer knows both after each picture. It can write to the log (as today), return it from `draw`, or keep it until it is asked. A program cannot read the log. `draw` is called for every picture, and what is missing changes seldom.

## Decision

Option 4, and the renderer keeps what is missing:

- `SceneRenderer::draw_depth(&TextureView)` and `SceneRenderer::draw_depth_of(&TextureView, &[Uuid])`. The format is the constant `vibe_renderer::OBJECT_DEPTH_FORMAT`. The pipelines are made at the first call.
- `SceneRenderer::failures()` gives the files of the shown scene that could not be read, as `AssetFailed`, the type that a game already gets as an event.
- `SceneRenderer::left_out()` gives the ids of the entities for which there was no room. The table of objects now stops at the limit of the device, where it went over it before.
- `SceneRenderer::set_room()` sets a smaller limit, because no test can fill the memory of a GPU.

The public functions take `wgpu::TextureView`, as `SceneRenderer::draw` does. The editor is a crate of the workspace, so ADR-0016 allows it. No type of the ECS library is in them (ADR-0012).

## Consequences

- With a grid and a selection the editor draws the depth of the scene once more, and that of the selection, in each picture. It draws pictures only when something changes.
- Things that are transparent are not in `draw_depth`, so the grid is drawn over glass. The same is true for the depth of the frame.
- Text in the world and the sky are not objects of the table, so they are not in the depth.

## Not decided here

- Several views of one scene in one frame.
