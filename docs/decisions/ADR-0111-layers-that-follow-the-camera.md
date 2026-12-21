# ADR-0111: A component moves the sprites and tile layers under it by a part of the place of the camera, in the rows of sprites and in the shader for tiles

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#888) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-070. Issue #849, example 1 of [ADR-0014](ADR-0014-2d-games.md) ("layers that move at other speeds, for the feeling of depth") |

## Context

A 2D level often has layers far behind it, such as clouds or hills, that go by slower than the level when the camera moves, and sometimes layers in front that go by faster. With a camera without perspective the depth of a layer gives no such effect. Before this, a game moved those layers itself in each frame; the platformer of #802 left them out.

Checked on `develop` at 90976a4e:

- Sprites ([ADR-0038](ADR-0038-sprites.md)) are read from the world in each frame into rows of 72 bytes. Only the rows that differ from the frame before are sent ([ADR-0102](ADR-0102-many-sprites.md)).
- A tile layer ([ADR-0081](ADR-0081-tile-maps.md)) is cut into blocks of 16 × 16 tiles whose rows are made once and kept on the GPU. A layer whose place changes makes all its blocks again. The blocks that the camera sees are found from their corners in the world. For motion vectors a block stands still.
- The camera of the frame is read in the extraction, after all systems of the frame, at its place between two steps of physics (`StepPoses`, REQ-PHYS-003). With a `PixelArtView` it is drawn at the nearest whole pixel of the art (REQ-RND-051).
- The viewport of the editor draws a scene with a camera of its own, given to `SceneRenderer`.

What has to be decided: what a game writes, where the move is made, what it means for pixel art and for a camera with perspective.

## Options considered

### 1. What a game writes

1. **A component of its own, `Parallax { factor: [x, y] }`**, on an entity. It moves the sprites and tile layers of the entity and of all entities under it. Of two such components, the nearer one counts.
2. **A field of `Sprite` and of `TileLayer`**, such as `follow: [f32; 2]`.

