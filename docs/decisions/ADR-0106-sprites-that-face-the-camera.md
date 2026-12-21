# ADR-0106: The shader turns sprites that face the camera, and the row keeps their sides in the plane they face

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#879) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-068. Issue #799, example 6 and the list "Later" of [ADR-0014](ADR-0014-2d-games.md) |

## Context

Example 6 of ADR-0014 is a 3D scene with flat pictures in it: characters as sprites that always face the camera, trees as pictures in a forest. Issue #799 leaves two things open: the name of the setting, and whether the shader or the extraction turns the sprite.

Checked on `develop` at dad92a93:

- A row of a sprite has 72 bytes: the sides of a pixel in the world (`right`, `down`), the place of the anchor, the anchor, the rectangle, the colour and the place of the picture in its draw call (`SpriteRow` in `crates/vibe-renderer/src/sprite/row.rs`). The extraction makes it from the world matrix of the entity.
- Only the rows that differ from those of the frame before are sent ([ADR-0102](ADR-0102-many-sprites.md)). With temporal anti-aliasing, a second buffer keeps the `SpritePlace` (36 bytes) of each sprite in the frame before.
- The order is by the depth of the anchor along the view (`order_of` in `crates/vibe-engine/src/render/sprites.rs`). It does not depend on how the sprite is turned.
- With `PixelArtView`, the engine moves the anchor of each row on the grid of the art, and, when the sides of a pixel are whole pixels of the grid, moves the sprite so that its edges are on the grid (`ArtGrid::place` in `crates/vibe-engine/src/render/extraction/pixel_art.rs`).
- A text in the world has `facing: TextFacing::Camera` (`crates/vibe-renderer/src/text/world_component.rs`). The extraction turns it: it takes the rotation of the camera in place of that of the entity, and keeps the scale and the place (`View::place` in `crates/vibe-engine/src/render/text/world.rs`). Its quads are made again whenever its place changes.
- The editor hits a sprite in its rectangle, which it makes from the row of the engine (`SpriteRect` in `crates/vibe-editor/src/shapes/sprite.rs`), in its 2D mode and in 3D.

## Options considered

### 1. Which facings

1. **One: to the camera.** It covers particles and grass from above; a tree tilts back when the camera looks down at it.
2. **Two: to the camera, and to the camera around the vertical axis.** Trees and characters stay upright; particles face the camera fully.
3. **Also around any axis that the entity gives**, such as a beam of light along its direction.

**Recommendation: 2.** Example 6 names both kinds. Option 3 is for effects that the engine does not have yet; it can be a third value later.

The vertical axis is +Y of the world, the up of the engine. Both facings turn the sprite to a plane of the view, not towards the point where the camera is: so sprites that face the camera are parallel to each other, neighbours never cut through each other, they look the same in every part of the view, and their sides do not change when the camera only moves. A text in the world does the same.

### 2. Where the sprite is turned

