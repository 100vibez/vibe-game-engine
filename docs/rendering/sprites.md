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

`Transform` gives the place, the turn and the scale, as for every entity. Without a rotation the sprite lies in the plane of X and Y and is seen from +Z: to the right is +X, and up is +Y. From behind it is seen mirrored.

| Field | Meaning | Default | Set with |
|---|---|---|---|
| `picture` | The picture, as the path of its file, read as [any other path](basics.md#where-files-are-read-from) | None | `new` |
| `rect` | The part of the picture that is shown: `x`, `y`, `width` and `height` in pixels, from the top left corner | The whole picture | `with_rect` |
| `pixels_per_unit` | How many pixels of the picture make one unit of the world, above 0 | 100 | `with_pixels_per_unit` |
| `anchor` | The point of the sprite that is at the place of the entity, as parts of its width and height from the top left corner. `[0.5, 1.0]` is the middle of the lower edge. It can be outside the sprite | `[0.5, 0.5]` | `with_anchor` |
| `color` | Multiplies the colours and the transparency of the picture, linear RGBA. Above 1 it is brighter than the picture | White | `with_color` |
| `mirror_x`, `mirror_y` | Left and right, or top and bottom, change places around the anchor | `false` | |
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

Neighbours in this order with the same picture are one draw call. So a world is fastest when the sprites of one depth share one sheet.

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

## Sheets

A **sheet** is a picture with many small ones. `rect` chooses one, and a system can change it in every frame: that costs no more than moving the sprite. A [sheet file](sheets.md) gives them names and times, and `SpriteAnimation` plays them.

Nothing of the cells beside a `rect` shows at its edges, however the picture is read. No empty pixels are needed between the cells. Two things are worth knowing:

- **Smaller versions.** A picture has smaller versions for the distance (mipmaps), and one pixel of them is made of a square of 2, 4, 8 and more pixels of the file. The renderer uses only those in which no pixel holds something of two cells. For cells whose edges lie on multiples of 16 pixels, these are the versions down to a sixteenth. For a cell at an odd place there is none: it is drawn from the full picture, and flickers when it is much smaller on the screen than in the file. So put the cells of a sheet that is drawn small on multiples of 8, 16 or 32 pixels, and give the sheet a width and a height that are multiples of the same number.
- **Compression.** A compressed texture keeps its colours in squares of 4x4 pixels. Where two cells share such a square, the colours of one can change those of the other a little. Put the cells on multiples of 4 pixels, or set `compression` to `"none"`.

## When something is missing

| What | What is drawn |
|---|---|
| No `picture`, or one that is not loaded yet or failed | White in place of the picture, as for a `Material`, so the sprite shows its `color`. It has the size of its `rect`, and is one pixel large without one |
| A `rect` that reaches out of the picture | The size stays that of the `rect`, and the pixels at the edge of the picture go on. The log says it once for each picture |
| `pixels_per_unit` that is not a finite number above 0, a `rect` without a width or a height, an `anchor`, a `color` or a transform with a number that is not finite | Nothing. The log says it once for the entity |

To hide a sprite until its picture is there, look at the mark `WaitingForAssets` ([Whether an asset is loaded](basics.md#whether-an-asset-is-loaded)). The handle of the picture is in `SpriteAssets`.

## Motion

With temporal anti-aliasing, a sprite that moves stays as clear as an object that moves: the engine knows where each sprite was in the frame before. It does not know that the picture itself changed, so a new `rect` takes some frames to settle. A 2D game usually draws with another `smoothing`.
