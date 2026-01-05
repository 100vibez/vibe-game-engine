//! Window lifecycle and application handler.
//!
//! This module contains the `ApplicationHandler` implementation for the editor,
//! handling window creation, resize, close, and the main event dispatch.

use std::sync::Arc;

use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::WindowEvent,
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
};

use super::EditorApp;

impl EditorApp {
    /// Handles window resize.
    pub(crate) fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width == 0 || new_size.height == 0 {
            return;
        }

        if let Some(render_state) = &mut self.render_state {
            render_state.config.width = new_size.width;
            render_state.config.height = new_size.height;
            render_state
                .surface
                .configure(&render_state.device, &render_state.config);

            // Recreate depth texture
            let (depth_texture, depth_view) = super::RenderState::create_depth_texture(
                &render_state.device,
                new_size.width,
                new_size.height,
            );
            render_state.depth_texture = depth_texture;
            render_state.depth_view = depth_view;

            // Resize viewport
            if let Some(viewport) = &mut self.viewport {
                viewport.resize(&render_state.device, new_size.width, new_size.height);
            }
        }
    }
}

impl ApplicationHandler for EditorApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        // Create window with saved size from preferences (or defaults)
        let window_attrs = Window::default_attributes()
            .with_title("Vibe Editor")
            .with_inner_size(LogicalSize::new(
                f64::from(self.preferences.window_width),
                f64::from(self.preferences.window_height),
            ));

        let window = Arc::new(
            event_loop
                .create_window(window_attrs)
                .expect("Failed to create window"),
        );
        self.window = Some(window.clone());

        // Get scale factor for HiDPI support
        self.scale_factor = window.scale_factor();
        log::info!("Window scale factor: {}", self.scale_factor);

        // Initialize render state
        self.init_render_state(window);

        log::info!("Editor window created");
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                log::info!("Close requested, saving preferences...");
                self.save_preferences();
                event_loop.exit();
            }

            WindowEvent::Resized(size) => {
                self.resize(size);
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                log::info!(
                    "Scale factor changed: {} -> {}",
                    self.scale_factor,
                    scale_factor
                );
                self.scale_factor = scale_factor;

                // Get new physical size from the window
                if let Some(window) = &self.window {
                    let new_size = window.inner_size();
                    self.resize(new_size);
                }
            }

            WindowEvent::RedrawRequested => {
                self.render();

                // Check if exit was requested (e.g., from menu)
                if self.exit_requested {
                    event_loop.exit();
                    return;
                }

                // Request another frame
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }

            WindowEvent::CursorMoved { position, .. } => {
                self.handle_cursor_moved(position);
            }

            WindowEvent::MouseInput { state, button, .. } => {
                self.handle_mouse_input(state, button);
            }

            WindowEvent::MouseWheel { delta, .. } => {
                self.handle_mouse_wheel(delta);
            }

            WindowEvent::ModifiersChanged(modifiers) => {
                self.keyboard_modifiers = modifiers;
            }

            WindowEvent::KeyboardInput { event, .. } => {
                self.handle_keyboard_input(&event);
            }

            _ => {}
        }
    }
}
