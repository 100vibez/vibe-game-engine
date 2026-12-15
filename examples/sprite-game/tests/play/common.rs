//! What every test of the game needs: the loaded game, recorded keys and what it shows.

use std::time::Duration;

use sprite_game::game;
use sprite_game::hero::Hero;
use sprite_game::mode::Mode;
use sprite_game::sound::{Effect, Music, MusicPlaying, Playing};
use sprite_game::stars::Star;
use vibe_engine::audio::AudioOutputKind;
use vibe_engine::core::{Clock, WindowReport};
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;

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

/// The game in a mode once its files are loaded.
fn loaded_in(mode: Mode) -> App {
    let mut app = game_in(mode);
    for _ in 0..5000 {
        app.update();
        if app.world().resource::<AssetQueue>().is_idle()
            && app.world().resource::<Time>().frame_count() > 2
        {
            // The sheets are there, and this frame shows their first pictures.
            app.update();
            return app;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the files of the game did not finish loading");
}

/// The game on its title screen, once its files are loaded.
pub fn on_title() -> App {
    loaded_in(Mode::Title)
}

/// The game as it is after its files are loaded, in the meadow: it starts there, without the
/// title screen. The character stands at the start.
pub fn loaded() -> App {
    loaded_in(Mode::Playing)
}

/// Holds keys down for this many frames of 1/60 s.
pub fn hold(app: &mut App, keys: &[&str], frames: u64) {
    hold_in_frames_of(app, 16_666_667, keys, frames);
}

/// Holds keys down for this many frames, each `nanos` long.
pub fn hold_in_frames_of(app: &mut App, nanos: u64, keys: &[&str], frames: u64) {
    let keys: Vec<String> = keys
        .iter()
        .map(|key| format!(r#"{{"key":{{"key":"{key}","pressed":true}}}}"#))
        .collect();
    let recording = format!(
        r#"{{"step_nanos": {nanos}, "frame_count": {frames},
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

/// The character: its place, its sprite and what it plays.
pub fn hero(app: &mut App) -> (Vec2, Sprite, SpriteAnimation) {
    let world = app.world_mut();
    let mut heroes = world.query_filtered::<(&Transform, &Sprite, &SpriteAnimation), With<Hero>>();
    let hero = heroes.iter(world).next();
    let (place, sprite, animation) = hero.expect("the scene has the character");
    (place.position.truncate(), sprite.clone(), animation.clone())
}

pub fn put_hero(app: &mut App, place: Vec2) {
    let world = app.world_mut();
    let mut heroes = world.query_filtered::<&mut Transform, With<Hero>>();
    for mut hero in heroes.iter_mut(world) {
        hero.position = place.extend(0.0);
    }
}

/// The middle of the view.
pub fn camera(app: &mut App) -> Vec2 {
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&Transform, With<Camera>>();
    let camera = cameras.iter(world).next();
    camera.expect("the scene has a camera").position.truncate()
}

pub fn stars_left(app: &mut App) -> usize {
    let world = app.world_mut();
    world
        .query_filtered::<Entity, With<Star>>()
        .iter(world)
        .count()
}

/// The text of the entity with this name, when it is shown.
pub fn text(app: &mut App, name: &str) -> Option<String> {
    let world = app.world_mut();
    let mut texts = world.query::<(&Name, &TextOnScreen)>();
    let found = texts.iter(world).find(|(of, _)| of.as_str() == name);
    let (_, text) = found.expect("the scene has the text");
    text.visible.then(|| text.text.clone())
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

/// The music that plays, with its volume and group.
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
