//! Game From Scene - Demonstrates the scene-driven Game API.
//!
//! This example shows the simplest way to create a game using the Vibe engine.
//! All content is defined in a scene file (created by the editor), and the
//! game just loads and runs it.
//!
//! # Scene-Driven Development
//!
//! With scene-driven development, game designers can create levels, place
//! objects, and configure behaviors in the editor. Programmers only need
//! to write custom behavior plugins.
//!
//! # Deployment Options
//!
//! 1. **Runtime Loading**: Load scene files at runtime (development)
//!    ```rust,ignore
//!    Game::new().scene("assets/main.scene.json").run();
//!    ```
//!
//! 2. **Embedded Scenes**: Compile scene JSON into the binary (release)
//!    ```rust,ignore
//!    Game::new().scene_embedded(include_str!("../assets/main.scene.json")).run();
//!    ```

use vibe_engine::prelude::*;
use vibe_engine::renderer::{LampShadows, QualityTier, SunShadows};

fn main() {
    env_logger::init();
    log::info!("Game From Scene Example - Scene-Driven Development");

    // The sun in the scene casts shadows, so the renderer has to draw them.
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        ..Default::default()
    };

    // Option 1: Load scene from file (development workflow)
    // The scene file is read once, when the game starts. A change to the file shows at the
    // next start; nothing reloads it while the game runs.
    Game::new()
        .title("Game From Scene Demo")
        .window_size(1280, 720)
        .scene("examples/game-from-scene/assets/main.scene.json")
        .render_pipeline_config(config)
        .run();

    // Option 2: Embedded scene (release builds)
    // Uncomment below to embed the scene JSON directly into the binary.
    // This eliminates file I/O and makes deployment simpler.
    //
    // Game::new()
    //     .title("Game From Scene Demo")
    //     .scene_embedded(include_str!("../assets/main.scene.json"))
    //     .run();
}
