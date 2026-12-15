//! Window configuration and management.
//!
//! Provides the `WindowConfig` resource for configuring application windows.

use winit::window::{Theme, Window, WindowAttributes};

/// The colours of the frame that the system draws around the window: its title bar and its
/// borders (REQ-CORE-018). The picture of the game inside is not changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowTheme {
    /// As the system is set: light in the light mode, dark in the dark mode.
    #[default]
    System,
    /// Light, whatever the system is set to.
    Light,
    /// Dark, whatever the system is set to: for a game whose picture is dark.
    Dark,
}

impl WindowTheme {
    /// The theme that the window library is asked for; `None` follows the system.
    fn of_window(self) -> Option<Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(Theme::Light),
            Self::Dark => Some(Theme::Dark),
        }
    }
}

/// Configuration for the application window.
///
/// This resource can be inserted into the app before running to customize
/// the window properties. If not provided, sensible defaults are used.
///
/// # Example
///
/// ```
/// use vibe_core::{App, WindowConfig, WindowTheme};
///
/// let mut app = App::new();
/// app.insert_resource(WindowConfig {
///     title: "My Game".to_string(),
///     width: 1920,
///     height: 1080,
///     resizable: true,
///     vsync: true,
///     theme: WindowTheme::Dark,
/// });
/// ```
#[derive(Clone, Debug)]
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
    /// The colours of the title bar and the borders that the system draws. The system's
    /// own by default.
    pub theme: WindowTheme,
}
crate::resource!(WindowConfig);

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Vibe Engine".to_string(),
            width: 1280,
            height: 720,
            resizable: true,
            vsync: true,
            theme: WindowTheme::System,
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

    /// Sets the colours of the title bar and the borders of the window.
    #[must_use]
    pub fn with_theme(mut self, theme: WindowTheme) -> Self {
        self.theme = theme;
        self
    }

    /// What the window library is asked for when it opens the window.
    pub(crate) fn attributes(&self) -> WindowAttributes {
        Window::default_attributes()
            .with_title(self.title.clone())
            .with_inner_size(winit::dpi::LogicalSize::new(self.width, self.height))
            .with_resizable(self.resizable)
            .with_theme(self.theme.of_window())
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
        assert_eq!(config.theme, WindowTheme::System);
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

    #[test]
    fn req_core_018_the_window_is_asked_for_the_theme_of_the_config() {
        let config = WindowConfig::new("Dark", 800, 600).with_resizable(false);
        let attributes = config.attributes();
        assert_eq!(attributes.preferred_theme, None, "the system's by default");
        assert_eq!(attributes.title, "Dark");
        assert!(!attributes.resizable);
        let size = winit::dpi::Size::Logical(winit::dpi::LogicalSize::new(800.0, 600.0));
        assert_eq!(attributes.inner_size, Some(size));

        let themes = [
            (WindowTheme::System, None),
            (WindowTheme::Light, Some(Theme::Light)),
            (WindowTheme::Dark, Some(Theme::Dark)),
        ];
        for (theme, asked) in themes {
            let attributes = config.clone().with_theme(theme).attributes();
            assert_eq!(attributes.preferred_theme, asked, "{theme:?}");
        }
    }
}
