//! Window handle resource for accessing the window from systems.

use bevy_ecs::prelude::Resource;
use std::sync::Arc;
use winit::window::Window;

/// Resource providing access to the window.
///
/// This is inserted after the window is created and can be used
/// by systems that need window access (e.g., for rendering).
#[derive(Resource, Clone)]
pub struct WindowHandle {
    window: Arc<Window>,
}

impl WindowHandle {
    /// Creates a new `WindowHandle` from a Window.
    #[must_use]
    pub fn new(window: Window) -> Self {
        Self {
            window: Arc::new(window),
        }
    }

    /// Creates a new `WindowHandle` from an Arc<Window>.
    #[must_use]
    pub fn new_from_arc(window: Arc<Window>) -> Self {
        Self { window }
    }

    /// Gets a reference to the underlying window.
    #[must_use]
    pub fn window(&self) -> &Window {
        &self.window
    }

    /// Gets the Arc to the window (useful for creating surfaces).
    #[must_use]
    pub fn window_arc(&self) -> Arc<Window> {
        Arc::clone(&self.window)
    }

    /// Gets the current window size.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        let size = self.window.inner_size();
        (size.width, size.height)
    }

    /// Requests a redraw of the window.
    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    /// Gets the window's scale factor for `HiDPI` displays.
    #[must_use]
    pub fn scale_factor(&self) -> f64 {
        self.window.scale_factor()
    }
}
