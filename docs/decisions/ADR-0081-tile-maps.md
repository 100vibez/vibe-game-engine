# ADR-0081: A layer of a tile map is one entity that names a file of tiles and a sheet, and the sprite pass draws it in blocks of 16 × 16 tiles

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-058, REQ-ASSET-028. Issue #630, step 4 of ADR-0014 |

## Context

Decision 5 of [ADR-0014](ADR-0014-2d-games.md) chose one entity for each layer of a map, with the tiles as data in a grid in a file of its own that the component names by text. The renderer cuts a layer into blocks, makes the rows of a block once, and again only when a tile of it changes. The rows are those of the sprite pass ([ADR-0038](ADR-0038-sprites.md)). ADR-0014 left open the file format, whether maps from other tools are read, and the size of a block.

Checked on `develop` at 88f4228d:

- A sheet ([ADR-0044](ADR-0044-sheets-and-frame-lists.md)) is a text file with a picture, a grid of cells, named rectangles and lists of frames. A cell is numbered from the upper left, row by row.
- A row of the sprite pass is 68 bytes: the place of the quad (its right and down edges and its anchor in the world), the rectangle of the picture and the colour. The pass sorts rows by depth from far to near, and draws one run of rows for each picture (`SpriteRun`). All rows of a frame are in one buffer that is written again in each frame in which a sprite changed.
- The extraction reads sprites from the world into one list. Assets are loaded by name; an entity waits (`WaitingForAssets`) until what it names is there (ADR-0013).
- PR #805 (open) sets the rule for sprites whose picture is not there: nothing is drawn while the file is read or its texture is made; a picture that failed is drawn white.

## Options considered

### 1. The tile set

1. **A sheet is the tile set**: a tile is the number of a cell of its grid. Nothing new to learn or to load; the editor already offers sheets; animated tiles can later use the lists of a sheet.
2. **A file of its own** for tile sets, with properties for each tile (solid, a sound of steps).
3. **The picture alone**, with the size of a cell in the component.

**Recommendation: 1.** Properties of a tile are a later step (collision, ADR-0014 decision 6); they can go into the sheet as a table keyed by cell when they come. Option 3 repeats the grid of the sheet in each layer.

### 2. Who names the sheet

1. **The component names the map and the sheet.** The map file holds only numbers.
2. **The map file names the sheet.**

**Recommendation: 1.** The same map can be drawn with another sheet (a winter version) by changing one field. The scene file then names every file that its entities need, so packs and "used by" see the sheet without reading the map, and the map is not an asset that names another asset.

### 3. The file of the tiles

1. **A text file of one field, `tiles`**, a multi-line string with one line for each row, from the top, and one word for each tile, separated by spaces. A word is the number of a cell, or `.` for no tile. After the number, the letters `x` (mirrored left to right), `y` (mirrored top to bottom) and `r` (a quarter turn to the left, after the mirrors) may follow.
2. **Lists of numbers in TOML** (`rows = [[0, 1], [2, 3]]`).
3. **A binary file**, or numbers packed into base64.

```toml
tiles = '''
0 0 1 1 0
2 . . 3x 2
4 4r 4 4y 4
'''
```

**Recommendation: 1.** It is read and changed by hand and by scripts, a change of one tile is a change of one line in a diff, and an error names the line. A map of 256 × 256 tiles is about 150 KB of text and is read in about 10 ms (see Cost). Option 2 is twice as long and needs commas. Option 3 cannot be read in a diff. The ending is `.vtiles`; the file is TOML, as sheets are, so that more fields can follow (a size of its own for each tile, layers of properties).

One file is one layer. A map of several layers is several entities, each with its Z.

### 4. Maps of other tools

1. **Not read now.** A program that reads the XML or JSON maps of a common map editor can write `.vtiles` files and a sheet; the engine reads only its own format.
2. **Read such maps directly** as a second kind of asset.

**Recommendation: 1.** Such formats hold several layers, objects, properties and their own tile numbering across several tile sets, compressed rows and infinite maps in pieces. Reading part of them would give maps that are drawn differently from how they look in that editor. A converter outside the engine, later, can be checked against a few files of such a tool.

### 5. Placement

- The entity is at the upper left corner of the tile in column 0, row 0. Columns go to +X, rows to -Y, as a page is read and as the file is written.
- `tile_size` is the size of a tile in units of the world, `[1, 1]` by default. The cell of the sheet is stretched to fill it, as `Sprite::size` does.
- The transform of the entity places, turns and scales the whole layer. Its Z orders the layer among other layers and sprites.
- A block is sorted with the sprites by the depth of its middle, as one sprite would be. A sprite between two layers at other Zs is drawn between them. In a layer, the order of the tiles does not matter, because they do not overlap.

### 6. The size of a block

Measured (see Cost) with 8, 16, 32 and 64 tiles in each direction. **Recommendation: 16 × 16.** Changing one tile in each frame costs about 0.02 ms more than a still frame with 16, 0.06 to 0.1 ms with 32 and 0.2 ms with 64. A view of 480 × 270 pixels with tiles of 16 pixels shows 30 × 17 tiles, at most 3 × 3 blocks of 16. With 8, a large view draws four times the draw calls (1,026 for a map of 256 × 256 tiles, about 1 ms). The size is a constant of the renderer, not a setting.

