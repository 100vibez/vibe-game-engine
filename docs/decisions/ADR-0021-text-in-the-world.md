# ADR-0021: Text in the world is drawn from distance fields, with its own motion

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-12: the pull request that added this record (#524) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-12 |
| Serves | REQ-TEXT-006. Issue #485 |

## Context

[ADR-0004](ADR-0004-text-rendering.md) chose distance fields for text in the world, and [ADR-0019](ADR-0019-screen-text.md) gave text on the screen a component whose look can be used again. REQ-TEXT-006 asks for text that is sharp from near, steady from far, hidden by objects, lit or shining, and without a trail in temporal anti-aliasing. Open were: how a field is made and how large it is, how small text is kept steady, where in the frame the text is drawn, how the smoothing learns that a text moved, and what a game without such a text pays.

## Options considered

### What a glyph is stored as

1. **A picture for each size**, as on the screen. Sharp, but a text that comes nearer or turns needs a new picture in every frame.
2. **The outline of the glyph, read in the shader.** Exact at every size, also at corners. It needs the curves of each glyph on the GPU and a shader that finds the nearest one for every pixel.
3. **A distance field.** One small picture for every size, with outlines for free. Corners are rounded by a part of a texel.
4. **A distance field in three channels**, which keeps corners sharp. Needs the curves of the font sorted by their corners, and a new dependency or a long algorithm.

### How small text is kept steady

1. **Smaller copies of the field** (mip maps). A copy of a distance is not the distance of the smaller glyph: thin strokes become thinner and go away.
2. **Several samples of the field in each pixel**, more the smaller the text is. No second picture. Costs more reads for each pixel, on text that has few pixels.

### Where it is drawn

1. **With the solid objects**, with hard edges. Hidden, lit and moved like them, and only temporal anti-aliasing would smooth its edges.
2. **In the pass of the transparent objects**, sorted with them. A pane of glass in front of a text tints it. The pass would have to change its pipeline and its data between objects, and has no motion vectors.
3. **In a pass of its own after the transparent objects.**

### What tells the smoothing that a text moves

1. **Nothing**, as for transparent objects. Up to a third of the light of a moving text is lost (measured below).
2. **The text is drawn after the smoothing.** No trail, but its depth test against a picture whose samples move in every frame makes its edges at objects jump.
3. **The text is drawn into the motion vectors too**, by the same pass.

## Decision

Option 3, option 2, option 3 and option 3.

- **The component** is `TextInWorld`, with the `TextLook` of ADR-0019. `facing` and `units` choose whether it faces the camera and whether it keeps its size on the screen, each alone. `light` is `Scene` or `Own(strength)`.
- **Lengths** are in units of the world, or in units of the window size when the size is kept on the screen.
- **A field** is made on the CPU from a picture of the glyph at twice its size: the edge is found where half of a pixel is covered, and each texel gets its distance to the nearest piece of it (`crates/vibe-text/src/field.rs`). No new dependency.
- **The font is 64 texels high in a field, and the field reaches 12 texels around the glyph.** Measured with two fonts against pictures of 1024 pixels:

  | Size of the font in texels | Mean error of the edge, of 1024 (JetBrains Mono, Inter) | Time for a glyph (release build) |
  |---|---|---|
  | 32 | 1.30, 1.67 | 0.2 ms |
  | 48 | 0.73, 0.89 | 0.4 ms |
  | 64 | 0.50, 0.60 | 0.6 to 0.7 ms |
  | 96 | 0.40, 0.43 | 1.8 to 2.0 ms |

- **Samples.** A pixel takes one sample for every two texels that it covers along each side, at most 8 along the longer side and 4 along the shorter one.
- **The layout** is made once, at the size of the field. A new size, place or angle of a text sends one matrix and lays out nothing.
- **The shader** lights a text with the functions of every other surface (`light_of` and `apply_fog` in `crates/vibe-renderer/src/shaders/surface/shared.wgsl`), as a matt surface whose front is where the camera is.
- **The motion.** The engine keeps the matrix of each text from the frame before, also for texts that the engine turns or scales itself. The pass writes the motion of every pixel within 1.5 pixels of a glyph, because the smoothing takes the motion of one of the pixels around each.
- **A game without a text in the world** has no pass, pipeline, buffer or atlas for it. The first such text puts the pass into the frame, where it stays. A frame in which no text is left draws nothing in it. Later frames make no buffer, bind group or pipeline for texts that stand still, move, or are hidden and shown again (REQ-RND-035).

## What was measured

On an RTX 2080 Super, at 480 x 270 pixels, by the tests of the requirement.

| What | Result | Without the solution |
|---|---|---|
| Width of an edge from 10 to 90 percent of the light, letters as high as the picture | 0.7 pixels; 1.1 with temporal anti-aliasing | 1.33 when the sampler mixes the texels in 8 bits |
| Small text (5 to 12 pixels) while the camera moves: change of the light of the letters that has no reason, as a part of the change that has one | 0.01 to 0.07; 0.14 when turned by 69 degrees | 0.33 to 1.9 with one sample for each pixel |
| The same with temporal anti-aliasing | 0.64 | 0.99 for solid bars one pixel wide |
| Light that a text loses while it moves 2.3 pixels in each frame, with temporal anti-aliasing | 0.01 to 0.02 | 0.19 to 0.35 without its motion; 0.12 for a text that stands still while the camera goes around it |

The shader mixes the four texels around a sample itself. Some drivers, such as the software driver of CI, give a value that the sampler mixed back in 8 bits. That is a step of a tenth of a texel, which is most of a pixel when a letter fills the picture.

The pass takes 0.09 ms of GPU time at 1920 x 1080 for a lit text that fills the picture, and 0.03 ms for 720 letters that are 10 pixels high. With the sampler it takes 0.004 ms less.

Temporal anti-aliasing itself moves the samples in every frame, so small text that moves is less steady with it than without. It is steadier than solid objects of the same width.

## Consequences

- Transparent objects in front of a text do not tint it. Texts are sorted among each other by the places of their entities.
- When one letter fills the picture, its edges are sharp, but its corners are round and its curves a little uneven.
- An outline is at most 0.15 times as wide as the size of the font, since the field ends there.
- The atlas of fields takes 4 MiB and holds about a thousand different characters. Those that do not fit are left out and reported once, as on the screen.
- The first frame that shows many new characters is longer: 30 of them take about 20 ms. The first text also makes two pipelines. A game that cannot have that pause shows its characters once while it loads.
- A text casts no shadow, and reflections on the screen do not show it.
- The motion that is written belongs to the text, also where a thin edge of it is hardly seen. A moving object right behind the edge of a still text gets the motion of the text there, for a pixel or two.

## Not decided here

- Text on the screen from distance fields, for text that is scaled or animated.
- Text that is a part of a surface, such as writing that follows a curved wall.
- Sprites, which could use the same pass ([ADR-0014](ADR-0014-2d-games.md)).
