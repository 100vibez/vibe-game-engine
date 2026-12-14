# Sheets and Frame Lists

A **sheet** is a picture with many small ones, and a file that says where they are. The file also has **lists of frames**: which small pictures follow each other, and how long each is shown. A [sprite](sprites.md) plays such a list: a figure walks, a coin turns, a fire burns ([REQ-ASSET-027](../requirements/assets/REQ-ASSET-027.md), [REQ-RND-050](../requirements/rendering/REQ-RND-050.md), [ADR-0044](../decisions/ADR-0044-sheets-and-frame-lists.md)). Two sheets of a whole game are explained in [A Small 2D Game](../getting-started/a-small-2d-game.md).

## The file

The name of the file ends in `.vsheet`. It is [TOML](https://toml.io), and you write it with a text editor:

```toml
# sprites/hero.vsheet
picture = "sprites/hero.png"

[grid]
cell = [16, 24]      # width and height in pixels
columns = 4
rows = 2

[rects]
sword = [64, 0, 32, 16]      # left edge, upper edge, width, height

[lists.walk]
time = 0.1      # seconds for each frame
frames = [4, 5, 6, 7]

[lists.attack]
time = 0.05
frames = [0, { cell = 1, time = 0.2 }, "sword"]
```

| Entry | Meaning |
|---|---|
| `picture` | The picture, as the path of its file against the [asset root](basics.md#where-files-are-read-from), as everywhere. It is not read from the folder of the sheet |
| `[grid]` | Equal cells from the top left corner of the picture, without space between them. They are counted from 0, from left to right and then row by row: with 4 columns, the second row begins with cell 4. A sheet without equal cells leaves it out |
| `[rects]` | Parts of the picture with names, in pixels from the top left corner. They can lie anywhere, also over the grid |
| `[lists.NAME]` | A list of frames: `frames`, and `time`, the seconds for each frame |

A frame is the number of a cell or the name of a rectangle. A frame with a time of its own is a table: `{ cell = 1, time = 0.2 }` or `{ rect = "sword", time = 0.2 }`. `time` of the list can be left out when every frame has its own.

How the picture is read, such as with hard pixels, is in the `.vmeta` file beside the picture ([Pixel art](sprites.md#pixel-art)).

## Playing a list

Give the entity a `SpriteAnimation` beside its `Sprite`:

```rust,no_run
use vibe_engine::ecs::EventReader;
use vibe_engine::prelude::*;

fn spawn_hero(mut commands: Commands) {
    commands.spawn((
        Transform::default(),
        Sprite::default().with_pixels_per_unit(16.0).with_anchor([0.5, 1.0]),
        SpriteAnimation::new("sprites/hero.vsheet", "stand"),
    ));
}

fn choose_list(keyboard: Res<Keyboard>, mut heroes: Query<&mut SpriteAnimation>) {
    for mut hero in &mut heroes {
        if keyboard.just_pressed(KeyCode::Space) {
            hero.play_once("attack");
        } else if hero.looped || hero.has_ended() {
            let walks = keyboard.pressed(KeyCode::ArrowRight);
            hero.play(if walks { "walk" } else { "stand" });
        }
    }
}

fn after_the_end(mut ended: EventReader<SpriteAnimationEnded>) {
    for event in ended.read() {
        println!("{:?} has played {}", event.entity, event.list);
    }
}
```

| Field | Meaning | Default |
|---|---|---|
| `sheet` | The sheet, as the path of its file | Empty: nothing plays |
| `list` | The name of the list in the sheet | Empty: nothing plays |
| `looped` | Whether the list starts again after its last frame. Otherwise the last frame stays | `true` |
| `speed` | 2 plays the list in half its time. With 0 or less it stands still | 1 |
| `paused` | Whether the list stands still | `false` |

| Method | What it does |
|---|---|
| `play(list)` | Plays a list again and again. A list that plays already goes on, so a system can call it in every frame |
| `play_once(list)` | Plays a list once, from its first frame, also when it plays already |
| `restart()` | Starts the list again from its first frame |
| `frame()` | The frame that is shown, counted from 0. `None` while nothing plays |
| `has_ended()` | Whether a list that plays once is over |

A list starts from its first frame when the component appears, and when `sheet` or `list` changes.

### What the engine writes

The engine writes `picture` and `rect` of the `Sprite`, and nothing else of it. The picture is always that of the sheet, as its rectangles mean nothing in another picture. What a game writes into these two fields while a list plays is replaced in the same frame. A part that stays the same is not written again.

Until the sheet and its picture are loaded, the sprite shows what the game gave it. So does a sprite whose sheet failed or has no list of that name. The log says which.

### The time

- **It is the time of the frame**, `Time::delta`. A frame that takes long goes over as many frames of the list as it has to. What is left of its time counts for the next one, so a list does not get slower or faster with the rate of the display.
- **The order.** The engine does this at the start of the phase `Derive`. A list that a system of `Update` chooses is seen in the same frame, and its first frame has its whole time.
- **The end** of a list that plays once is the event `SpriteAnimationEnded`, sent once, also when one long frame goes over the whole list. A system of `Update` reads it in the next frame. A list that is changed or started again before its end sends none.
- **Pause.** The engine has no pause for the whole game: `Time` goes on behind a pause menu, and so do lists, as sounds do. A game that wants them to stand still sets `paused`:

```rust,no_run
use vibe_engine::prelude::*;

struct GamePaused(bool);
resource!(GamePaused);

fn pause_sprites(paused: Res<GamePaused>, mut sprites: Query<&mut SpriteAnimation>) {
    if paused.is_changed() {
        for mut sprite in &mut sprites {
            sprite.paused = paused.0;
        }
    }
}
# use vibe_engine::ecs::DetectChanges;
```

## In a scene file and in the editor

```json
"Sprite": { "pixels_per_unit": 16.0, "anchor": [0.5, 1.0] },
"SpriteAnimation": { "sheet": "sprites/hero.vsheet", "list": "walk" }
```

The `Sprite` needs no picture of its own. In the editor, and in every picture of a scene that does not run, the first frame of the list is shown, and nothing plays. Nothing of it is written into the scene: the file keeps the `Sprite` as you set it, and never has the frame that was shown or the place in the list.

The sheet and its picture belong to the scene as every other file does: the entity has the mark `WaitingForAssets` until both are loaded, and both are put into the [pack](../scenes/scene-driven-games.md). The handle of the sheet is in `SpriteAnimationAssets`, and its data in the store `Assets<Sheet>`.

## When a sheet is wrong

A sheet that is wrong is not used at all. Its state is `Failed`, its entities have the mark `FailedAssets`, and the log says the file, the line and the entry once:

```text
Failed to load the sheet 'sprites/hero.vsheet': line 18: the list 'attack', frame 3: no rectangle has the name 'swrod'
```

Found in this way are a field that a sheet does not have, a frame that the grid or the rectangles do not have, a list without frames, a time that is not above 0, and a cell or a rectangle without a size. A grid or a rectangle that reaches out of the picture is found when the picture is loaded:

```text
Failed to load the sheet 'sprites/hero.vsheet': the rectangle 'sword' [64, 0, 32, 16] reaches out of the picture 'sprites/hero.png', 80x48 pixels
```

## A sheet without a list

A game can read the rectangles of a sheet by itself, for example for the cards of a game. `AssetHolds` keeps the sheet and its picture loaded:

```rust,no_run
use vibe_engine::prelude::*;

/// Gives a sprite the rectangle of a name.
fn show_card(sheet: &Sheet, name: &str, sprite: &mut Sprite) {
    sprite.picture = Some(sheet.picture().to_owned());
    sprite.rect = sheet.rect(name).map(PictureRect::from);
}
```
