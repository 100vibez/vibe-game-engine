//! What every test of the game needs: the loaded game, recorded keys and what it shows.

use std::time::Duration;

use platformer::game;
use platformer::mode::Mode;
use platformer::player::Player;
use platformer::sound::{Effect, Music, MusicPlaying, Playing};
use vibe_engine::audio::AudioOutputKind;
use vibe_engine::core::{Clock, WindowReport};
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;
use vibe_physics_2d as physics;

/// The window of the tests.
pub const SCREEN: ScreenSize = ScreenSize {
    width: 1280,
    height: 720,
};

/// The game in a mode, with a window of [`SCREEN`] and no sound output. Its clock stands
/// still until a recording plays.
fn game_in(mode: Mode) -> App {
    let silent = AudioSettings {
        output: AudioOutputKind::Off,
        ..AudioSettings::default()
    };
    let mut app = game()
        .resource(Clock::with_frames_of(Duration::ZERO))
        .resource(SCREEN)
        .resource(silent)
        .resource(mode)
        .into_app();
    app.check_order(true);
    app
}

/// The game on its title screen, once the files of the level are loaded.
pub fn on_title() -> App {
    let mut app = game_in(Mode::Title);
    for _ in 0..5000 {
        app.update();
        if app.world().resource::<AssetQueue>().is_idle()
            && app.world().resource::<Time>().frame_count() > 2
        {
            app.update();
            return app;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the files of the game did not finish loading");
}

/// The game as it is after its files are loaded and the character is in the level: it
/// starts in the level, without the title screen. The character is still at the start.
pub fn loaded() -> App {
    let mut app = game_in(Mode::Playing);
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

/// Sends what the window reported, and runs a frame.
pub fn report(app: &mut App, reports: &[WindowReport]) {
    for report in reports {
        app.world_mut().send_event(*report);
    }
    app.update();
}

/// Presses a key and lets it go, in two frames.
pub fn tap(app: &mut App, key: KeyCode) {
    report(app, &[WindowReport::Key { key, pressed: true }]);
    report(
        app,
        &[WindowReport::Key {
            key,
            pressed: false,
        }],
    );
}

/// What the game does.
pub fn mode(app: &App) -> Mode {
    *app.world().resource::<Mode>()
}

/// The effects whose sources are in the world, oldest first.
pub fn effects(app: &mut App) -> Vec<Effect> {
    let world = app.world_mut();
    let mut found = world.query::<(Entity, &Playing, &AudioSource)>();
    let mut found: Vec<(Entity, Effect, String)> = found
        .iter(world)
        .map(|(entity, playing, source)| (entity, playing.effect, source.sound.clone()))
        .collect();
    found.sort_by_key(|(entity, ..)| *entity);
    for (_, effect, file) in &found {
        assert_eq!(effect.file(), file);
    }
    found.into_iter().map(|(_, effect, _)| effect).collect()
}

/// The music that plays, with its volume.
pub fn music(app: &mut App) -> Vec<(Music, f32, AudioGroup)> {
    let world = app.world_mut();
    let mut found = world.query::<(&MusicPlaying, &AudioSource)>();
    found
        .iter(world)
        .map(|(piece, source)| {
            assert_eq!(source.sound, piece.0.file());
            assert!(source.looped && source.streamed && !source.spatial);
            (piece.0, source.volume, source.group)
        })
        .collect()
}

/// Despawns the sources of the effects, so that a test hears only what comes after.
pub fn forget_effects(app: &mut App) {
    let world = app.world_mut();
    let found: Vec<Entity> = world
        .query_filtered::<Entity, With<Playing>>()
        .iter(world)
        .collect();
    for entity in found {
        world.despawn(entity);
    }
}
