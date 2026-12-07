//! The loop of the window: it hands over what the window reported and runs the frames
//! (REQ-CORE-013). It changes nothing else in the world.

use crate::ecs::{Commands, EventReader, Events};
use crate::WindowReport;
use crate::{App, KeyCode, MouseButton, PendingResize, TouchPhase, WindowConfig, WindowHandle};
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::PhysicalKey,
    window::{Window, WindowId},
};

/// Opens the window and runs the app until the window is closed.
pub(crate) fn run(app: App) {
    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app_runner = AppRunner {
        app,
        window: None,
        window_initialized: false,
    };

    event_loop
        .run_app(&mut app_runner)
        .expect("Failed to run event loop");
}

/// What a window event is as a report for the world, if it is one.
fn report_of(event: &WindowEvent) -> Option<WindowReport> {
    let report = match event {
        WindowEvent::Resized(size) => WindowReport::Resized {
            width: size.width,
            height: size.height,
        },
        WindowEvent::Focused(focused) => WindowReport::Focused(*focused),
        WindowEvent::KeyboardInput { event, .. } => {
            let PhysicalKey::Code(code) = event.physical_key else {
                return None;
            };
            WindowReport::Key {
                key: KeyCode::from(code),
                pressed: event.state == ElementState::Pressed,
            }
        }
        WindowEvent::CursorMoved { position, .. } => WindowReport::PointerMoved {
            x: position.x as f32,
            y: position.y as f32,
        },
        WindowEvent::MouseInput { state, button, .. } => WindowReport::MouseButton {
            button: MouseButton::from(*button),
            pressed: *state == ElementState::Pressed,
        },
        WindowEvent::MouseWheel { delta, .. } => {
            let (x, y) = match delta {
                MouseScrollDelta::LineDelta(x, y) => (*x, *y),
                MouseScrollDelta::PixelDelta(position) => (position.x as f32, position.y as f32),
            };
            WindowReport::Scrolled { x, y }
        }
        WindowEvent::Touch(touch) => WindowReport::Touch {
            id: touch.id,
            x: touch.location.x as f32,
            y: touch.location.y as f32,
            phase: TouchPhase::from(touch.phase),
        },
        _ => return None,
    };
    Some(report)
}

/// The system of the phase `Input` that tells the renderer about a new size of the window.
pub(crate) fn note_resize(mut reports: EventReader<WindowReport>, mut commands: Commands) {
    for report in reports.read() {
        if let WindowReport::Resized { width, height } = *report {
            log::debug!("Window resized to {width}x{height}");
            commands.insert_resource(PendingResize(width, height));
        }
    }
}

/// Internal struct that implements winit's `ApplicationHandler`.
struct AppRunner {
    app: App,
    window: Option<Arc<Window>>,
    window_initialized: bool,
}

impl ApplicationHandler for AppRunner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            // Get window config from resources
            let config = self
                .app
                .world()
                .get_resource::<WindowConfig>()
                .cloned()
                .unwrap_or_default();

            // Create window attributes
            let window_attributes = Window::default_attributes()
                .with_title(config.title.clone())
                .with_inner_size(winit::dpi::LogicalSize::new(config.width, config.height))
                .with_resizable(config.resizable);

            // Create the window
            let window = event_loop
                .create_window(window_attributes)
                .expect("Failed to create window");

            let window = Arc::new(window);
            self.window = Some(Arc::clone(&window));

            // Store window handle as resource
            self.app
                .world_mut()
                .insert_resource(WindowHandle::new_from_arc(Arc::clone(&window)));
            self.window_initialized = true;

            let width = config.width;
            let height = config.height;
            log::info!("Window created: {width}x{height}");
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                log::info!("Close requested, exiting application");
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                // One frame: every phase, from the clock to the picture.
                self.app.update();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            event => {
                if let Some(report) = report_of(&event) {
                    self.app
                        .world_mut()
                        .resource_mut::<Events<WindowReport>>()
                        .send(report);
                }
            }
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // Request a redraw to keep the loop running
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
