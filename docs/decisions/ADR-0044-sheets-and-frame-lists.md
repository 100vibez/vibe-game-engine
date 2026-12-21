# ADR-0044: A sheet is a text file with a picture, names and lists of frames, and a component plays a list

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#690) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-ASSET-027, REQ-RND-050. Issue #657 |

## Context

ADR-0014 (step 2) asks for sheets with named rectangles, and for lists of frames with times that a sprite plays. A `Sprite` shows a rectangle of a picture, and another rectangle costs one new row (ADR-0038).

What has to be decided: the syntax of the file, what happens with a file that is wrong, whose picture the sprite shows, where the place in the list is kept, which time it follows, where in the frame it happens, and what is shown where nothing runs.

## The file

```toml
picture = "sprites/hero.png"

[grid]
cell = [16, 24]
columns = 4
rows = 2

[rects]
sword = [64, 0, 32, 16]

[lists.walk]
time = 0.1
frames = [4, 5, 6, { cell = 7, time = 0.3 }]

[lists.attack]
time = 0.05
frames = [0, 1, "sword"]
```

- **TOML, with the ending `.vsheet`.** A person writes it, so ADR-0017 gives it TOML and an ending of the form "`v` and one short word". `vibe-assets` reads TOML already, for the project file.
- **The picture is a path against the asset root**, as in every component. A path against the folder of the sheet would be shorter, but the same text would then mean two files in two places.
- **A frame is one number or one name.** Cells are counted from 0, row by row. A pair of column and row is easier to find in a drawing program, but a list of eight frames is then eight pairs. A second way to write the same cell can be added when somebody misses it.
- **The grid says how many columns and rows it has.** They could be computed from the picture, but then a number outside the grid is found only with the picture, and a picture that got wider would give every cell another number.
- **No space between the cells, and no edge around them.** A `rect` shows nothing of its neighbours (ADR-0038), so a sheet needs no space. No file that needs it is at hand. A cell that lies elsewhere can be a rectangle with a name.
- **Times are seconds**, as everywhere in the engine. They are kept in whole nanoseconds, so adding them loses nothing.
- **One wrong entry makes the whole sheet fail.** The other way is to leave the entry out and go on. But then a figure does not attack, and nobody knows why. The error has the line, the entry and the reason.
- **A rectangle outside the picture makes the sheet fail as well**, when the picture is loaded. A `rect` that code writes only gives a warning and repeats the edge, because nobody knows the size of the picture where it is written. For a sheet the engine does know it, and one rule for all errors is easier to learn.

## The asset

A sheet is loaded as a model is: its file is read on a loading thread, then its picture is asked for, and the sheet becomes loaded when the picture is loaded or has failed. So `WaitingForAssets` covers both, and a sprite never shows a frame of a picture that is not there. The sheet counts as a use of the picture. The build step reads the sheets of a scene to find their pictures, and refuses one that is wrong.

The type `Sheet` is in `vibe-assets`, where the parser of TOML is. `PictureRect` is in `vibe-renderer`, and neither crate knows the other, so the rectangles of a `Sheet` are four numbers, as in the file. `PictureRect` is made `From` them.

## The component

`SpriteAnimation` stands beside `Sprite` and names a sheet and a list. A system writes `Sprite::picture` and `Sprite::rect`.

### The picture of the sheet replaces that of the sprite

The rectangles of a sheet mean nothing in another picture. If the sprite kept its own, the name of the picture would be in two places that have to agree, and a change of the sheet would show parts of the wrong picture. A game that wants the same movement in other colours has a second sheet, or uses `Sprite::color`.

### The place in the list is in the component, and in no file

It is a private field that serde leaves out, as the request in `AudioSource` is. Other ways:

- **A second component that the engine adds.** A game would read two components, and the second would come a step after the first.
- **Public fields.** A scene file would then have the frame at which somebody saved it.

The engine writes the field without marking the component as changed, so `Changed<SpriteAnimation>` means that the game changed it. `Sprite` is written only when the picture or the rectangle is another one.

A scene file is made from the document of the editor, not from the running world, so what plays cannot get into it there. A game that writes its own components gets the fields that it set. The `Sprite` in the running world has the part that is shown, and that is what a game would write if it saved that component by itself.

