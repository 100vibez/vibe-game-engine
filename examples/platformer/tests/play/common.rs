//! What every test of the game needs: the loaded game, recorded keys and what it shows.

use std::time::Duration;

use platformer::game;
use platformer::player::Player;
use vibe_engine::core::Clock;
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;
use vibe_physics_2d as physics;

/// The game as it is after its files are loaded and the character is in the level, with a
/// window of 1280 by 720 pixels. Its clock stands still until a recording plays, so the
/// character is still at the start.
pub fn loaded() -> App {
    let mut app = game()
        .resource(Clock::with_frames_of(Duration::ZERO))
        .resource(ScreenSize {
            width: 1280,
            height: 720,
        })
        .into_app();
    app.check_order(true);
    for _ in 0..5000 {
        app.update();
        let idle = app.world().resource::<AssetQueue>().is_idle();
        if idle && player(&mut app).is_some() {
            // The sheets are there, and this frame shows their first pictures.
            app.update();
            return app;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the files of the game did not finish loading");
}

/// Holds keys down for this many frames of 1/60 s.
pub fn hold(app: &mut App, keys: &[&str], frames: u64) {
    let keys: Vec<String> = keys
        .iter()
        .map(|key| format!(r#"{{"key":{{"key":"{key}","pressed":true}}}}"#))
        .collect();
    let recording = format!(
        r#"{{"step_nanos": 16666667, "frame_count": {frames},
            "frames": [{{"frame": 0, "input": [{}]}}]}}"#,
        keys.join(",")
    );
    let recording = InputRecording::from_json(&recording).expect("a recording");
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play(recording);
    while !app.world().resource::<InputPlayer>().has_ended() {
        app.update();
    }
}

/// What the test sees of the character.
#[derive(Debug, Clone)]
pub struct Seen {
    /// The middle of its body.
    pub place: Vec2,
    /// Whether the controller found it on the ground in the last step.
    pub stands: bool,
    pub sprite: Sprite,
    pub list: String,
}

impl Seen {
    /// The height of the lower edge of the body.
    pub fn feet(&self) -> f32 {
        self.place.y - platformer::player::HALF_SIZE.y
    }
}

/// The character, once it is in the level.
pub fn player(app: &mut App) -> Option<Seen> {
    let world = app.world_mut();
    let mut players = world.query_filtered::<(
        &Transform,
        &physics::CharacterState,
        &Sprite,
        &SpriteAnimation,
    ), With<Player>>();
    let (place, state, sprite, animation) = players.iter(world).next()?;
    Some(Seen {
        place: place.position.truncate(),
        stands: state.grounded,
        sprite: sprite.clone(),
        list: animation.list.clone(),
    })
}

/// The character, which the test expects to be there.
pub fn seen(app: &mut App) -> Seen {
    player(app).expect("the character is in the level")
}

/// Puts the character somewhere, at rest.
pub fn put_player(app: &mut App, place: Vec2) {
    let world = app.world_mut();
    let mut players = world.query_filtered::<(
        &mut Transform,
        &mut physics::CharacterMotion,
        &mut physics::CharacterState,
    ), With<Player>>();
    for (mut transform, mut motion, mut state) in players.iter_mut(world) {
        transform.position = place.extend(0.0);
        *motion = physics::CharacterMotion::default();
        state.vertical_speed = 0.0;
    }
}

/// The middle of the view.
pub fn camera(app: &mut App) -> Vec2 {
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&Transform, With<Camera>>();
    let camera = cameras.iter(world).next();
    camera.expect("the game has a camera").position.truncate()
}
