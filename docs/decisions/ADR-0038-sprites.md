# ADR-0038: Sprites have a pass, a row and a texture of their own

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#684) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-RND-044, REQ-RND-045. Issue #655 |

## Context

ADR-0014 asks for sprites: pictures in the world for 2D games, many of them, with the colours of their files. The renderer can already draw a picture on a thin box with a glowing material. That path has a material, a mesh, a row with two matrices and a normal matrix, and a bind group with five textures for each object. It sorts and draws transparent objects one by one. It does not know how large a picture is, and it cannot show a part of one.

What has to be decided: where sprites are drawn in the frame, what the GPU gets for each, how a part of a sheet is kept apart from its neighbours, and how transparent edges are blended.

## Decision

### A pass of their own, between transparent objects and texts

One pass, `sprites`, draws all of them with one pipeline, blended over the light of the scene, with the depth test and without writing depth. It is put into the frame with the first visible sprite, as the pass of the texts in the world is.

It comes **after the transparent objects**, as there is one order for each kind of thing and not one for all: an order over all kinds would need a change of pipeline and groups wherever they alternate. It comes **before the texts in the world**, because a text near a sprite is nearly always about it: a name, a number, a label. The text has to be readable.

The price: a window of glass in front of a sprite does not tint it, and a text behind a sprite is drawn over it.

### A row of 68 bytes

| Part | Bytes |
|---|---|
| From a pixel of the picture to the one on its right, in the world | 12 |
| From a pixel to the one below it | 12 |
| The place of the anchor | 12 |
| The anchor, as parts of the width and the height | 8 |
| The rectangle, four numbers of 16 bits | 8 |
| The colour, four numbers of 32 bits | 16 |

The first three are the affine form of the transform, without the axis that a flat thing does not need, times the size of a pixel. Mirroring turns the sign of an axis. There is no normal, as nothing is lit. The colour has 32 bits for each part, since it can be above 1.

The rows are read as data of instances, so the pass needs no bind group for them. The size of the picture is not in the row: the shader asks the texture. So the rows do not wait for a picture, and stay the same when it arrives.

With temporal anti-aliasing a second buffer has the first 36 bytes of the frame before. Without it, nothing is kept or sent.

**Changed on 2026-12-15 by [ADR-0102](ADR-0102-many-sprites.md) (#632).** A row has 72 bytes: the place of its picture among the up to eight pictures of its draw call follows the colour. Only the rows that changed are sent.

**Changed on 2026-12-15 by [ADR-0106](ADR-0106-sprites-that-face-the-camera.md) (#799).** The place of the picture has 16 bits, and the other 16 say whether the sprite faces the camera. For one that does, the first two parts are in the plane it faces, and the shader turns them. A row keeps its 72 bytes.

### The part is kept apart in the shader

The sampler would mix in what is beside the part. So the shader:

1. finds the version of the picture (mipmap) from how large a pixel of it is on the screen,
2. takes no version in which one pixel holds something of both sides of an edge of the part. One pixel of version *n* is made of 2ⁿ pixels counted from 0, so the trailing zeros of the edges say how many versions are possible. A side that is the whole side of the picture has no such limit,
3. keeps the place half a pixel of that version inside the part, and reads it there.

Between two versions it reads both and mixes them itself, as each has its own half pixel.

Other ways that were looked at:

- **Empty or repeated pixels between the cells.** Every game would have to prepare its sheets, and the smaller versions need more of them the smaller they are.
- **A texture for each cell**, or an array of textures. It needs to know the cells when the picture is loaded. Then a rectangle cannot change freely.
- **No smaller versions for sprites.** Simple, and right for pixel art. But a large picture that is drawn small flickers.

The sampler reads up to 16 samples at flat angles for materials. Sprites do not use that: the samples would leave the part. A sprite that is seen from a flat angle is softer than a wall would be.

### Textures with colours times transparency

A sprite gets a texture of its own kind, `TextureContent::PremultipliedColor`: each colour is multiplied by its transparency, in linear light, before the smaller versions are made. The sampler and the smaller versions then mix light that is really there. With the usual textures, the black or white that an editor leaves below transparent pixels shows as a line around the picture.

The price: a picture that a material and a sprite both show is on the GPU twice. And a nearly transparent pixel keeps fewer steps of its colour, which is not seen, as it is nearly transparent.

### What is drawn when something is missing

A sprite without a picture, or whose picture failed, shows white times its colour, as a material does. The size of a picture that is not there is not known, so a sprite without a rectangle is then one pixel large.

**Changed on 2026-12-15 (#788).** A sprite that waits for its picture was white too. A game then started with white dots, which no player should see, so it is not drawn until the picture is there. The same is so for a sprite that gets its picture from a sheet.

A rectangle outside the picture shows the pixels at the edge. It cannot be refused where the row is made, because the size of the picture is not known there. The renderer compares the two when the texture is there, and writes one warning for each picture.

### Fog

Fog changes sprites, as it changes everything in the world. Its functions moved from the shader of lit surfaces into a file that both shaders use.

## Consequences

- A change of the rectangle, the colour or the place of a sprite is a change of its row only. Issue #657 can build on this.
- All rows are sent when one changes. Issue #632 will change that.
- Sprites outside the view are sorted and sent too. The GPU drops them after four corners. A large world that wants more needs a test against the view before the sorting.
- A 2D game that moves the camera without perspective pays one draw call for each change of picture in the order (since ADR-0102, for each ninth picture). Sprites of one depth are ordered by their entities, so two sheets that alternate there cost many draw calls.
- `TextInWorld` and `Sprite` have no size for the grid of a world (`EntityBoxes`): they count as points.

## Public names

For the maintainer to choose. In `vibe-renderer`: `Sprite` with `picture`, `rect`, `pixels_per_unit`, `anchor`, `color`, `mirror_x`, `mirror_y` and `visible`, and `PictureRect`. For those who build frames themselves: `Sprites`, `SpriteFrame`, `SpritePicture`, `SpriteRun`, `SpriteRow`, `SpritePlace`, `SpritePass`, `SpriteSettings`, `PassResources::sprites` and `FrameFeatures::draw_sprites`. In `vibe-assets`: `TextureContent::PremultipliedColor`. In `vibe-engine`: `SpriteAssets`. In `vibe-editor`: `NewComponent::Sprite`.

## Not decided here

- One order for transparent objects, sprites and texts together.
- Sprites that lights change.
- Layers that are put over each other without a difference in depth.