1. **In the extraction.** The row is made with the axes of the camera, as for a text. The shader stays as it is. But the row of every facing sprite changes whenever the camera turns, and is sent: ADR-0102 sends only what changed, and a camera that looks around is the common case of a 3D game. The rows are then those of one camera: the frame of another camera, as a view in the editor beside the game, needs other rows. The places of the frame before, for the motion of temporal anti-aliasing, are turned with the camera of that frame, as they should be.
2. **In the shader.** The row keeps the sides of the sprite in the plane it faces: `right` along x and `down` along y, with the scale of the entity, without its rotation. A number says how it is turned. The uniform of the pass gets the right and the up of the camera, and the level right for upright sprites, of this frame and of the one before. The vertex shader turns the sides with them, the place of the frame before with the axes of the frame before. A row does not change when the camera moves or turns. Code on the CPU that needs the place in the world (the grid of pixel art, the editor's hit test) asks `SpriteRow::place_seen_from` with the view of the camera, which does what the shader does.
3. **In a pass of its own for facing sprites**, with a row of its own. Two passes cannot be sorted together: a facing sprite and one that is not, at different depths, would no longer blend from far to near.

**Recommendation: 2.** Rows stay still while only the camera changes, one set of rows serves every camera, and the GPU time is the same: see the measurement. Option 1 is simpler in the shader, but makes each facing sprite a changed row whenever the camera turns, and needs rows for each camera. The measurement also shows the limit of the argument: in a dense forest the order of the sprites changes when the camera turns, and all rows are sent with either option today.

The number that says how a sprite is turned takes 16 bits of the place of the picture in the row, which needs no more than 3: a row keeps its 72 bytes, and the vertex buffer reads both as two numbers of 16 bits. `SpriteRow::picture` becomes a `u16`.

### 3. The name of the setting

1. **`facing: SpriteFacing` with `Entity`, `Camera` and `CameraUpright`**, beside `TextFacing` with `Entity` and `Camera`.
2. **`facing` with `None`, `Full` and `Vertical`**, as the issue sketched.
3. **Two flags**, `face_camera` and `upright`.

**Recommendation: 1.** `Entity` and `Camera` mean in both components what they mean for a text: where the thing is turned to. `CameraUpright` says what is kept: the up of the world. `Vertical` could be read as a sprite that stands vertically whatever the camera does. Two flags allow a combination that means nothing (upright without facing).

`TextFacing` does not get `CameraUpright` here: a label over a character is read best upright on the screen. It can follow when a game asks for it.

## Decision

Options 1.2, 2.2 and 3.1.

- `Sprite::facing: SpriteFacing`, `Entity` by default; `Sprite::with_facing`.
- The rotation of the entity does not count for a facing sprite; its place and its scale do, without their sign. The anchor stays at the entity, and `mirror_x`, `mirror_y`, `rect`, `color` and `pixels_per_unit` act as before.
- `SpriteRow::facing: u16` beside `SpriteRow::picture: u16`. For a facing sprite, `right` and `down` of `SpritePlace` are in the plane that it faces.
- The pass of the sprites turns them, with the axes of the camera of this frame and of the one before.
- With `PixelArtView`, the grid is applied to the sprite as the shader turns it, and the row keeps its sides in the plane it faces. A facing sprite is thus on the grid as one that is not turned.
- The editor's hit test and the mark of the selection turn a facing sprite to the camera of the viewport.

## Measurement

`time_of_facing_trees` (`crates/vibe-engine/tests/render_features/sprites/facing_cost.rs`): 10,000 trees of 16 × 32 pixels, one by two units, on a field of 100 × 100 units, each with an anchor at its foot, seen in perspective from a camera 3 units high, in a picture of 480 × 270 pixels. The camera stands, goes forwards by 0.05 units in each frame, or turns around Y by 0.003 radians in each frame. The trees are not turned (`Entity`), turned by the shader (`CameraUpright`), or turned by the game, which sets the rotation of each entity around Y to that of the camera in every frame: their rows then change as they would if the extraction turned them, and the game pays for writing 10,000 transforms on top. Machine: Intel Core i7-9700K, NVIDIA GeForce RTX 2080 SUPER, Linux, Vulkan; the release profile without link-time optimisation. Medians of 100 frames, milliseconds; the lowest of three runs, while another program was built on the same machine. "Sent" is what a frame sends to the GPU, the views of the frame included.

| Trees turned | Camera | Sent KB | Read world | Prepare | Pass, CPU | Pass, GPU | Frame |
|---|---|---|---|---|---|---|---|
| not | stands | 0 | 0.21 | 0.48 | 0.002 | 0.040 | 1.07 |
| by the shader | stands | 0 | 0.29 | 0.65 | 0.002 | 0.039 | 1.33 |
| by the game | stands | 0 | 0.28 | 0.65 | 0.002 | 0.039 | 1.37 |
| not | goes forwards | 1 | 0.21 | 0.49 | 0.003 | 0.041 | 1.09 |
| by the shader | goes forwards | 1 | 0.29 | 0.66 | 0.004 | 0.041 | 1.36 |
| by the game | goes forwards | 1 | 0.21 | 0.49 | 0.003 | 0.041 | 1.17 |
| not | turns | 704 | 0.21 | 0.56 | 0.003 | 0.039 | 1.19 |
| by the shader | turns | 704 | 0.22 | 0.56 | 0.003 | 0.039 | 1.20 |
| by the game | turns | 704 | 0.28 | 0.73 | 0.004 | 0.039 | 1.49 |

What it shows:

- **The GPU time of the pass is the same**, 0.039 to 0.042 ms, whether the shader turns the trees or not.
- **The sent bytes are the same in this scene.** When the camera goes forwards, the order and the turn of the trees stay, so nothing is sent in any case, also when the game turns them: their turn follows the turn of the camera, not its place. When the camera turns, the depths of the trees change their order in every frame, and all 10,000 rows (704 KB) are sent in every case, because a row that moves to another place in the order is a changed row (ADR-0102).
- The CPU times of one case vary by up to 0.1 ms from run to run on this machine: the same case read the world in 0.21 or in 0.29 ms in two runs. The differences between the rows of one camera are of that size, except that a game that turns 10,000 entities itself pays about 0.3 ms more while the camera turns.

So in a forest, turning in the shader is not cheaper than turning in the extraction. It is cheaper where the order stays while the camera turns: a few characters or trees that are far apart in depth, and the test `req_rnd_068_a_sprite_that_faces_the_camera_sends_nothing_while_the_camera_moves`, which fails when the extraction turns the sprite (tried: the row was then sent in each frame). It is also what keeps facing sprites still when the order no longer decides what is sent (option 2 of section 2 of ADR-0102, or step 5 of ADR-0012).

## Consequences

- A sprite can face the camera in a 3D scene at the cost of a sprite that does not, on the GPU and in what is sent.
- The uniform of the pass grows by 96 bytes, sent with the views of each frame as before.
- `SpriteRow::picture` is a `u16`. Code that makes rows itself sets `facing` (0 for a sprite that faces its entity). The tiles of tile layers do.
- When the facing of a sprite changes, the place of the frame before is turned with the new facing for one frame.
- A facing sprite is still sorted by the depth of its anchor. Two facing sprites that are close and at nearly the same depth can change places in the order when the camera turns, as two sprites that are not turned can.
- No picture of the existing tests changed: the pictures of all tests of `render_features` are the same, byte for byte. The counts of the 3D scenes in `tools/benchmark/counts.json` do not change; none of them has a sprite.

## Public names

For the maintainer to choose. In `vibe-renderer`: `SpriteFacing` with `Entity`, `Camera` and `CameraUpright`, `Sprite::facing`, `Sprite::with_facing`, `SpriteRow::facing`, `SpriteRow::place_seen_from`. `SpriteRow::picture` changes from `u32` to `u16`. In the prelude of `vibe-engine`: `SpriteFacing`.

## Not decided here

- Turning around an axis that the entity gives (option 1.3).
- `CameraUpright` for texts in the world.
- Turning a text in the world in the shader, as sprites are now.
