//! Convenience types for quick game setup.
//!
//! This module provides helper types that bundle common functionality
//! to reduce boilerplate when starting a new game.

use vibe_audio::AudioPlugin;
use vibe_core::{App, CorePlugin, Plugin};
use vibe_physics::PhysicsPlugin;

/// A bundle of default plugins for most games.
///
/// This includes:
/// - [`CorePlugin`] - Core engine functionality (transforms, game loop)
/// - [`InputPlugin`](vibe_input::InputPlugin) - The input resources and the systems that write them
/// - `AssetPlugin` - The table of asset names and the systems that derive the handles
/// - [`PhysicsPlugin`] - Physics simulation
/// - [`CameraViewPlugin`](crate::render::CameraViewPlugin) - How the camera showed the world in
///   the last picture, to find what is under the mouse
/// - [`UiPlugin`](crate::ui::UiPlugin) - Menus that take the input of the keyboard and the mouse
/// - [`AudioPlugin`] - Sounds and music; the sound device is opened when the first
///   `AudioSource` appears
/// - [`ImpactSoundsPlugin`](crate::ImpactSoundsPlugin) - Things that collide are heard, each
///   by its `Surface`
/// - [`FootstepsPlugin`](crate::FootstepsPlugin) - Characters with `Footsteps` are heard
///   walking on the `Surface` of their ground
///
/// Drawing needs no plugin: `Game` adds the system that draws the frame with
/// `setup_renderer`.
///
/// # Example
///
/// ```rust,no_run
/// use vibe_engine::prelude::*;
///
/// fn main() {
///     let mut app = App::new();
///     app.add_plugin(DefaultPlugins);
///     app.run();
/// }
/// ```
///
/// `App::run` takes the app by value and `add_plugin` returns a reference, so the calls
/// cannot be chained into one expression. [`Game`](crate::Game) adds these plugins itself.
pub struct DefaultPlugins;

impl Plugin for DefaultPlugins {
    fn build(&self, app: &mut App) {
        app.add_plugin(CorePlugin);
        app.add_plugin(vibe_input::InputPlugin);
        app.add_plugin(crate::asset_handles::AssetPlugin);
        app.add_plugin(PhysicsPlugin);
        app.add_plugin(crate::TerrainPlugin);
        app.add_plugin(crate::render::CameraViewPlugin);
        app.add_plugin(crate::ui::UiPlugin);
        app.add_plugin(AudioPlugin);
        app.add_plugin(crate::ImpactSoundsPlugin);
        app.add_plugin(crate::FootstepsPlugin);
    }

    fn name(&self) -> &'static str {
        "DefaultPlugins"
    }
}

/// Creates a new app with default plugins already added.
///
/// This is equivalent to:
/// ```rust,ignore
/// let mut app = App::new();
/// app.add_plugin(DefaultPlugins);
/// ```
///
/// The module is private, so this function cannot be called from outside the crate.
#[allow(dead_code)]
pub fn create_app() -> App {
    let mut app = App::new();
    app.add_plugin(DefaultPlugins);
    app
}

/// Plugin bundle that includes only core functionality without rendering.
///
/// Useful for headless servers or tests.
#[allow(dead_code)] // Public API for headless/test configurations
pub struct MinimalPlugins;

impl Plugin for MinimalPlugins {
    fn build(&self, app: &mut App) {
        app.add_plugin(CorePlugin);
    }

    fn name(&self) -> &'static str {
        "MinimalPlugins"
    }
}
