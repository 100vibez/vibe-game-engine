//! Window configuration and management.
//!
//! Provides the `WindowConfig` resource for configuring application windows.

use bevy_ecs::system::Resource;

/// Configuration for the application window.
///
/// This resource can be inserted into the app before running to customize
/// the window properties. If not provided, sensible defaults are used.
///
/// # Example
///
/// ```
/// use vibe_core::{App, WindowConfig};
///
/// let mut app = App::new();
/// app.insert_resource(WindowConfig {
///     title: "My Game".to_string(),
///     width: 1920,
///     height: 1080,
///     resizable: true,
///     vsync: true,
/// });
/// ```
#[derive(Resource, Clone, Debug)]
pub struct WindowConfig {
    /// The window title displayed in the title bar.
    pub title: String,
    /// The initial width of the window in pixels.
    pub width: u32,
    /// The initial height of the window in pixels.
    pub height: u32,
    /// Whether the window can be resized by the user.
    pub resizable: bool,
    /// Whether to enable vertical sync (limits frame rate to display refresh rate).
    pub vsync: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Vibe Engine".to_string(),
            width: 1280,
            height: 720,
            resizable: true,
            vsync: true,
        }
    }
}

impl WindowConfig {
    /// Creates a new window configuration with the given title and dimensions.
    ///
    /// Uses default values for resizable (true) and vsync (true).
    pub fn new(title: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            title: title.into(),
            width,
            height,
            ..Default::default()
        }
    }

    /// Sets the window title.
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the window dimensions.
    #[must_use]
    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Sets whether the window is resizable.
    #[must_use]
    pub fn with_resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Sets whether vsync is enabled.
    #[must_use]
    pub fn with_vsync(mut self, vsync: bool) -> Self {
        self.vsync = vsync;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_config_default() {
        let config = WindowConfig::default();
        assert_eq!(config.title, "Vibe Engine");
        assert_eq!(config.width, 1280);
        assert_eq!(config.height, 720);
        assert!(config.resizable);
        assert!(config.vsync);
    }

    #[test]
    fn test_window_config_new() {
        let config = WindowConfig::new("Test Game", 1920, 1080);
        assert_eq!(config.title, "Test Game");
        assert_eq!(config.width, 1920);
        assert_eq!(config.height, 1080);
    }

    #[test]
    fn test_window_config_builder() {
        let config = WindowConfig::default()
            .with_title("Custom Title")
            .with_size(800, 600)
            .with_resizable(false)
            .with_vsync(false);

        assert_eq!(config.title, "Custom Title");
        assert_eq!(config.width, 800);
        assert_eq!(config.height, 600);
        assert!(!config.resizable);
        assert!(!config.vsync);
    }
}
