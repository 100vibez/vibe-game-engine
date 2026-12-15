# Tile Maps

A **tile map** draws a level from small square pictures in a grid: grass, walls, water. One layer of a map is one entity with a `TileLayer`. Its tiles are in a file of their own, and each tile is a cell of a [sheet](sheets.md). A map of 200 × 200 tiles is one entity and two small files, not 40,000 entities in the scene ([REQ-RND-065](../requirements/rendering/REQ-RND-065.md), [REQ-ASSET-028](../requirements/assets/REQ-ASSET-028.md), [ADR-0081](../decisions/ADR-0081-tile-maps.md)). The ground of [A Small 2D Game](../getting-started/a-small-2d-game.md) is one.

## The file of the tiles

The name of the file ends in `.vtiles`. It is [TOML](https://toml.io) with one field, `tiles`: one line for each row, from the top, and one word for each tile, separated by spaces.

```toml
# levels/meadow.vtiles
tiles = '''
0 0 1 1 0
2 . . 3x 2
4 4r 4 4y 4
'''
```

| Word | Tile |
|---|---|
| `7` | Cell 7 of the sheet, counted from 0 at the upper left, row by row |
| `.` | No tile |
| `7x` | Cell 7, mirrored left to right |
| `7y` | Cell 7, mirrored top to bottom |
| `7r` | Cell 7, turned a quarter to the left. With `x` or `y`, the mirror comes first: `7xr` |

All rows have the same number of tiles. Empty lines and spaces at the ends of lines do not count, and `#` starts a comment outside the quotes. The tiles take their pictures from the grid of the sheet; its `rects` and `lists` are not used by a layer.

## A layer

```rust,no_run
use vibe_engine::prelude::*;

fn spawn_ground(mut commands: Commands) {
    commands.spawn((
        // The upper left corner of the map, behind the sprites at Z = 0.
        Transform::from_position(Vec3::new(0.0, 24.0, -2.0)),
        TileLayer::new("levels/meadow.vtiles", "sprites/meadow.vsheet").with_tile_size(1.0, 1.0),
    ));
}
```

| Field | Meaning |
|---|---|
| `map` | The file of the tiles |
| `sheet` | The sheet whose cells the tiles are. Another sheet with the same grid draws the same map in other colours |
| `tile_size` | Width and height of a tile in units of the world. The cell is stretched to fill it. `[1, 1]` by default |
| `color` | Multiplies the colours of the picture, as for a sprite. White by default |
| `visible` | Whether the layer is drawn |

The entity is at the upper left corner of the first tile. Columns go to the right (+X) and rows down (-Y). The transform of the entity moves, turns and scales the whole layer.

A map with several layers (ground, walls, things on the ground) is several entities, each with its file and its Z. Layers and [sprites](sprites.md) are drawn from far to near: a character at Z = 0 walks in front of a ground at -2 and behind a layer of tree tops at 1.

## Changing a tile

A game changes a tile of one layer with `set_tile`. It is drawn from the next frame on. The file does not change, nor do other layers that show it.

```rust,no_run
use vibe_engine::prelude::*;

/// Opens the door at column 12, row 4: cell 9 is an open door.
fn open_door(mut layers: Query<&mut TileLayer>) {
    for mut layer in &mut layers {
        layer.set_tile(12, 4, Some(Tile::new(9)));
    }
}

/// Removes a tile, and turns another one.
fn dig(mut layers: Query<&mut TileLayer>) {
    for mut layer in &mut layers {
        layer.set_tile(3, 7, None);
        let turned = Tile { turned: true, ..Tile::new(2) };
        layer.set_tile(4, 7, Some(turned));
    }
}
```

`layer.tile(&grid, column, row)` reads the tile that is drawn there, with the changes of the game. The grid is that of the file, in `Assets<TileGrid>`, and its handle is in `TileLayerAssets`. The changes are not written into scene files.

## Solid tiles

With the feature `physics-2d` of `vibe-engine`, the component `TileColliders` makes every tile of a layer solid for the physics in 2D, and makes its colliders again around a tile that `set_tile` makes empty or solid. See [Colliders from tile maps](../systems/physics.md#colliders-from-tile-maps).

## What it costs

The renderer cuts a layer into blocks of 16 × 16 tiles. Each block is made once, kept on the GPU and drawn with one call; blocks outside the view are not drawn. A changed tile makes its block again: 256 rows of 72 bytes, whatever the size of the map. A world without layers does no work for them.

A map of 256 × 256 tiles, of which 50 blocks are in view, takes about 0.1 ms more in a frame than none on one development machine, also with a tile changed in each frame. [REQ-RND-065](../requirements/rendering/REQ-RND-065.md) has the numbers.

A layer that moves, or whose `tile_size`, `color`, `map` or `sheet` changes, makes all its blocks again. Move the camera, not the layer. With temporal anti-aliasing, a layer that moves leaves a trail for a frame.

A layer that follows the camera by a part, for clouds or hills far behind the level, is not a layer that moves: put `Parallax` on it (or on its parent), as for [sprites](sprites.md#layers-that-follow-the-camera). Its blocks are kept, and a frame in which the camera moves sends only the move of the layer, 32 bytes. The blocks that are drawn are those that the camera sees where the layer is drawn, and with a `PixelArtView` the layer stays on whole pixels of the art at any factor. A map of 256 × 256 tiles that follows the camera takes as long as one that does not ([REQ-RND-070](../requirements/rendering/REQ-RND-070.md)).

## In a scene file and in the editor

```json
"TileLayer": { "map": "levels/meadow.vtiles", "sheet": "sprites/meadow.vsheet", "tile_size": [1.0, 1.0] }
```

Every field can be left out. In the editor, **Add Component** adds a `TileLayer`, and the inspector offers the files of tiles and the sheets of the project for its fields. There is no painter of tiles yet: write the file with a text editor or a script.

The file of the tiles, the sheet and its picture belong to the scene as every other file does: the entity has the mark `WaitingForAssets` until all three are loaded, and all three are put into the [pack](../scenes/scene-driven-games.md).

## When something is missing or wrong

| What | What is drawn |
|---|---|
| The file of the tiles or the sheet is not loaded yet | Nothing |
| The picture of the sheet is read, or its texture is made | Nothing |
| The picture failed | White tiles, so the layer shows its `color` |
| A tile whose cell the sheet does not have | Nothing in its place. The log says it once for the layer |
| A `tile_size` that is not two finite numbers above 0, or a transform that is not finite | Nothing. The log says it once for the layer |

A file of tiles that is wrong is not used. Its state is `Failed`, its entities have the mark `FailedAssets`, and the log says the file, the line and what is wrong once:

```text
Failed to load the tiles 'levels/meadow.vtiles': line 3: the row has 4 tiles, and the first row, in line 2, has 5
```

Maps made in other programs are not read. A script can write their tiles into a `.vtiles` file.