**Recommendation: 1.** A layer of a level is often several things: a tile layer, and sprites of trees or clouds beside it, under one parent. One component on the parent moves them together; a field would have to be set, and kept equal, on each. It also keeps `Sprite` and its row unchanged, which other work changes at the same time (#879). The cost is a walk down the children of each entity with the component in each frame, which is the number of things in the layers.

The meaning of the factor: 1 is as the world (as without the component), 0.5 half as far, 0 not at all (the layer stays on the screen), above 1 faster than the world (things in front). A layer is drawn moved by `(1 - factor)` times the place of the camera, along the right and the up of the camera. With the camera at the origin of the world, a layer is where its transform puts it. A game that wants it where its transform puts it at another place of the camera moves the transform by `-(1 - factor)` times that place; the platformer does that for its start.

The transform does not change, and nothing else reads the move: physics, sounds and `CameraView` see the layer where its transform puts it. The component moves sprites and tile layers only; models, texts in the world and lights on the same entities stay where they are. Each can follow when a game needs it.

### 2. Where the move is made

1. **In the extraction**: the place of each sprite and layer is moved before its rows are made. Rows of things that follow the camera change in each frame in which the camera moves.
2. **In the shader**: a move for each draw call, from a uniform; the rows stay as they are.
3. **A system of the game's frame** that moves the transforms. It runs before or after the system that moves the camera; before, the layer is a frame late. It also changes the transforms that physics and the editor read.

Measured with `time_of_layers_that_follow_the_camera` (`crates/vibe-engine/tests/render_features/sprites/parallax_cost.rs`): a view of 480 × 270 pixels, the test build of the workspace, Intel Core i7-9700K, NVIDIA GeForce RTX 2080 SUPER, Linux, Vulkan. The camera moves by a part of a unit in each frame. The time is the whole frame until the GPU has finished it, the median of 60 frames, the lowest of three runs, in milliseconds. "Sent" is all that the frame sends, also the views.

| What | Still | Camera moves | Sent while it moves |
|---|---|---|---|
| A tile layer of 256 × 256 tiles (50 blocks in view), in the world | 0.35 | 0.35 | 880 bytes |
| The same layer at 0.5, moved in the shader (option 2) | | 0.36 | 1,392 bytes |
| The same layer moved where its rows are made (option 1): measured as a layer whose transform moves in each frame | | 3.38 | 4.7 MB |
| 1,000 sprites of 8 × 8 units, in the world | 0.36 | 0.37 | 880 bytes |
| The same sprites at 0.5, moved in the extraction (option 1) | | 0.50 | 73 KB |

**Recommendation: 1 for sprites, 2 for tile layers.** A tile layer keeps its blocks on the GPU so that a still map costs nothing; moving it in the extraction makes all its blocks again in every frame (3 ms and 4.7 MB for a map of 256 × 256). In the shader it costs one uniform of 32 bytes for each layer. Sprites are read and compared in every frame anyway (ADR-0102), so a moved sprite costs what a sprite that the game moves costs: its row. A thousand sprites in a far layer cost 0.13 ms and 72 KB in each frame in which the camera moves; a layer of clouds has some dozens. Doing it in the shader for sprites too would split their draw calls by the move and change the row or the order of the rows; it can come when a game has many thousands of sprites in such layers.

Option 3 is not taken: a frame late, or an order between systems of the game that the engine cannot see; and the transforms would no longer say where things are in the world.

**How the same frame is guaranteed.** The move is computed in the extraction, from the camera that the frame is drawn from, after every system of the frame has run. That is the place that the picture uses for the camera: between two steps of physics when the camera follows a body, and before it is put on whole pixels of the art. No system and no order of systems is involved.

**The shader.** The pass of the sprites gets a third binding in group 0: a uniform with the move of a draw call now and in the frame before, chosen by a dynamic offset. The moves of a frame are written into one buffer, the first one zero, so a frame in which nothing follows the camera writes it once and never again. The vertex shader adds the move to the place of a vertex, now and before, so motion vectors are right for temporal anti-aliasing: a block remembers the move of the frame before. Sprites and blocks without a move use the first one.

**What the camera sees.** The blocks of a layer that the camera sees are chosen with their corners moved, and sorted by the depth of their moved middles.

### 3. Pixel art

With a `PixelArtView`, the move along each side is rounded to whole pixels of the art in the same way as the camera is (halves up). So a layer at whole pixels stays on them, a layer at 0 stays on the same pixels of the screen as the camera moves, and a layer at 0.5 goes by one pixel of the art for every two of the camera. A sprite is put on the grid after it is moved, as before.

Without the rounding, a layer at 0.5 would be at half pixels of the art for every other place of the camera: its pixels would shimmer or change size.

### 4. A camera with perspective

1. **The same rule**: the move is along the right and the up of the camera, by the part of its place along them. A move of the camera along its view moves no layer.
2. **Only for cameras without perspective**, with a warning otherwise.

**Recommendation: 1.** It is defined, the same for both, and a 2D game in front of a 3D background (example 6 of ADR-0014) can use it for layers that the perspective alone does not separate enough. With perspective, a layer at 0 stays on the screen only while the camera moves in its own plane; the depth of the layer adds its own parallax on top. The documentation says so.

### 5. Which cameras

Only the camera of the scene that the frame is drawn from, as a game draws it, moves layers. A camera that a program gives to `SceneRenderer`, as the viewport of the editor does, moves none: the editor shows a layer where its transform puts it, where its gizmo and picking find it. A frame without a camera moves none.

## Consequences

- A game writes one component on the parent of a layer. The platformer's clouds go by at half the speed of the level.
- The sprite pass has one more binding, and one more uniform buffer of 16 KB with the first sprite. The frames of the 3D scenes do not change (`tools/benchmark/counts.json`), and the pictures of the tests of sprites and tile layers stay the same, byte for byte.
- A camera that moves sends the rows of the sprites that follow it.
- What a click finds through `CameraView` is a point of the world; a game that wants the point in a layer subtracts the move of the layer.

## Public names

For the maintainer to choose. An alternative is in brackets where there is a real one.

- `vibe-engine`: `Parallax` (`ScrollSpeed`, `FollowsCamera`) with the field `factor` (`speed`) and `new`. Its default is 0.5 and 0.5, so that adding it in the editor shows a change at once (1 and 1 would do nothing until it is set).
- `vibe-renderer`: `SpriteShift` with `now` and `before`, and the field `SpriteRun::shift`.
- `vibe-editor`: `NewComponent::Parallax`.

## Not decided here

- Texts in the world, models and lights that follow the camera by a part.
- Layers that repeat without end, such as a sky that wraps around.
- A move in the shader for sprites, for games with many thousands of them in such layers.
