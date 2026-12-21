# ADR-0102: A draw call of sprites binds up to eight pictures, and only the rows that changed are sent

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#874) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-067, REQ-RND-045. Issue #632, step 6 of [ADR-0014](ADR-0014-2d-games.md) |

## Context

Step 6 of ADR-0014 asks that tens of thousands of sprites that move in every frame cost little, as in its example 4: a shooter with thousands of bullets, many from the same sheet. Only the rows that changed are to be copied and sent, and sprites with different pictures are to be drawn together.

Checked on `develop` at 9ca50460:

- [ADR-0038](ADR-0038-sprites.md): one pass draws all sprites from far to near, with one row of 68 bytes for each. Each picture has a bind group of its own, with its texture and its sampler. Sprites that follow each other in the order with the same picture are one draw call (`runs_of` in `crates/vibe-engine/src/render/sprites.rs`). The shader asks the texture for its size and for how many smaller versions it has; a picture that is read pixel by pixel is told by the number of the first vertex (0 or 6).
- The rows of a frame are written into one buffer (`KeptBuffer::write`). When one byte differs from the frame before, all rows are sent.
- The extraction (`collect_sprites`) reads every visible sprite in every frame, makes its row and finds its picture by its name. It keeps the last name: sprites of pictures that alternate look each name up in a map. Change detection for the copy step is step 5 of [ADR-0012](ADR-0012-ecs-border.md), not started.
- The blocks of tile layers ([ADR-0081](ADR-0081-tile-maps.md)) are runs with a buffer of their own, sorted between the sprites, one draw call each.

### Measurement before the change

`time_of_many_bullets` (`crates/vibe-engine/tests/render_features/sprites/many.rs`): bullets of 8 × 8 pixels at Z = 0 in a view of 480 × 270 pixels, one unit a pixel, each with one of 1 or 8 pictures in turn, so that with 8 every neighbour in the order has another picture. In each frame all bullets move, or one in 200. Machine: Intel Core i7-9700K, NVIDIA GeForce RTX 2080 SUPER, Linux, Vulkan. The release profile without link-time optimisation (`CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`). Each value is the median of 100 frames; another program built at the same time, so the table has the lowest of six such medians, taken in turn with the build after the change. Milliseconds; "frame" is the whole frame until the GPU has finished it. Two of the draw calls are not sprites.

| Bullets | Moving | Pictures | Draw calls | Sent KB | Read world | Prepare | Pass, CPU | Pass, GPU | Frame |
|---|---|---|---|---|---|---|---|---|---|
| 1,000 | all | 1 | 3 | 66 | 0.056 | 0.071 | 0.002 | 0.009 | 0.38 |
| 1,000 | all | 8 | 1,002 | 66 | 0.083 | 0.084 | 0.052 | 0.011 | 0.72 |
| 10,000 | all | 1 | 3 | 664 | 0.30 | 0.36 | 0.002 | 0.045 | 1.14 |
| 10,000 | all | 8 | 10,002 | 664 | 0.58 | 0.51 | 0.54 | 0.097 | 4.41 |
| 50,000 | all | 1 | 3 | 3,320 | 1.40 | 1.99 | 0.004 | 0.22 | 4.72 |
| 50,000 | all | 8 | 50,002 | 3,320 | 2.82 | 2.68 | 2.68 | 0.46 | 21.2 |
| 50,000 | 250 | 1 | 3 | 3,320 | 1.68 | 1.94 | 0.004 | 0.22 | 4.39 |
| 50,000 | 250 | 8 | 50,002 | 3,320 | 2.83 | 2.69 | 2.60 | 0.46 | 20.8 |

The steps of 50,000 bullets with 8 pictures, measured with timers that were not kept: reading the sprites 2.77 ms, sorting 0.48, making the rows 0.28, finding the runs 0.90, sending 0.94. The 50,000 draw calls cost 2.7 ms to record and most of the rest of the frame in the driver. With one picture the frame is a quarter as long.

What is slow, in this order: a draw call for each change of picture; sending all rows when few changed (3.3 MB for 250 moved bullets); finding the picture of each sprite by its name when names alternate.

## Options considered

### 1. How sprites with different pictures are drawn together

1. **A texture array.** Each picture is copied into a layer of an array texture; the row names the layer. All layers of an array have one size, one format and one number of smaller versions, so pictures of other sizes need arrays of their own, or are put into a larger layer. A picture in a larger layer becomes a part of it: the rule of ADR-0038 then allows fewer smaller versions at its edges, and large pictures drawn small would flicker more. The array has to be made larger, and all its layers copied, when a picture arrives. Each picture is on the GPU twice, as the texture of its file is also kept. A picture read pixel by pixel and one whose colours are mixed need two arrays, or a sampler chosen in the shader.
2. **An atlas.** Pictures are packed into one large texture; the row's rectangle is moved by the place of the picture in it. The same copies and the same growth as option 1, and the smaller versions mix neighbouring pictures unless each lies on a grid of powers of two with space around it. The rows change when the atlas is packed anew.
3. **A bind group of up to eight textures, each with its sampler.** The row names one of the eight by a number of 32 bits; the row grows to 72 bytes. The textures are those of the files, as they are: their sizes, their smaller versions and their samplers stay, so every picture looks as before. A call ends when a ninth picture comes. Eight textures and eight samplers fit the limits that every WebGPU device has (16 of each for a stage). The shader chooses the texture with a `switch`, outside of what needs uniform control flow: it reads with `textureSampleLevel`. Which pictures are read pixel by pixel goes into the number of the first vertex, as before: one bit for each.
4. **Arrays of bindings** (`binding_array`, with indexing that varies inside a draw call). Any number of pictures in one call, without copies. Not in WebGPU in browsers, and only on some native devices (`wgpu::Features::TEXTURE_BINDING_ARRAY` and the feature for non-uniform indexing). The engine would need option 3 or the path of ADR-0038 beside it, and both tested.