### Again and again is the default

Most things that a scene places and no code touches repeat: water, fire, coins, a figure that stands. A list that plays once is nearly always started by code, with `play_once`. `AudioSource` has the other default, as most sounds are heard once.

Whether a list repeats could also be in the sheet. But the same list is used both ways, and the game that waits for the end has to know it.

### The time is that of the frame

`Time::delta` of the frame, not the fixed step: what is shown changes with the frames that are shown, and a list does not change what happens in the game. A test or a recording of input that sets the length of the frames gets the same frames of the list again.

The frame in which a list starts does not count for it, so its first frame is shown for its whole time. The place in the list is one time since its start, not a frame and a rest. A long frame is then one step: the place, without the whole repetitions, and a search in the ends of the frames.

**There is no pause for the whole game** in the engine. `PhysicsConfig::paused` stops physics; sounds and `Time` go on. Sprites go on too: in a game whose menu has moving sprites, this is right. A game that wants them to stand still sets `paused` on those it means. One pause for everything would be a property of the clock, and a decision of its own.

### Where in the frame

At the start of the phase `Derive`: after the handles of the sheets, and before the handles of the pictures. So it comes after every system of `Update`, whatever order the game gave them, and before everything that reads `Sprite`. The end of a list is an event, which a system of `Update` reads in the next frame, as it does with the events of the assets.

A sheet becomes loaded later in the same phase, so its first frame is shown one frame after that. To avoid this, the handles of the pictures would have to be derived a second time in every frame.

### A scene that is not played shows the first frame

The view of the editor has a world without systems. Before it draws, it puts the first frame of its list on each sprite, with the same code and a step of zero. Without that, a sprite whose picture comes from its sheet would be one white pixel, and could not be placed. Nothing plays there: the editor draws one picture for a change and then stops (REQ-EDITOR-005).

## Cost

A frame of an app without a window, in a release build, with 10,000 sprites on the processor of one development machine. Median of 500 frames, in milliseconds. Drawing is not in it; what a changed part costs there is in ADR-0038.

| Sprites | Frame | More than without |
|---|---|---|
| Without `SpriteAnimation` | 0.037 | |
| That stand still | 0.161 | 0.124 |
| That play, about a sixth of them with another part in each frame | 0.607 | 0.570 |
| That all have another part in each frame | 1.845 | 1.808 |

The last row is not a game: each list goes on by a whole frame in each frame of the app. `time_of_ten_thousand_playing_sprites` measures this again.

## Consequences

- A sheet can be changed without compiling the game. There is no reading of a changed file while the game runs, as for every asset.
- Many sprites that start the same list in the same frame move in step. A game gives them a `speed` that differs a little, or starts them at different times.
- `Assets<Sheet>`, `AssetHolds` and the marks work with sheets as with every other asset.
- A picture that a sheet and a scene both name is one asset.

## Public names

For the maintainer to choose. An alternative is in brackets where there is a real one.

- The ending `.vsheet`, and in the file `picture`, `grid` with `cell`, `columns` and `rows`, `rects` (`parts`), `lists` with `time` and `frames`, and in a frame `cell`, `rect` and `time`.
- `vibe-assets`: `Sheet` with `parse`, `picture`, `cell`, `rect`, `list`, `rect_names`, `list_names` and `check_picture`; `FrameList` with `frames`, `length`, `frame_at` and `end_of`; `SheetFrame` with `rect` and `time`; `SheetError` with `line`.
- `vibe-engine`: `SpriteAnimation` (`SheetPlayer`) with `sheet`, `list`, `looped`, `speed`, `paused`, `new`, `once`, `with_speed`, `play`, `play_once`, `restart`, `frame` and `has_ended`; `SpriteAnimationEnded` with `entity` and `list`; `SpriteAnimationAssets` with `sheet`.
- `vibe-renderer`: `From<[u32; 4]>` for `PictureRect`.
- `vibe-editor`: `NewComponent::SpriteAnimation`.

## Not decided here

- Blending from one frame to the next, rules for changing from one list to another, and other values that change over time.
- Reading the files of drawing programs.
- A window of the editor for sheets, and a view of a list that plays.
- One pause for the whole game.
