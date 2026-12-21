# ADR-0043: A component beside the camera fits the view to whole pixels of the art

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#689) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-RND-051. Issue #656 |

## Context

ADR-0014 chose, as decision 3a, that the view is drawn at the size of the window, that the height of the camera is chosen so that a pixel of the art is a whole number of pixels of the screen, and that the camera moves in whole pixels of the art. No pass is added.

What has to be decided: where a game says it, which whole number is taken, what is done at odd sizes of the window, and what happens to the things that the camera follows.

## Decision

### A component of its own, `PixelArtView`

It is on the entity of the camera and has one field, `pixels_per_unit`, the same number as that of the sprites.

- **A field of `Projection::Orthographic`** would say by its place that it needs a camera without perspective. But every orthographic camera in code would have to name the field, also in 3D games. And a `Camera` is what a tool gives to `SceneRenderer::look_from`, without an entity: the viewport of the editor would have to take care that its camera never has the setting, as the user moves freely there.
- **A setting of `RenderConfig`** would be far from the height that it changes, and would hold for every camera of a game, also for one with perspective.
- **The number from the sprites** needs no setting. But a game can have sprites with different numbers, and the view would change with what is in it.

With perspective there is no size of a pixel that holds for the whole view. The component then changes nothing, and the log says so once. The same holds for a number that cannot be used. There is no panic, as a game can switch cameras while it runs.

### Never less of the world than the camera asks for

N, the number of pixels of the screen for one of the art, is the largest whole number with which the height that the camera asks for is still seen, and at least 1.

The nearest whole number would be closer to what is asked for in some windows. But it cuts a part off in others: in a window 1050 pixels high, a view of 180 would show 175, and a small window that fits 1.5 would show three quarters of what is asked for. What a game puts at the edge of its view, such as a door or an enemy, must be seen. That the view can be larger is easy to prepare for: the level goes on a little. In a window of 1280 × 800 the view is 200 high instead of 180. The table in `docs/rendering/sprites.md` has the common sizes.

A height such as 1.8 units of 100 pixels is not exactly 180 in 32 bits. A part of a millionth is added before the number is cut, so that a view that fits exactly does not become larger.

### Half a pixel at odd sizes

The middle of a picture 1921 pixels wide is in the middle of a pixel of the screen. The edges of the art would be there too. So the view is moved by half a pixel of the screen, to the right for an odd width and down for an odd height. It is the place of the camera that moves and not the projection, as everything that reads the view already takes the place into account.

### Sprites and texts are drawn on the same grid

The edges of the pixels of the art form a grid through the origin of the world, along the right and the up of the camera. If only the camera is drawn on it, a sprite that the camera follows is at the same place as the camera in the world, but not in the picture. Measured with a sprite 15 pixels wide that moves with the camera by 0.13 pixels of the art in each frame, with 3 pixels of the screen for each:

| What is on the grid | The left edge of the sprite on the screen, from frame to frame |
|---|---|
| The camera | 217, 218, 218, 219, 216, 216, 217, 217, 218, 218, 218, 219, 216 and so on |
| The camera, and the corner of the sprite | 219, 219, 219, 219, 216, 216, 216, 216, 219, 219, 219, 219, 216 and so on |
| The camera, and the place of the sprite | 219 in each of 32 frames |

So the picture has each sprite at the crossing nearest to the place of its entity, found by the same function as the place of the camera. Both go to the next pixel in the same frame.

The edges of a sprite 15 pixels wide with its anchor in the middle are then at half pixels. A second step moves them on to the grid. It depends on the size and the anchor only, so it is the same in every frame.

- **Sprites that are turned, tilted or scaled by a part** get the first step and not the second. They follow the camera without shaking, and turn exactly around their anchor. The first step alone for every sprite would put the edges of odd ones beside the edges of the screen's pixels, so their pixels would be uneven again. The second for every sprite would make a round saw blade wobble while it turns.
- **Texts in the world** get the first step, as the name above a sprite would shake otherwise.
- **3D objects** are drawn where they are. Nothing about them is in pixels of the art.

Halves are rounded up, and a number within 1/128 below a half counts as one. A place is often at a half, and rounding in 32 bits would otherwise send the camera and the sprite to different sides.

What this does not solve: a camera at 3.3 pixels from the sprite, or one that catches up slowly, goes to its next pixel in another frame than the sprite. The sprite then goes forth and back by a pixel of the art. That follows from the decision that both move in whole pixels. Placing sprites relative to the camera instead would keep them still, but everything that does not move with the camera would shake against the rest of the level.

### One function for the picture and for `CameraView`

`drawn_view` in `crates/vibe-engine/src/render/extraction/pixel_art.rs` gives the place and the height that are drawn. The picture and `CameraView` both ask it, so a click finds what is seen. All passes, the view of the frame before and the movement between frames get the result and need no change. The camera that a program gives to `SceneRenderer::look_from` does not go through it, so the viewport of the editor stays as it is.

The place of a camera on a body is found between two steps first (ADR-0022), and goes to the grid after that.

### `OutputSettings::scale`

The view is fitted to the pixels of the window, also when the picture is drawn larger or smaller. So the setting never changes how much of the world is seen. At 2 the picture is the same as at 1. Below 1 the edges are soft, as everything is. Fitting to the pixels that are drawn would give 4.5 pixels of the screen for one of the art at a scale of 2.

## Public names

For the maintainer to choose:

- In `vibe-renderer`, and in the prelude: `PixelArtView` with the field `pixels_per_unit` and the function `new`. It is also the name in scene files. Alternative: `WholePixels`, which says what it does and not what it is for.
- In `vibe-editor`: `NewComponent::PixelArtView`.

## Consequences

- A camera without the component, and every frame of a 3D game, is drawn as before.
- The rows of sprites that move by less than a pixel of the art stay the same, so nothing is sent to the GPU in those frames.
- A `height` that changes slowly goes from one whole number to the next in steps. A smooth zoom of pixel art needs the small picture of #629, or a camera without the component while it lasts.
- A sprite with an odd size and its anchor in the middle jumps by half a pixel of the art when it begins to turn. An anchor at a corner of a pixel avoids it.

## Not decided here

- A small picture that is scaled (ADR-0014, decision 3b, #629). In it, turned sprites have whole pixels too.
- Whether a game can read N, for example to draw its menus with pixels of the same size.
