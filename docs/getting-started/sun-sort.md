# Build Sun Sort

Catch six of eight falling suns. Each one moves faster than the last. You’ll build the board from 3D shapes, read the keyboard, show a score and test a full round without opening a window.

## Run the game

Use the `my-game` package from [A scene in code](quick-start.md#a-scene-in-code). The same `vibe-engine` dependency is enough. The game uses the built-in font and needs no asset files.

Save a copy of the starter if you want to keep it. Replace `my-game/src/main.rs` with the complete program below. From the `my-game` folder, run `cargo run`.

Press **Space** to start. Tap **Left** or **Right** once per lane. Catch a sun by lining up the basket before the sun reaches the bottom. Press **Space** after the eighth sun to play again, or **Escape** to exit.

## Complete program

```rust,no_run
use vibe_engine::core::EndRequest;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{QualityTier, SunShadows};

const PATTERN: [i32; 8] = [-1, 1, 0, 1, -1, 0, -1, 1];
const TRACK: f32 = 8.;
const GAP: f32 = 2.3;

#[derive(Default)]
struct Round {
    playing: bool,
    lane: i32,
    turn: usize,
    progress: f32,
    caught: usize,
}
resource!(Round);

impl Round {
    fn target(&self) -> i32 {
        PATTERN[self.turn.min(PATTERN.len() - 1)]
    }
    fn tick(&mut self, step: i32, seconds: f32) {
        if !self.playing {
            return;
        }
        self.lane = (self.lane + step).clamp(-1, 1);
        self.progress += seconds * (0.62 + 0.07 * self.turn as f32);
        if self.progress < 1.0 {
            return;
        }
        self.caught += usize::from(self.lane == self.target());
        self.turn += 1;
        self.progress -= 1.;
        self.playing = self.turn < PATTERN.len();
        if !self.playing {
            println!("{}", self.label());
        }
    }
    fn label(&self) -> String {
        let text = if self.playing {
            "Left / Right to switch lanes"
        } else if self.turn == 0 {
            "Catch 6 of 8 suns   |   Space to start"
        } else if self.caught >= 6 {
            "Sky lit!   |   Space to play again"
        } else {
            "Need 6 suns   |   Space to retry"
        };
        format!(
            "SUN SORT   /   {} of {} caught   /   {text}",
            self.caught, self.turn
        )
    }
    fn z(&self) -> f32 {
        if self.turn == PATTERN.len() {
            return -100.;
        }
        TRACK * (self.progress - 0.5)
    }
}

struct Play;
impl Plugin for Play {
    fn build(&self, app: &mut App) {
        app.insert_resource(Round::default())
            .add_system((drive, draw).chain());
    }
}

fn drive(
    keys: Res<Keyboard>,
    time: Res<Time>,
    mut state: ResMut<Round>,
    mut exit: ResMut<EndRequest>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.ask();
    }
    if !state.playing && keys.just_pressed(KeyCode::Space) {
        *state = Round {
            playing: true,
            ..Round::default()
        };
    }
    let step = i32::from(keys.just_pressed(KeyCode::ArrowRight))
        - i32::from(keys.just_pressed(KeyCode::ArrowLeft));
    state.tick(step, time.delta_secs());
}

fn draw(
    state: Res<Round>,
    mut objects: Query<(&Name, &mut Transform)>,
    mut labels: Query<&mut TextOnScreen>,
) {
    for (name, mut t) in &mut objects {
        match name.as_str() {
            "Sun" => t.position = Vec3::new(state.target() as f32 * GAP, 0.65, state.z()),
            "Basket" => t.position.x = state.lane as f32 * GAP,
            _ => {}
        }
    }
    for mut text in &mut labels {
        text.text = state.label();
    }
}

fn tracks(scene: &mut SceneDocument) {
    scene
        .spawn_plane()
        .scale(40., 1., 40.)
        .material(Material::from_rgb(0.02, 0.04, 0.09))
        .build();
    for x in [-GAP, 0., GAP] {
        scene
            .spawn_cube()
            .scale(2., 0.08, 9.5)
            .position(x, 0., 0.)
            .material(Material::from_rgb(0.045, 0.11, 0.16))
            .build();
        for row in -3..=3 {
            scene
                .spawn_cube()
                .scale(0.08, 0.02, 0.18)
                .position(x, 0.05, row as f32)
                .color(Color::GRAY)
                .build();
        }
    }
}

fn board(state: &Round) -> SceneDocument {
    let mut scene = SceneDocument::new("Sun Sort");
    scene
        .spawn("View")
        .position(0., 13., 6.)
        .looking_at(Vec3::ZERO)
        .camera_orthographic(11.)
        .build();
    let light = DirectionalLight::new(Vec3::new(-0.4, -1., -0.3), Vec3::ONE)
        .with_intensity(2.)
        .with_shadows(true);
    scene
        .spawn("Light")
        .component("DirectionalLight", &light)
        .build();
    tracks(&mut scene);
    scene
        .spawn("Basket")
        .mesh_cube()
        .position(state.lane as f32 * GAP, 0.24, 4.)
        .scale(1.86, 0.4, 1.)
        .material(Material::from_rgb(0.02, 0.84, 0.71))
        .build();
    scene
        .spawn("Sun")
        .mesh_sphere()
        .position(state.target() as f32 * GAP, 0.65, state.z())
        .material(Material::from_rgb(1., 0.48, 0.01))
        .build();
    let label = TextOnScreen::new(state.label())
        .with_look(TextLook::new(21.).with_outline(1.5, Color::BLACK))
        .at(ScreenPlace::TopRight, [-24., 18.]);
    scene.spawn("HUD").component("TextOnScreen", &label).build();
    scene
}

fn settings() -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::Medium),
        ..RenderConfig::default()
    }
}

fn game() -> Game {
    Game::new()
        .title("Sun Sort")
        .window_size(1024, 640)
        .render_pipeline_config(settings())
        .scene_document(board(&Round::default()))
        .plugin(Play)
}

fn main() {
    game().run();
}
```

## How one catch works

1. **Read the keys.** `drive` checks [keyboard input](../systems/input.md) once per frame. A new press moves one lane. Holding a key does not repeat the move.
2. **Advance the round.** The [resource](../architecture/ecs.md) `Round` stores the basket lane, sun index, progress and score. A lane is −1, 0 or 1. When progress reaches 1, the lanes must match to score. Subtracting 1 keeps the unused part of the frame for the next sun.
3. **Draw the result.** `chain()` runs `draw` after `drive`. The two named objects move, the tracks stay in place and the [score](../systems/text.md#text-on-the-screen) changes in the same frame. The camera looks down the board with an orthographic projection.

Try changing the first value in `PATTERN` from −1 to 0. Start a round without moving. You should catch the first sun in the middle lane. Restore the original pattern before running the test.

## Test a loss and a win

Append this test to the same `src/main.rs`. Run `cargo test` from `my-game`. A fixed clock gives each update 20 milliseconds of game time. The first round leaves the basket still and catches only two suns. The second steers toward every target, catches all eight and asks the app to quit.

```rust,ignore
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use vibe_engine::core::{Clock, WindowReport};

    fn press(app: &mut App, key: KeyCode) {
        for pressed in [true, false] {
            app.world_mut()
                .send_event(WindowReport::Key { key, pressed });
            app.update();
        }
    }

    #[test]
    fn play_full_game() {
        let mut app = game().into_app();
        app.insert_resource(Clock::with_frames_of(Duration::from_millis(20)));
        app.update();
        press(&mut app, KeyCode::Space);
        for _ in 0..600 {
            app.update();
        }
        assert_eq!(app.world().resource::<Round>().caught, 2);
        press(&mut app, KeyCode::Space);
        for _ in 0..600 {
            let s = app.world().resource::<Round>();
            if !s.playing {
                break;
            }
            match s.target().cmp(&s.lane) {
                std::cmp::Ordering::Less => press(&mut app, KeyCode::ArrowLeft),
                std::cmp::Ordering::Greater => press(&mut app, KeyCode::ArrowRight),
                std::cmp::Ordering::Equal => app.update(),
            }
        }
        assert_eq!(app.world().resource::<Round>().caught, 8);
        press(&mut app, KeyCode::Escape);
        assert!(app.end_asked());
    }
}
```

To share the game, [build a release executable](../shipping/package.md#a-game-built-entirely-in-code). To replace the shapes with animated characters, continue with [A Small 2D Game](a-small-2d-game.md).