**Recommendation: 3.** It removes the draw calls that the measurement shows (50,002 to 3 with eight pictures), changes no picture, copies no texture, and works on every device that the engine runs on. Options 1 and 2 draw more than eight alternating pictures in one call, but at the price of copies, memory and pictures that change at their edges; a 2D game whose sprites of one depth come from a few sheets does not need it. Option 4 can come later behind a feature check, with option 3 as the path of the other devices.

The pictures of a call are sorted, so that the same set is the same bind group in every frame. A bind group is made the first time a set is drawn and kept while a frame of the last 60 asks for it. A picture alone has a group of its own, kept while the picture is: a block of a tile layer uses it, and a sprite that is hidden and shown again makes nothing.

### 2. What is sent

1. **The rows of the frame are compared with those sent before, and only the rows that differ are sent**, in pieces. Rows that changed with less than 4 KB between them are one piece: one write costs about 1 µs, as much as sending about 3 KB (measured: 50,000 writes of one row each took 52 ms; comparing them and one write of all took 1.4 ms). When most of a sample of 32 rows changed, all rows are sent without comparing them, as before.
2. **Each sprite keeps a place in the buffer**, and the order is a list of numbers of 4 bytes that the vertex shader reads the rows through. A sprite that moves sends its row; the order is sent when it changes. It needs a buffer that the vertex shader reads by index, places that are given and taken back when sprites come and go, and the extraction would still read all sprites.
3. **The extraction reads only the sprites that changed** (step 5 of ADR-0012), and keeps the others from the frame before.

**Recommendation: 1.** It changes neither the shader nor the extraction, and sends what changed: 18 KB in place of 3.3 MB when 250 of 50,000 bullets move. When all move, it costs what sending all did. Option 2 saves the comparing on the CPU, about 0.2 ms for 50,000 rows; option 3 belongs to ADR-0012, and is where the CPU time of a frame with many still sprites goes next.

### 3. Small changes to the extraction

The extraction keeps the last eight names of pictures and their places, not only the last one, and makes its list as large as that of the frame before at once. Eight alternating pictures read 50,000 sprites in 1.97 ms in place of 2.82.

## Measurement after the change

The same measurement, taken in turn with the one before:

| Bullets | Moving | Pictures | Draw calls | Sent KB | Read world | Prepare | Pass, CPU | Pass, GPU | Frame |
|---|---|---|---|---|---|---|---|---|---|
| 1,000 | all | 1 | 3 | 70 | 0.056 | 0.072 | 0.002 | 0.012 | 0.39 |
| 1,000 | all | 8 | 3 | 70 | 0.072 | 0.078 | 0.002 | 0.012 | 0.42 |
| 10,000 | all | 1 | 3 | 703 | 0.30 | 0.35 | 0.003 | 0.046 | 1.13 |
| 10,000 | all | 8 | 3 | 703 | 0.42 | 0.39 | 0.002 | 0.047 | 1.28 |
| 50,000 | all | 1 | 3 | 3,516 | 1.47 | 1.97 | 0.003 | 0.22 | 4.70 |
| 50,000 | all | 8 | 3 | 3,516 | 1.97 | 2.10 | 0.004 | 0.22 | 5.32 |
| 50,000 | 250 | 1 | 3 | 18 | 1.48 | 1.73 | 0.003 | 0.22 | 4.38 |
| 50,000 | 250 | 8 | 3 | 18 | 1.98 | 1.97 | 0.003 | 0.22 | 4.95 |

With eight pictures, 50,000 moving bullets take a quarter of the frame they took. The steps of that case: reading 1.93 ms, sorting 0.36, rows 0.32, runs 0.65, sending 0.71. Differences of less than about 0.2 ms are within what two runs differ by on this machine.

## Consequences

- A row has 72 bytes: the table of ADR-0038 gets a fifth part, the place of the picture in its call. Rows that the engine makes leave it 0; the renderer of the engine sets it.
- `SpritePicture` is a texture with its sampler, and no longer a bind group. `SpritePictures` is the group of a call, made by `Sprites::pictures`. `SpriteRun::picture` became `SpriteRun::pictures`, and `SpriteBlock::run` takes a group.
- The draw calls of the sprites follow the number of changes between groups of eight pictures in the order. Sixteen pictures that alternate at one depth still cost a call for every eight sprites.
- A frame in which a few sprites move sends their rows only. The rows of a sprite that changes its place in the order, and of all behind it, change too.
- The CPU still reads, sorts and compares every sprite in every frame: 50,000 moving sprites cost 3.4 to 4 ms of it on this machine. Reading only what changed is step 5 of ADR-0012.
- The shader reads one of eight textures through a `switch`. The GPU time of the pass is the same with one picture and with eight.
- No picture of the tests of sprites and tile layers changed: all 36 pictures that they write are the same, byte for byte. The counts of the 3D scenes in `tools/benchmark/counts.json` do not change; none of them has a sprite.

## Public names

For the maintainer to choose. In `vibe-renderer`: `PICTURES_PER_DRAW`, `SpritePictures`, `SpritePicture::new`, `Sprites::pictures`, `SpriteRow::picture`, `SpriteRun::pictures`. `Sprites::picture` is gone.

## Not decided here

- Arrays of bindings on the devices that have them (option 4 of section 1).
- Reading only the sprites that changed (step 5 of ADR-0012).
- Sorting only the sprites that the camera sees.
