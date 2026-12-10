//! Render plugin for integrating the renderer with the Vibe engine.

use vibe_core::Plugin;

/// Plugin that marks an app as one that renders.
///
/// It adds no system: the frame is drawn by the system that `setup_renderer` of
/// `vibe-engine` adds, which also chooses the camera.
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
    fn build(&self, _app: &mut vibe_core::App) {
        log::info!("RenderPlugin initialized");
    }

    fn name(&self) -> &'static str {
        "RenderPlugin"
    }
}
