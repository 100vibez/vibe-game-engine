//! The loop of the window: it hands over what the window reported and runs the frames
//! (REQ-CORE-013). It changes nothing else in the world.

use crate::ecs::{Commands, EventReader};
use crate::WindowReport;
use crate::{App, KeyCode, MouseButton, PendingResize, TouchPhase, WindowConfig, WindowHandle};
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, ElementState, MouseScrollDelta, WindowEvent},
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
            return key_report(event.physical_key, event.state);
        }
        WindowEvent::CursorMoved { position, .. } => WindowReport::PointerMoved {
            x: position.x as f32,
            y: position.y as f32,
        },
        WindowEvent::CursorEntered { .. } => WindowReport::PointerEntered,
        WindowEvent::CursorLeft { .. } => WindowReport::PointerLeft,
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

/// What an event of a device is as a report for the world, if it is one.
fn device_report_of(event: &DeviceEvent) -> Option<WindowReport> {
    let DeviceEvent::MouseMotion { delta: (x, y) } = event else {
        return None;
    };
    Some(WindowReport::RawMotion {
        x: *x as f32,
        y: *y as f32,
    })
}

/// The report of a key that went down or up, if the engine has a mapping for the key.
fn key_report(key: PhysicalKey, state: ElementState) -> Option<WindowReport> {
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    Some(WindowReport::Key {
        key: KeyCode::from_window(code)?,
        pressed: state == ElementState::Pressed,
    })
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
                    self.app.world_mut().send_event(report);
                }
            }
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let Some(report) = device_report_of(&event) {
            self.app.world_mut().send_event(report);
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // Request a redraw to keep the loop running
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode as WindowKey;

    /// REQ-INPUT-001, criterion 2: no report, so nothing changes the state of a key.
    #[test]
    fn req_input_001_a_key_without_a_mapping_is_not_reported() {
        for key in [WindowKey::Home, WindowKey::Numpad0, WindowKey::CapsLock] {
            for state in [ElementState::Pressed, ElementState::Released] {
                assert_eq!(key_report(PhysicalKey::Code(key), state), None, "{key:?}");
            }
        }
    }

    #[test]
    fn req_input_001_a_key_with_a_mapping_is_reported() {
        assert_eq!(
            key_report(PhysicalKey::Code(WindowKey::Escape), ElementState::Pressed),
            Some(WindowReport::Key {
                key: KeyCode::Escape,
                pressed: true
            })
        );
    }

    #[test]
    fn req_input_002_the_cursor_that_enters_or_leaves_is_reported() {
        let device_id = DeviceId::dummy();
        assert_eq!(
            report_of(&WindowEvent::CursorEntered { device_id }),
            Some(WindowReport::PointerEntered)
        );
        assert_eq!(
            report_of(&WindowEvent::CursorLeft { device_id }),
            Some(WindowReport::PointerLeft)
        );
    }

    #[test]
    fn req_input_003_the_motion_of_the_device_is_reported() {
        assert_eq!(
            device_report_of(&DeviceEvent::MouseMotion { delta: (1.5, -2.0) }),
            Some(WindowReport::RawMotion { x: 1.5, y: -2.0 })
        );
        // The wheel comes from the window already.
        let delta = MouseScrollDelta::LineDelta(0.0, 1.0);
        assert_eq!(device_report_of(&DeviceEvent::MouseWheel { delta }), None);
    }
}
