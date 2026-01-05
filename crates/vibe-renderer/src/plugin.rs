//! Render plugin for integrating the renderer with the Vibe engine.

use vibe_core::Plugin;

use crate::systems::camera_update_system;

/// Plugin that adds rendering capabilities to the engine.
///
/// This plugin adds:
/// - Camera update system
/// - (Future: render system, resource management)
///
/// # Example
///
/// ```no_run
/// use vibe_core::App;
/// use vibe_renderer::RenderPlugin;
///
/// let mut app = App::new();
/// app.add_plugin(RenderPlugin);
/// ```
pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut vibe_core::App) {
        // Add the camera update system
        app.add_system(camera_update_system);

        log::info!("RenderPlugin initialized");
    }

    fn name(&self) -> &'static str {
        "RenderPlugin"
    }
}
