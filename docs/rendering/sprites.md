# Sprites

A **sprite** is a picture in the world, or a part of one: a character of a 2D game, a coin, a card, the leaves of a tree. It is an entity with the component `Sprite` ([REQ-RND-044](../requirements/rendering/REQ-RND-044.md), [REQ-RND-045](../requirements/rendering/REQ-RND-045.md), [ADR-0038](../decisions/ADR-0038-sprites.md)).

```rust,no_run
use vibe_engine::prelude::*;

let mut scene = SceneDocument::new("Table");

// The whole picture. 100 of its pixels are one unit of the world.
let card = Sprite::new("cards/queen.png");
scene.spawn("Queen").position(0.0, 0.0, 0.0).component("Sprite", &card).build();

// A part of a sheet, 16x24 pixels, one unit wide, that stands on the place of its entity.
let hero = Sprite::new("sprites/hero.png")
    .with_rect(PictureRect::new(32, 0, 16, 24))
    .with_pixels_per_unit(16.0)
    .with_anchor([0.5, 1.0]);
scene.spawn("Hero").position(2.0, 0.0, 0.1).component("Sprite", &hero).build();
```

The example `sprite-game` is a whole game of sprites: [A Small 2D Game](../getting-started/a-small-2d-game.md).

`Transform` gives the place, the turn and the scale, as for every entity. Without a rotation the sprite lies in the plane of X and Y and is seen from +Z: to the right is +X, and up is +Y. From behind it is seen mirrored. A sprite can also [face the camera](#sprites-that-face-the-camera).

| Field | Meaning | Default | Set with |
|---|---|---|---|
| `picture` | The picture, as the path of its file, read as [any other path](basics.md#where-files-are-read-from) | None | `new` |
| `rect` | The part of the picture that is shown: `x`, `y`, `width` and `height` in pixels, from the top left corner | The whole picture | `with_rect` |
| `pixels_per_unit` | How many pixels of the picture make one unit of the world, above 0 | 100 | `with_pixels_per_unit` |
| `anchor` | The point of the sprite that is at the place of the entity, as parts of its width and height from the top left corner. `[0.5, 1.0]` is the middle of the lower edge. It can be outside the sprite | `[0.5, 0.5]` | `with_anchor` |
| `color` | Multiplies the colours and the transparency of the picture, linear RGBA. Above 1 it is brighter than the picture | White | `with_color` |
| `mirror_x`, `mirror_y` | Left and right, or top and bottom, change places around the anchor | `false` | |
| `facing` | Where it is turned to: `Entity`, `Camera` or `CameraUpright`. See [Sprites that face the camera](#sprites-that-face-the-camera) | `Entity` | `with_facing` |
| `visible` | Whether it is drawn | `true` | |

With 100 pixels for a unit, a picture of some hundred pixels is some units large. That is the size that physics, lights and cameras start with. For pixel art, set the size of a tile in pixels: then a tile is one unit.

## Colours

- Lights, shadows and the sky do not change a sprite. It casts no shadow, and reflections on the screen do not show it.
- Exposure, bloom, fog and the tone curve change it, as they change everything in the world. In the frame of a [2D game](overview.md#a-2d-game), `RenderConfig::for_2d()`, the colours of the file reach the screen as they are.
- The transparency of the picture times that of `color` says how much of what is behind it is seen.
- The colour that a file has below its transparent pixels does not show at the edges, whatever it is.

## What is in front

- A solid object in front of a sprite hides it. A sprite hides no solid object.
- Sprites are drawn from far to near by the depth of their entities along the view. At the same depth, the later entity is in front. This is the [order of transparent objects](materials.md#transparency), for cameras with and without perspective.
- To put one in front of another, give it another Z. With an orthographic camera its size stays the same.
- Sprites are drawn after all transparent objects and before the [texts in the world](../systems/text.md#text-in-the-world). A window of glass in front of a sprite does not tint it, and a text behind a sprite is drawn over it.
- Two sprites that cross are drawn one over the other.

Neighbours in this order are one draw call while they show no more than eight pictures together. So a world is fastest when the sprites of one depth come from a few sheets. See [Many sprites](#many-sprites).

## Many sprites

Tens of thousands of sprites can move in every frame, as the bullets of a shooter do.

- In every frame, each visible sprite is read from the world, sorted and compared with the frame before. Only the rows of the sprites that changed are sent to the GPU, 72 bytes each. A sprite that stands still sends nothing.
- Sprites that follow each other in the order of drawing are one draw call while they show no more than eight pictures together. Eight sheets that alternate at one depth are one call; a ninth picture starts the next one. The order of drawing stays that of [What is in front](#what-is-in-front).
- More pictures that alternate at one depth cost a draw call for every eight sprites. Put the frames of a character or of the bullets on one sheet, and choose them with `rect`.
- A sprite that is not `visible` costs nothing on the GPU.

What a frame takes on one development machine (Intel Core i7-9700K, GeForce RTX 2080 SUPER, Linux; release build, 480 × 270 pixels, bullets of 8 × 8 pixels that all move; [REQ-RND-067](../requirements/rendering/REQ-RND-067.md)):

| Bullets | One picture | Eight pictures |
|---|---|---|
| 1,000 | 0.39 ms | 0.42 ms |
| 10,000 | 1.13 ms | 1.28 ms |
| 50,000 | 4.70 ms | 5.32 ms |

Most of it is the CPU reading and sorting the sprites; the GPU draws 50,000 in 0.22 ms. To measure it on another machine:

```bash
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
    cargo test --release -p vibe-engine --all-features --test render_features -- --ignored --nocapture many_bullets
```

## Sprites that face the camera

In a 3D scene, a sprite can turn to the camera by itself: characters that are pictures, trees in a forest, grass, smoke and sparks ([REQ-RND-068](../requirements/rendering/REQ-RND-068.md), [ADR-0106](../decisions/ADR-0106-sprites-that-face-the-camera.md)).

```rust,no_run
use vibe_engine::prelude::*;

let mut scene = SceneDocument::new("Forest");

// A tree that stands on its entity and turns around Y to the camera.
let tree = Sprite::new("trees/pine.png")
    .with_pixels_per_unit(32.0)
    .with_anchor([0.5, 1.0])
    .with_facing(SpriteFacing::CameraUpright);
scene.spawn("Pine").position(4.0, 0.0, -6.0).component("Sprite", &tree).build();

// A spark that is seen from the front from everywhere.
let spark = Sprite::new("effects/spark.png").with_facing(SpriteFacing::Camera);
scene.spawn("Spark").position(0.0, 1.5, 0.0).component("Sprite", &spark).build();
```

| `facing` | What it does | For |
|---|---|---|
| `Entity` | It is turned as its entity is. From behind it is seen mirrored | 2D games, signs, cards, pictures on a wall |
| `Camera` | It lies in a plane of the view and is upright on the screen, from every side, above and below | Particles, smoke, sparks, grass and leaves seen from above, a sun or a moon |
| `CameraUpright` | It turns only around the Y axis through its anchor, and its up stays +Y of the world. Seen from above it looks shorter, as a board that stands on the ground; from straight above it is not seen | Trees, characters, anything that stands on the ground |

- The rotation of the entity does not matter. Its place and its scale do: the scale along X makes the sprite wider, the one along Y higher.
- The anchor stays at the place of the entity, and the sprite turns around it. With an anchor of `[0.5, 1.0]` a tree turns around its foot. `mirror_x` and `mirror_y` still mirror it, so a character can look left and right.
- Both facings turn the sprite to the plane of the view, not to the point where the camera is, as [a text in the world](../systems/text.md#text-in-the-world) with `TextFacing::Camera` does. Sprites that face the camera are parallel to each other, so neighbours never cut through each other, and they look the same in every part of the view.
- They are sorted, hidden by solid objects and blended as all sprites ([What is in front](#what-is-in-front)), by the depth of their anchors. Two of them that are close and at almost the same depth can change their order when the camera turns.
- The GPU turns them: their rows do not change when the camera moves or turns, and nothing of them is sent then. The cost is the same as that of other sprites (ADR-0106 has the numbers). When the camera turns, the order of sprites at different depths changes, and the rows of those that changed their place in the order are sent.
- With [`PixelArtView`](#a-camera-that-keeps-it-sharp), a sprite that faces the camera is on the grid of the art, as one that is not turned: its pixels are whole pixels of the screen.
- The editor hits such a sprite where the viewport draws it, and the Inspector shows `facing` with its three values.

## Pixel art

Put these settings into the `.vmeta` file [beside the picture](materials.md#how-a-picture-is-read-and-kept):

```json
  "import": {
    "filter": "nearest",
    "generate_mips": false,
    "compression": "none"
  }
```

`filter` gives hard pixels, `generate_mips` keeps the pixels of the file at every distance, and `compression` keeps its exact colours. `edges` has no effect on sprites: nothing outside the part is read.

### A camera that keeps it sharp

A window is rarely a whole multiple of what a camera shows. Then a pixel of the art is, for example, 4.44 pixels of the screen: some are 4 wide and others 5, and they change when the camera moves. The component `PixelArtView`, beside a `Camera` without perspective, prevents that ([REQ-RND-051](../requirements/rendering/REQ-RND-051.md), [ADR-0043](../decisions/ADR-0043-pixel-art-camera.md)):

```rust,no_run
use vibe_engine::prelude::*;

/// Pixels of the art in a unit of the world, for the sprites and for the camera.
const UNIT: f32 = 16.0;

let mut scene = SceneDocument::new("Level");
scene
    .spawn("Camera")
    .position(0.0, 0.0, 10.0)
    .camera_orthographic(180.0 / UNIT) // 180 pixels of the art
    .component("PixelArtView", &PixelArtView::new(UNIT))
    .build();

// The frame that shows the colours of the files as they are.
Game::new()
    .scene_document(scene)
    .render_pipeline_config(RenderConfig::for_2d())
    .run();
```

**What is seen.** A pixel of the art is a square of N by N pixels of the screen. N is the largest whole number with which the view still shows the `height` of the camera. So a game sees what it asks for, and in most windows a little more. For a height of 180 pixels of the art:

| Window | N | Pixels of the art in the view |
|---|---|---|
| 1280 × 720 | 4 | 320 × 180 |
| 1280 × 800 | 4 | 320 × 200 |
| 1366 × 768 | 4 | 341.5 × 192 |
| 1600 × 900 | 5 | 320 × 180 |
| 1920 × 1080 | 6 | 320 × 180 |
| 1920 × 1200 | 6 | 320 × 200 |
| 2560 × 1440 | 8 | 320 × 180 |
| 3840 × 2160 | 12 | 320 × 180 |
| 800 × 600 | 3 | 266.7 × 200 |
| 640 × 359 | 1 | 640 × 359 |
| 300 × 100, smaller than the art | 1 | 300 × 100 |

The smaller the window, the more the view can grow: it is always less than (N + 1) / N times the height. Draw the level a little beyond what the camera asks for. A `height` that changes slowly, to zoom, goes from one N to the next in steps.

**What moves.** The camera is drawn at the nearest whole pixel of the art, and so is every sprite and every [text in the world](../systems/text.md#text-in-the-world). Only the picture knows of this: `Transform` and the `height` of the `Camera` stay what the game wrote, so a game moves things as smoothly as it likes.

- A sprite that the camera follows stays on the same pixels of the screen, if the two are at the same place or at a distance of whole pixels of the art. At another distance, such as 3.3 pixels, or behind a camera that catches up slowly, the two go to their next pixel at different times, and the sprite goes forth and back by one pixel of the art.
- A sprite that is turned, or scaled by 1.3, keeps its turn and its size. Its own pixels are then not squares of the screen.
- A sprite with an odd width and its anchor in the middle has its edges at half pixels. It is drawn half a pixel of the art to the side, always to the same one, and exactly around its anchor while it turns. An anchor at a corner of a pixel of the picture avoids this small jump.
- 3D objects are drawn where they are.

**Under the mouse.** [`CameraView`](../systems/input.md#what-is-under-the-mouse) tells the view that is drawn. The position of the mouse is the top left corner of a pixel of the screen, which can be exactly between two pixels of the art. Add half a pixel to both of its numbers to find the one that is seen.

`pixels_per_unit` is 100 when it is left out, as that of a sprite. `PixelArtView` changes nothing, and the log says why, when the camera has perspective or the number is not a finite one above 0. Smoothing of edges, and an `output.scale` below 1, make the edges soft again; the view stays the same. In a [fixed view](#a-view-of-a-fixed-size) the camera fits its view to the size of that view, not to the window.

### A view of a fixed size

`PixelArtView` keeps the art sharp while sprites are not turned. A sprite that turns, or grows by a part, still has its own pixels at any angle, and they are smaller than those of the rest. A **fixed view** draws the whole picture at a size in pixels, such as 320 × 180, and shows it as large as whole pixels allow, with a border around it ([REQ-RND-064](../requirements/rendering/REQ-RND-064.md), [ADR-0077](../decisions/ADR-0077-fixed-view.md)). Each pixel of that picture is a square of N × N pixels of the window, whatever is drawn in it:

```rust,no_run
use vibe_engine::prelude::*;

let config = RenderConfig {
    smoothing: Smoothing::FixedView(FixedView::new(320, 180).with_border([0x10, 0x10, 0x18])),
    ..RenderConfig::for_2d()
};
Game::new().render_pipeline_config(config).run();
```

Give the camera the height of the view in pixels of the art, here `180.0 / UNIT`, so that a pixel of the art is a pixel of the view. `PixelArtView` beside it then moves the camera and the sprites in whole pixels of the art, as above; without it they move by parts of a pixel of the view, which a turned sprite needs anyway.

**What is seen.** The view is always the same, in every window. N is the largest whole number with which it fits, and the rest of the window is the border, in the middle and at whole pixels. For a view of 320 × 180:

| Window | N | Border, left and right | Border, top and bottom |
|---|---|---|---|
| 1280 × 720 | 4 | 0 | 0 |
| 1280 × 800 | 4 | 0 | 40 |
| 1366 × 768 | 4 | 43 | 24 |
| 1920 × 1080 | 6 | 0 | 0 |
| 1920 × 1200 | 6 | 0 | 60 |
| 2560 × 1080 | 6 | 320 | 0 |
| 800 × 600 | 2 | 80 | 120 |
| 300 × 100, smaller than the view | 0.56 | 61 | 0 |

A window that is smaller than the view shows all of it, made smaller with a linear filter, so its pixels are not all of the same size there. `border` is a colour as a picture file stores it, black when it is not set; with `RenderConfig::for_2d` it reaches the screen as it is.

**Texts and menus.** [Texts on the screen](../systems/text.md) and [menus](../systems/ui.md) are drawn at the size of the window, over the view and the border, so they stay sharp at any N. A text placed at a corner of the window is on the border when there is one. Texts in the world are part of the view and get its pixels.

**Under the mouse.** `CameraView` takes and gives points of the window: `ray(mouse.position())` finds what is under the mouse, also with a border. `corner()` is where the view begins in the window and `size()` its size there, so the edges of what is seen are the rays at `corner()` and `corner() + size()`.

`output.scale` has to be 1 with a fixed view, and temporal or fast smoothing cannot be chosen with it: both are versions of the same setting. The render settings of a project (`Rendering.json`) have no fixed view yet, and their smoothing replaces it.

## Layers that follow the camera

Clouds and hills far behind a level go by slower than the level when the camera moves; things in front go by faster. `Parallax` on an entity draws its sprites and [tile layers](tile-maps.md), and those of all entities under it, as if they followed the camera by a part (`factor`) of its moves ([REQ-RND-070](../requirements/rendering/REQ-RND-070.md), [ADR-0109](../decisions/ADR-0109-layers-that-follow-the-camera.md)):

```rust,no_run
use vibe_engine::prelude::*;

fn spawn_clouds(mut commands: Commands) {
    let clouds = commands.spawn((Transform::from_xyz(0.0, 8.0, -3.0), Parallax::new([0.5, 0.5])));
    let cloud = commands.spawn((Sprite::new("sprites/cloud.png"), Transform::from_xyz(4.0, 0.0, 0.0)));
    commands.set_parent(cloud, clouds);
}
```

| `factor` | What is seen when the camera moves |
|---|---|
| 1 | As without the component: the layer is in the world |
| 0.5 | The layer goes by at half the speed of the world: it looks far away |
| 0 | The layer stays at its place on the screen, as a sky |
| 1.5 | The layer goes by faster than the world: it looks near |

A layer is drawn moved by `(1 - factor)` times the place of the camera, separately along the right and the up of the camera: `[0.5, 1.0]` goes by slower from left to right and moves up and down with the world. With the camera at the origin of the world, a layer is where its transform puts it. To have it there with the camera at its start, move its transform by `-(1 - factor)` times the place where the camera starts.

The move is made where the frame is drawn, from the camera of that frame, after all systems: a camera that a system moves, or one on a body of physics, never leaves the layer a frame behind. The transforms do not change, so physics, sounds and `CameraView` see the layer where its transform puts it: a game that wants the point of a layer under the mouse subtracts the move of the layer from the point of the world. A sprite that follows the camera sends its row in each frame in which the camera moves, as one that moves does; a tile layer sends nothing but its move.

**Pixel art.** With a `PixelArtView` the move is rounded to whole pixels of the art, as the camera is. A layer at 0.5 goes by one pixel of the art for every two of the camera, and its pixels stay squares of the same size.

**Perspective.** The move is along the right and the up of the camera also with perspective; a move of the camera along its view moves no layer. A layer at 0 then stays on the screen while the camera moves in its own plane, and the depth of the layer adds a parallax of its own.

**In a scene file and in the editor.** `"Parallax": { "factor": [0.5, 0.5] }`; a field that is left out is 0.5. **Add Component** in the Inspector adds it with 0.5 and 0.5. The viewport of the editor shows a layer where its transform puts it; the game, and **Play**, draw it as it follows the camera of the scene. A factor that is not a number counts as 1, with one warning.

Models, texts in the world and lights under the component do not move.

## Sheets

A **sheet** is a picture with many small ones. `rect` chooses one, and a system can change it in every frame: that costs no more than moving the sprite. A [sheet file](sheets.md) gives them names and times, and `SpriteAnimation` plays them. The cells of a sheet are also the tiles of a [tile map](tile-maps.md), which draws a whole level from one entity for each layer.

Nothing of the cells beside a `rect` shows at its edges, however the picture is read. No empty pixels are needed between the cells. Two things are worth knowing:

- **Smaller versions.** A picture has smaller versions for the distance (mipmaps), and one pixel of them is made of a square of 2, 4, 8 and more pixels of the file. The renderer uses only those in which no pixel holds something of two cells. For cells whose edges lie on multiples of 16 pixels, these are the versions down to a sixteenth. For a cell at an odd place there is none: it is drawn from the full picture, and flickers when it is much smaller on the screen than in the file. So put the cells of a sheet that is drawn small on multiples of 8, 16 or 32 pixels, and give the sheet a width and a height that are multiples of the same number.
- **Compression.** A compressed texture keeps its colours in squares of 4x4 pixels. Where two cells share such a square, the colours of one can change those of the other a little. Put the cells on multiples of 4 pixels, or set `compression` to `"none"`.

## When something is missing

| What | What is drawn |
|---|---|
| A `picture` that is not loaded yet, or none and a `SpriteAnimation` whose [sheet](sheets.md) is not loaded yet | Nothing. The sprite appears with its picture |
| No `picture`, or one that failed | White in place of the picture, as for a `Material`, so the sprite shows its `color`. It has the size of its `rect`, and is one pixel large without one |
| A `rect` that reaches out of the picture | The size stays that of the `rect`, and the pixels at the edge of the picture go on. The log says it once for each picture |
| `pixels_per_unit` that is not a finite number above 0, a `rect` without a width or a height, an `anchor`, a `color` or a transform with a number that is not finite | Nothing. The log says it once for the entity |

To know whether a sprite waits, look at the mark `WaitingForAssets` ([Whether an asset is loaded](basics.md#whether-an-asset-is-loaded)). The handle of the picture is in `SpriteAssets`.

## Motion

With temporal anti-aliasing, a sprite that moves stays as clear as an object that moves: the engine knows where each sprite was in the frame before. It does not know that the picture itself changed, so a new `rect` takes some frames to settle. A 2D game usually draws with another `smoothing`.
