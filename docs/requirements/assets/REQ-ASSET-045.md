# REQ-ASSET-045: A terrain is read from a folder of tiles

| Field | Value |
|---|---|
| ID | REQ-ASSET-045 |
| Area | Assets |
| Priority | High |
| Status | Implemented |
| Source | Issue #1620 |
| Crates | `vibe-assets` |

## Requirement

A terrain is a folder: a header `terrain.json` and, for each tile that the header names, files of plain numbers. The reader takes the header, refuses one that cannot be drawn with the reason, and gives each tile's heights, its colour and, where the terrain has a road, the distance to the edge of the road.

The form of the folder, version 1:

- **The grid.** One grid of posts in the space of the engine (y up). `origin` is the x and z of post (0, 0) in metres. The posts are given at one or more spacings, the levels, the finest first; each level has four times the spacing of the level before it, and a post of a level is a post of every finer level.
- **Tiles.** A tile has `tile_cells` cells along each side (a power of two from 4 to 1024) and one post more, at every level. Tile (i, j) of a level begins at post (i × `tile_cells`, j × `tile_cells`) of that level; i and j can be below zero. Two tiles that meet both hold the posts of their common edge, with equal numbers. A tile of a finer level lies inside a tile of the next level, which the terrain must have: tile (i, j) lies in tile (⌊i / 4⌋, ⌊j / 4⌋).
- **Heights.** `height/L{level}/x{i}_z{j}.r16`: for each post a code of 16 bits without a sign, the lower byte first, by rows; rows go to +z, and in a row the posts go to +x. The height in metres is `height_min + code × (height_max − height_min) / 65535`.
- **Colour.** `colour/L{level}/x{i}_z{j}.png`: the colour of the ground at each post as it is seen from far, 8 bits a channel in sRGB, as many pixels a side as the tile has posts, the first row of the picture at the lowest z.
- **Road.** `road/L0/x{i}_z{j}.r16`, for the tiles of the finest level that the header lists under `road`: for each post the distance on the plan to the edge of the paved part in millimetres, a number of 16 bits with a sign, the lower byte first, below zero inside the paved part. The unit is named in the header and must be `mm`.
- **Layers.** `layers`: for each ground material its name and the metres that its pictures cover. The header may carry more under names that this reader does not know; it passes them over.

## Rationale

The ground of a route or of an open world is too large for one model, and it is made by a tool outside the engine. A form of plain numbers in tiles can be written by any tool, read in parts, checked by a script, and laid out the same way at every spacing, so that the renderer and the collider take the same posts ([REQ-RND-161](../rendering/REQ-RND-161.md), [REQ-PHYS-046](../physics/REQ-PHYS-046.md), [ADR-0230](../../decisions/ADR-0230-ground-from-a-grid-of-heights.md)). Codes of 16 bits give 3 mm steps over 196 m of height at a quarter of the bytes of a number with a point.

## Acceptance criteria

1. `TerrainHeader::parse` reads a header with two levels, a layer, a road and an entry that it does not know, and gives: the levels with their tiles, the posts of a side, the height of one step of the code and of the highest code within a millimetre, the size and the corner of a tile of each level in metres, whether the terrain has a tile, and the file of a map of a tile.
2. The tile over a tile is found on both sides of the origin: over (0, 3) and (4, 7) it is (0, 0) and (1, 1), over (−1, −4) and (−5, −8) it is (−1, −1) and (−2, −2).
3. A header is refused with its reason when: its version is not 1; its highest height is not above its lowest; `tile_cells` is not a power of two from 4 to 1024; a spacing is not above zero; a level does not have four times the spacing of the level before it; a tile is named twice; a tile has no tile of the next level over it; a road tile is not a tile of the finest level; the unit of the road is not `mm`; the text is not a header.
4. `HeightTile::from_bytes` and `RoadTile::from_bytes` read the numbers by rows with the lower byte first, the road's with their sign, and refuse a file that does not have the bytes of its posts, saying how many it has and how many it should.

## Verification

- Criteria 1 to 4: the tests `req_asset_045_*` in `crates/vibe-assets/src/terrain/tests.rs`, one for each criterion in this order, and for criterion 3 also `req_asset_045_a_header_without_a_tile_or_with_a_tile_too_far_is_refused` and `req_asset_045_a_header_whose_numbers_do_not_fit_in_32_bits_is_refused`.

## Notes

A terrain in this form is checked before it is read: the posts of common edges are equal, and a post of a coarser level has the number of the finer level's post at its place. The reader does not test these; a terrain that breaks them is drawn with a crack. The posts along the outer edge of the finer tiles need not lie on the line between the coarser posts: the renderer draws that edge at the posts of the level beyond it ([REQ-RND-161](../rendering/REQ-RND-161.md), criterion 2). A tool that wants no visible change of shape just inside that edge still keeps them near that line. A level can end against one that is at most as many levels wider as there are levels whose spacing fits in a side of a tile: one for tiles of 4 cells, two from 16, three from 64.

The reader also refuses, with the reason, what criterion 3 does not name: an origin that is not a number, no level, more than 255 layers, a terrain of which no level has a tile, a tile of the road that is named twice, and a tile with a post further than 2 to the power of 24 posts of the finest level from the origin along x or z (`FURTHEST_POST`). Further out a number of 32 bits with a point does not tell two neighbouring posts apart, and what draws the ground and what makes its collider count the posts in whole numbers of 32 bits.

The text holds larger numbers than the picture and physics, which have 32 bits for a length. So the reader refuses, too: a spacing or a height whose square such a number cannot hold (a spacing outside 1e-18 m to 1e18 m, a height further than 1e18 m from 0), heights so close that one step of the code is no number, and a ground that lies, with its origin, further from the origin of the world than 2 to the power of 24 times its finest spacing, where two neighbouring posts have one place. With posts 0.25 m apart that is 4,194 km. A spacing that is no power of two is rounded for each post, in the product of the number of the post with the spacing and in the sum with the origin. So the reader also places the posts of every tile as the picture does, and refuses ground of which two posts side by side have one place. The reason names the level, the tile, the axis and which of two it is: the ground lies too far from the origin of the world for its spacing, or only the numbers of its posts are too high, which other numbers for the tiles and another origin of the terrain cure. With posts 0.1 m apart, tiles numbered from 0 on are read 400 km from the origin of the world and refused 1,600 km from it, and a tile whose posts have the numbers from 16,000,000 on is refused wherever its ground lies.

Not in this version: the pictures of the layers and the map that says which layer lies where (issue #1620, the second part).
