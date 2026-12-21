# ADR-0077: A view of a fixed size is a version of the slot "Smoothing"

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#811) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-064. Issue #629 |

## Context

ADR-0014 chose, as decision 3b, a small picture that is scaled: the view is drawn at a fixed size, such as 320 × 180, and scaled by the largest whole factor that fits, with the nearest pixel and with borders. It says that in the terms of ADR-0010 this is a version of the slot "Smoothing", which delivers the picture at full size. Its rule 4 asks that the render size can be fixed in pixels, not only a part of the window.

Before this record, the render size was the size of the window times `OutputSettings::scale`, and the pass that scales (`pass/scale_pass.rs`) filtered linearly. The camera, `CameraView` and the fitting of `PixelArtView` (ADR-0043) all used the size of the window.

What has to be decided: where a game sets the size and the border, what happens in a window that is smaller than the view, where texts on the screen and menus are drawn, and how a point of the window finds its place in the view.

## Decision

### Where the setting lives

1. **A version of `Smoothing` that holds the size and the border**: `Smoothing::FixedView(FixedView { width, height, border })`.
2. **The size in the output, and a version of `Smoothing` that scales**: `output.size` is either a part of the window or a size in pixels, and `Smoothing::WholePixels { border }` scales by a whole factor.
3. **Everything in the output**: `output.fixed: Option<FixedView>`, beside `output.scale`. Smoothing stays free.
4. **A component beside the camera**, as `PixelArtView` is, or a field of it.

**Recommendation: 1.** It is what ADR-0014 describes, and one setting says all of it. Temporal and fast smoothing cannot be chosen with it, which is right: both make the edges of pixel art soft again. `output.scale` is refused with it, since the view has a size of its own.

Option 2 has two settings that only work together, and a whole factor with a size that is a part of the window gives borders that come and go as the window changes. It is the shape to take when a fixed size is wanted with another way to scale, such as temporal upscaling (#283). Option 3 would keep a fixed view when the render settings of a project (REQ-RND-052) replace `smoothing`. But it allows temporal smoothing at the small size, which blurs the pixels that the view is there to keep, and it puts a step of the frame outside the slots. Option 4 makes the size of the frame depend on which camera is active, so that switching cameras puts the frame together again. The camera that a tool gives to `SceneRenderer::look_from`, as the viewport of the editor does, has no entity to carry it.

### A window that is smaller than the view

1. **The whole view, made smaller with a linear filter**, as large as fits, in the middle.
2. **The view at a factor of 1, cut** at the edges of the window.
3. **The whole view, made smaller with the nearest pixel.**

**Recommendation: 1.** ADR-0043 holds that a game sees at least what its camera asks for: a door or an enemy at the edge of the view has to be seen. Pixels of the same size are not possible in such a window. A linear filter loses no line of one pixel; the nearest pixel would drop some rows and columns and keep others. Such a window is rare: the smallest common window is four times as large as a view of 320 × 180.

### Texts on the screen and menus

1. **At the size of the window**, over the view and the border.
2. **At the size of the view**, scaled with it.

**Recommendation: 1.** Texts on the screen (ADR-0019) and menus (ADR-0029) are drawn after the frame, at the size of the window, and stay so. A text of 14 pixels in a view of 180 is hard to read, and a font that is not made of pixels looks smeared when it is scaled by 5. Menus find the cursor against `ScreenSize`, the size of the window, so a click lands as before. A game that wants its texts in the pixels of the art can draw a text in the world (ADR-0021), which is part of the view, or sprites. A text placed at a corner of the window is then on the border, not on the view; a later setting can place texts on the view if games ask for it.

### Points of the window

`CameraView` keeps taking and giving points of the window, so `mouse.position()` goes in as it is. It gets two methods: `shown_at(corner, factor)` makes a view that is shown at a place and by a factor, and `corner()` tells where the view is. `size()` is the size of the view in pixels of the window. A game that wants the edges of what it shows asks for `corner()` and `corner() + size()`, which also holds without a fixed view.

The engine makes the view from `ScreenSize` and the `RenderConfigResource` of the game. The scale pass and `CameraView` take the factor and the corner from the same function.

### The camera and the art

The camera draws its view for the size of the fixed view: its aspect, and the fitting of `PixelArtView`, follow the view and not the window. With a camera of 180 pixels of the art in a view of 180, `PixelArtView` gives one pixel of the view for one of the art and still moves the camera and the sprites in whole pixels of the art. Texts in the world are made for the height of the view.

### The border

The border is a colour as stored in a picture file, like `RenderConfig::background`, and black when it is not set. It is the light of the picture where the view is not, so tone mapping, exposure and bloom work on it as on the rest. With `RenderConfig::for_2d` it reaches the screen as it is stored.

## Public names

For the maintainer to choose:

- In `vibe-renderer`: `Smoothing::FixedView` and `FixedView` with the fields `width`, `height` and `border`, and `FixedView::new`, `with_border`, `factor` and `corner`. Alternatives: `Smoothing::WholePixels`, `SmallPicture`, `PixelView`.
- `RenderConfig::render_size`, the size at which a frame is drawn for a window.
- `CameraView::shown_at` and `CameraView::corner`.
- `ConfigError::EmptyFixedView` and `ConfigError::ScaleWithFixedView`.
- In `vibe-renderer::pass`: `Framed`, the place of the view in the display that `ScalePass::new` takes, and `FramePlan::border`.
- `FixedView` and `Smoothing` are added to the prelude of `vibe-engine`.

## Consequences

- A 3D game, and every frame without a fixed view, is drawn as before. The pass that scales has one pipeline, with the filter that the frame needs.
- Every pixel of the view is a square of the same size, also under a sprite that turns or grows by a part.
- A game on a project with render settings (REQ-RND-052) gets the smoothing of the file, which has no fixed view yet. The choices of the file can get one when a game on a project needs it.
- A text on the screen placed at a corner is on the border when the window is not a multiple of the view.

## Not decided here

- A fixed size with another way to scale (option 2), for upscaling of 3D frames (#283).
- Whether texts on the screen can be placed on the view instead of the window.
- A fixed view in the render settings of a project.