### 7. How a game changes a tile

1. **`TileLayer::set_tile(column, row, tile)`**: the change is kept in the component, in a list of changes shared between copies. The file and its asset are not changed. The renderer compares the list with the one of the frame before and makes again only the blocks with a changed tile.
2. **Change the asset** (`Assets<TileGrid>`): every layer that shows the same file would change.
3. **Replace the whole grid** in the component.

**Recommendation: 1.** A change belongs to one layer of one entity, and the file stays the one in the scene. Copying a component shares the list (an `Arc`); the first change after a copy makes its own. The changes are not written into scene files: a game that saves a map writes its own file.

### 8. What is not loaded and what is wrong

Following the rule of PR #805 for sprites (not merged when this was written, and followed here in the code of the layers):

- A layer whose tiles or sheet are not loaded is not drawn. The entity has `WaitingForAssets` until the tiles, the sheet and the picture of the sheet are there, and `FailedAssets` when one of them failed.
- A layer whose picture is not there yet is not drawn. A picture that failed is drawn white, as for a sprite.
- A tile whose cell is not in the sheet is left out, with one warning for the layer.
- A `tile_size` that is not two finite numbers above 0, or a transform that is not finite, draws nothing, with one warning for the layer.

## Cost

Measured with `time_of_a_large_map` (`crates/vibe-engine/tests/render_features/sprites/tile_cost.rs`): a map of 256 × 256 tiles of 4 units, a picture of 480 × 270 pixels, the test build of the workspace (`opt-level` 1 for the engine), on one development machine with a GPU of the desktop class. The time is the whole frame until the GPU has finished it, the median of 60 frames, in milliseconds.

| Block | View | Draw calls | Without the map | First frame, with reading the file | Still | One tile changed in each frame |
|---|---|---|---|---|---|---|
| 8 × 8 | 270 units, 50 blocks of 16 | 162 | 0.24 | 16.4 | 0.49 | 0.42 |
| 16 × 16 | 270 units | 50 | 0.24 | 12.3 | 0.33 | 0.36 |
| 32 × 32 | 270 units | 18 | 0.24 | 11.3 | 0.32 to 0.41 | 0.38 to 0.48 |
| 64 × 64 | 270 units | 6 | 0.24 | 10.8 | 0.30 | 0.55 |
| 8 × 8 | 1,024 units, the whole map | 1,026 | 0.24 | 15.5 | 1.02 | 1.01 |
| 16 × 16 | 1,024 units | 258 | 0.24 | 11.8 | 0.64 | 0.65 to 0.67 |
| 32 × 32 | 1,024 units | 66 | 0.24 | 10.8 | 0.46 to 0.52 | 0.57 to 0.60 |
| 64 × 64 | 1,024 units | 18 | 0.24 | 10.4 | 0.49 | 0.70 |

Two draw calls of the frame are not blocks. A changed tile sends the rows of its block: 256 × 68 bytes = 17 KB with 16 × 16. Blocks outside the view are not drawn and cost nothing on the GPU. The first frame reads and parses the file of 65,536 tiles and makes all blocks.

A layer that moves, or whose `tile_size`, colour, file of tiles or sheet change, makes all its blocks again, into the buffers that it has: all rows of the layer are made and sent again. This was not measured. A world without layers runs no code of the layers and its counts do not change (`tools/benchmark/counts.json`).

## Consequences

- A map of 200 × 200 tiles is one entity and two small files, not 40,000 entities in the scene.
- The sprite pass draws the blocks in the same sorted order as sprites, with its own buffer for each block. A frame with a layer and no sprites uses the pass; a frame without either does not.
- A block is drawn with motion vectors of zero for itself: with temporal smoothing, a layer that moves leaves a trail for a frame, as an object without its last place does. Layers are expected to stand still; a moving layer is a later step (a transform for each block in the shader).
- `PixelArtView` does not move tiles to whole pixels of the screen; a layer at a whole number of pixels per tile is on the pixels already.
- One picture for each layer: all its tiles come from one sheet.

## Public names

For the maintainer to choose. An alternative is in brackets where there is a real one.

- The ending `.vtiles` (`.vmap`), and in the file `tiles` (`rows`), `.` for no tile, and the letters `x`, `y` and `r`.
- `vibe-assets`: `TileGrid` (`TileMap`) with `parse`, `columns`, `rows` and `tile`; `Tile` with `cell`, `mirror_x`, `mirror_y`, `turned` (`quarter_turn`) and `new`; `TileGridError` with `line`.
- `vibe-engine`: `TileLayer` (`TileMapLayer`) with `map`, `sheet`, `tile_size`, `color`, `visible`, `new`, `with_tile_size`, `set_tile` and `tile`; `TileLayerAssets` with `map` and `sheet`.
- `vibe-renderer`: `SpriteBlock` with `new`, `rewrite`, `len`, `is_empty` and `run`; the field `SpriteRun::block`; `BLOCK_PLACE_LAYOUT`.
- `vibe-editor`: `NewComponent::TileLayer`.

## Not decided here

- Animated tiles (from the lists of a sheet), properties of tiles and collision with them.
- Maps on a diamond grid, tiles of several sizes in one layer, and maps without an end.
- A tile painter in the editor (ADR-0014, decision 8).
- Reading the maps of other tools.
