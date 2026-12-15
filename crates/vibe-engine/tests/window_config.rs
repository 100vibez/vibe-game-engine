//! Tests of the `WindowConfig` that `Game::into_app` gives its app (REQ-RND-034,
//! REQ-CORE-018).
//!
//! The games are put together with `Game::into_app`, which opens no window.

use vibe_engine::core::{WindowConfig, WindowTheme};
use vibe_engine::Game;

/// The window configuration in the app of `game`.
fn window_config(game: Game) -> WindowConfig {
    game.into_app()
        .world()
        .get_resource::<WindowConfig>()
        .cloned()
        .expect("into_app inserts a WindowConfig")
}

#[test]
fn req_rnd_034_a_game_can_turn_vsync_off() {
    let config = window_config(
        Game::new().resource(WindowConfig::new("No vsync", 800, 600).with_vsync(false)),
    );
    assert!(!config.vsync);
    assert_eq!(config.title, "No vsync");
    assert_eq!((config.width, config.height), (800, 600));
}

#[test]
fn req_rnd_034_a_game_without_a_window_config_waits_for_vsync() {
    let config = window_config(Game::new().title("Builder").window_size(640, 480));
    assert!(config.vsync);
    assert_eq!(config.title, "Builder");
    assert_eq!((config.width, config.height), (640, 480));
}

#[test]
fn req_core_018_a_game_chooses_the_theme_of_its_window() {
    assert_eq!(window_config(Game::new()).theme, WindowTheme::System);
    let dark = window_config(Game::new().title("Dark").window_theme(WindowTheme::Dark));
    assert_eq!(dark.theme, WindowTheme::Dark);
    assert_eq!(dark.title, "Dark");
    let light = Game::new().window_theme(WindowTheme::Light);
    assert_eq!(window_config(light).theme, WindowTheme::Light);
}
