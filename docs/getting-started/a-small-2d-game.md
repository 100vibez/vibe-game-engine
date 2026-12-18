# A Small 2D Game

Fallen Stars is a game of a few hundred lines: a character walks through a meadow and collects stars. It is the example `examples/sprite-game`. This page shows how its parts fit, so that you can make a game like it.

Run from the repository root. Both examples on this page include their assets in the checkout and play sound.

```bash
cargo run --locked -p sprite-game
```

Choose Start with Enter. Walk with the arrow keys or W, A, S and D. Collect a star and check that the score changes. Esc pauses. When every star is found, the title screen returns after the results. See [the example controls and audio](https://github.com/100vibez/vibe-game-engine/blob/develop/examples/sprite-game/README.md).

The paths below are relative to `examples/sprite-game/`.

| Part | Where | More about it |
|---|---|---|
| The pictures and their sheets | `assets/sprites/` | [Sheets and Frame Lists](../rendering/sheets.md) |
| The camera, the character and the texts | The scene `assets/meadow.vscene` | [Scene Format](../scenes/scene-format.md) |
| The grass | A layer of a tile map: `assets/meadow.vtiles`, named in the scene | [Tile Maps](../rendering/tile-maps.md) |
| The trees and the stars | The map in `src/field.rs` | [Sprites](../rendering/sprites.md) |
| What moves and what counts | Systems in `src/hero.rs`, `src/stars.rs` and `src/camera.rs` | [Entity Component System](../architecture/ecs.md) |
| The title screen, the pause and the end of a round | `src/mode.rs` and `src/menus.rs` | [Menus](../systems/ui.md) |
| The music and the sounds | `src/sound.rs`, made by `make_sounds.py` | [Audio](../systems/audio.md) |

## The frame

`RenderConfig::for_2d()` draws no 3D objects and shows the colours of the pictures as they are in their files ([A 2D game](../rendering/overview.md#a-2d-game)). The game draws a picture of 320 × 180 pixels and shows it as large as whole pixels allow, with black around it, so that every pixel of the pictures is a square of the same size in any window ([A view of a fixed size](../rendering/sprites.md#a-view-of-a-fixed-size)):

```rust,no_run
use vibe_engine::prelude::*;

let config = RenderConfig {
    smoothing: Smoothing::FixedView(FixedView::new(320, 180)),
    ..RenderConfig::for_2d()
};
Game::new()
    .title("Fallen Stars")
    .resource(AssetRoot::new("assets"))
    .scene("assets/meadow.vscene")
    .render_pipeline_config(config)
    .run();
```

The paths of sheets and pictures are read against the `AssetRoot`. The path of the scene is not.

## The pictures

One picture holds all poses of the character, in cells of 16 × 24 pixels. The file `hero.vsheet` beside it says which cells follow each other:

```toml
picture = "sprites/hero.png"

[grid]
cell = [16, 24]
columns = 4
rows = 3

[lists.stand_side]
time = 0.6
frames = [8, 9]

[lists.walk_side]
time = 0.13
frames = [10, 8, 11, 8]
```

There is no list for left: the game mirrors the picture of right. A second file, `hero.png.vmeta`, makes the pixels hard ([Pixel art](../rendering/sprites.md#pixel-art)). The meadow has a sheet of its own. A thing that stands still, such as a tree, is a list of one frame in it.

## What is in the scene, and what is not

The scene has what is there once. The camera shows 180 pixels of the pictures from top to bottom, one for each pixel of the view, and `PixelArtView` moves it and the sprites in whole pixels of the pictures:

```json
"Camera": { "projection": { "Orthographic": { "height": 11.25, "near": 0.1, "far": 100.0 } } },
"PixelArtView": { "pixels_per_unit": 16.0 }
```

The character has a component of the game, `Hero`, beside those of the engine. The game registers its name with `Game::register_component::<Hero>("Hero")`:

```json
"Hero": { "speed": 4.5 },
"Sprite": { "pixels_per_unit": 16.0, "anchor": [0.5, 1.0] },
"SpriteAnimation": { "sheet": "sprites/hero.vsheet", "list": "stand_down" }
```

The anchor `[0.5, 1.0]` is the middle of the lower edge. So the place of the character is the place of its feet.

The grass under everything is one entity of the scene, with a layer of a [tile map](../rendering/tile-maps.md). Its file has one number for each of the 960 squares, a cell of the sheet of the meadow:

```json
"TileLayer": { "map": "meadow.vtiles", "sheet": "sprites/meadow.vsheet" }
```

The entity is at the upper left corner of the field, (0, 24), and at Z = -2, behind all that stands on the grass. A tile is one unit, the size of a square.

What stands on the grass is a map of letters in the code. A system that runs once, at the start, makes a sprite for each letter. In the scene, each tree would be an entity to write by hand:

```rust,no_run
use vibe_engine::prelude::*;

/// `T` is a tree, `*` a star, `.` grass.
const MAP: [&str; 3] = [
    "T..*",
    "....",
    "*..T",
];

fn grow_trees(mut commands: Commands) {
    for (row, line) in MAP.iter().enumerate() {
        for (column, letter) in line.chars().enumerate() {
            if letter == 'T' {
                let foot = Vec2::new(column as f32 + 0.5, (MAP.len() - 1 - row) as f32);
                commands.spawn((
                    Transform::from_position(foot.extend(depth(foot.y))),
                    Sprite::default().with_pixels_per_unit(16.0).with_anchor([0.5, 1.0]),
                    SpriteAnimation::new("sprites/meadow.vsheet", "tree"),
                ));
            }
        }
    }
}

/// What is lower on the screen is in front.
fn depth(y: f32) -> f32 {
    -y / MAP.len() as f32
}
```

## Behind a tree and in front of it

Sprites are drawn from far to near by their Z. Seen from above, a thing that is lower on the screen is nearer. `depth` makes a Z of the height, for the trees once and for the character whenever it walks. So the character disappears behind a tree when its feet are higher than the foot of the tree, and covers it when they are lower. The layer of the grass has a Z behind all of them.

## Walking

The keys are an [action with a value](../systems/input.md#actions-with-a-value). Two keys at right angles give a direction of length 1, so the character is not faster on a diagonal:

```rust,no_run
use vibe_engine::input::ActionBindings;
use vibe_engine::prelude::*;

use vibe_engine::advanced::serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
struct Hero {
    speed: f32,
}
component!(Hero);

fn bind_keys(mut actions: ResMut<InputActions>) {
    let walk = ActionBindings::new()
        .with_vector(KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight)
        .with_vector(KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D);
    actions.add_action("Walk", walk);
}

fn walk(
    time: Res<Time>,
    actions: Res<InputActions>,
    (keyboard, mouse, touches): (Res<Keyboard>, Res<Mouse>, Res<Touches>),
    mut heroes: Query<(&Hero, &mut Transform, &mut Sprite, &mut SpriteAnimation)>,
) {
    let direction = Vec2::from(actions.vector("Walk", &keyboard, &mouse, &touches));
    for (hero, mut transform, mut sprite, mut animation) in &mut heroes {
        transform.position += (direction * hero.speed * time.delta_secs()).extend(0.0);
        if direction.x != 0.0 {
            sprite.mirror_x = direction.x < 0.0;
        }
        animation.play(if direction == Vec2::ZERO { "stand_side" } else { "walk_side" });
    }
}
```

The query requires `Hero`, so animated trees stay rooted. Multiplying the hero’s speed by elapsed time keeps movement independent of the frame rate. `play` goes on with a list that plays already, so the system calls it in every frame.

## Taking a star

There is no physics in this game. The feet of the character and a star are two rectangles, and the star is taken when they overlap:

```rust
use vibe_engine::prelude::*;

/// Whether two rectangles overlap, each given by its lowest and its highest corner.
fn overlap(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> bool {
    a.0.cmplt(b.1).all() && b.0.cmplt(a.1).all()
}

let feet = (Vec2::new(2.0, 1.0), Vec2::new(3.0, 2.0));
assert!(overlap(feet, (Vec2::new(2.5, 1.5), Vec2::new(3.5, 2.5))));
assert!(!overlap(feet, (Vec2::new(4.0, 1.0), Vec2::new(5.0, 2.0))));
```

The star then loses its component `Star`, so that it counts once, and plays the list `spark` once. The event `SpriteAnimationEnded` says when the spark is over, and the game removes it.

The score is a resource. A text changes only when the score did:

```rust,no_run
use vibe_engine::prelude::*;

struct Score(usize);
resource!(Score);

fn show_score(score: Res<Score>, mut texts: Query<(&Name, &mut TextOnScreen)>) {
    if !score.is_changed() {
        return;
    }
    for (name, mut text) in &mut texts {
        if name.as_str() == "Score" {
            text.text = format!("Stars {}", score.0);
        }
    }
}
```

## The camera

The camera is put at exactly the place of the character, so the character stays on the same pixels of the screen while the meadow moves. At the edges of the field it stops. For that the game has to know how much is seen. [`CameraView`](../systems/input.md#what-is-under-the-mouse) knows it, so the system does not depend on how the frame is drawn:

```rust,no_run
use vibe_engine::prelude::*;

/// The width and the height of what the camera shows, in units of the world.
fn shown_size(view: &CameraView) -> Vec2 {
    let corner = view.ray(view.corner()).origin;
    let other_corner = view.ray(view.corner() + view.size()).origin;
    (other_corner - corner).truncate().abs()
}
```

## The order of the systems

The following sketch shows the registration order. It assumes you have defined `walk`, `take_stars`, `show_score` and `follow_hero`. This chapter explains the overlap and camera calculations for `take_stars` and `follow_hero` but leaves those two systems to you.

All systems run in the phase `Update`, in one row, so that each sees what the one before it did in the same frame: first the menus and the mode of the game, then walk, take stars, remove sparks, show the score, and last move the camera, count the time and play the sounds of the menus.

```rust,no_run
use vibe_engine::prelude::*;

# fn walk() {}
# fn take_stars() {}
# fn show_score() {}
# fn follow_hero() {}
struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_system((walk, take_stars, show_score, follow_hero).chain());
    }
}
```

After `Update` the engine chooses the frame of each list and draws.

## A test that plays

`tests/play.rs` plays the game without a window: it holds the key A for a second and checks that the score went up. How a test gives input is in [Recording and playing input](../systems/input.md#recording-and-playing-input).

## What to try

- Change the map: move the stars, plant trees.
- Draw another character into `hero.png`.
- Let trees block the way. The test for two rectangles is there already.

## Try a platformer

```bash
cargo run --locked -p platformer
```

Press Enter on Start, run with A and D, and jump with Space. Jump up through a bridge of planks and land on top. Hold S and jump to drop through the planks. The same input on solid ground jumps instead. See [the platformer controls](https://github.com/100vibez/vibe-game-engine/blob/develop/examples/platformer/README.md) and [feature setup](../reference/api.md#find-a-working-example).

These examples load files from their source directories. To make a standalone project with a sprite you can package, follow [Your first project](first-project.md).
