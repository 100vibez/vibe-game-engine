//! The loop of the window: it hands over what the window reported and runs the frames
//! (REQ-CORE-013), until the window is closed or a system asks to end (REQ-CORE-024). It
//! changes nothing else in the world.

use crate::ecs::{Commands, EventReader};
use crate::input_gate::{InputGate, InputPoll};
use crate::WindowReport;
use crate::{
    App, KeyCode, MouseButton, PendingResize, ScrollUnit, TouchPhase, WindowConfig, WindowHandle,
};
use std::collections::HashSet;
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, ElementState, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::PhysicalKey,
    window::{Window, WindowId},
};

/// Opens the window and runs the app until the window is closed or a system asks to end.
/// On return the app is dropped: the window closes, and so does every resource of the world.
pub(crate) fn run(app: App) {
    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app_runner = AppRunner {
        app,
        window: None,
        window_initialized: false,
        keys: KeyReports::default(),
        gate: InputGate::default(),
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
        WindowEvent::MouseWheel { delta, phase, .. } => {
            let (x, y, unit) = match delta {
                MouseScrollDelta::LineDelta(x, y) => (*x, *y, ScrollUnit::Lines),
                MouseScrollDelta::PixelDelta(position) => {
                    let (x, y) = (position.x as f32, position.y as f32);
                    (x, y, ScrollUnit::Pixels)
                }
            };
            let phase = TouchPhase::from(*phase);
            WindowReport::Scrolled { x, y, unit, phase }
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

/// What the window says about a key.
#[derive(Clone, Copy)]
struct KeyChange {
    key: PhysicalKey,
    state: ElementState,
    /// The system repeats the press of a key that is held.
    repeat: bool,
    /// The window library made the event itself, because the window got or lost the focus
    /// while the key was down.
    synthetic: bool,
}

/// Turns what the window says about keys into reports. Only a key that goes down or up while
/// the window has the focus is one: a key that was held when the window got the focus is not
/// reported as pressed until it is pressed anew (REQ-INPUT-004).
#[derive(Default)]
struct KeyReports {
    /// The keys that were down when the window got the focus and have not come up since. Not
    /// every system marks their next press as a repeat.
    held_at_focus: HashSet<PhysicalKey>,
}

impl KeyReports {
    /// Forgets the keys that were held. The window is not told when one comes up while it does
    /// not have the focus, and the next press of that key would be lost.
    fn focus_lost(&mut self) {
        self.held_at_focus.clear();
    }

    /// The report of a change, if it is one and the engine has a mapping for the key.
    fn report_of(&mut self, change: KeyChange) -> Option<WindowReport> {
        let PhysicalKey::Code(code) = change.key else {
            return None;
        };
        let pressed = change.state == ElementState::Pressed;
        if !pressed {
            self.held_at_focus.remove(&change.key);
        } else if change.synthetic {
            self.held_at_focus.insert(change.key);
            return None;
        } else if change.repeat || self.held_at_focus.contains(&change.key) {
            return None;
        }
        Some(WindowReport::Key {
            key: KeyCode::from_window(code)?,
            pressed,
        })
    }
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
    keys: KeyReports,
    /// Lets the motion of the mouse and the keys through only while the game may read them.
    gate: InputGate,
}

impl AppRunner {
    /// Hands a report over to the world, when the gate lets it through (REQ-INPUT-018).
    fn admit(&mut self, report: WindowReport) {
        self.gate.admit(self.app.world_mut(), report);
    }

    /// Hands over what the window reported of itself and of its pointer.
    fn reported(&mut self, report: WindowReport) {
        if matches!(report, WindowReport::Focused(_)) {
            // What a gamepad did until now counts by the focus that the window had until now.
            self.poll();
        }
        self.admit(report);
    }

    /// Asks for what the devices did that the window does not know, such as gamepads.
    fn poll(&mut self) {
        let poll = self.app.world().get_resource::<InputPoll>();
        let Some(poll) = poll.map(|poll| poll.0) else {
            return;
        };
        for report in poll(self.app.world_mut()) {
            self.admit(report);
        }
    }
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

            let window_attributes = config.attributes();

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
                // One frame: every phase, from the clock to the picture. None follows the
                // frame in which a system asked to end (REQ-CORE-024).
                if self.app.end_asked() {
                    return;
                }
                self.poll();
                self.app.update();
                if self.app.end_asked() {
                    log::info!("The game asked to end, exiting application");
                    event_loop.exit();
                } else if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                let change = KeyChange {
                    key: event.physical_key,
                    state: event.state,
                    repeat: event.repeat,
                    synthetic: is_synthetic,
                };
                if let Some(report) = self.keys.report_of(change) {
                    self.admit(report);
                }
            }
            event => {
                if matches!(event, WindowEvent::Focused(false)) {
                    self.keys.focus_lost();
                }
                if let Some(report) = report_of(&event) {
                    self.reported(report);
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
            self.admit(report);
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // Request a redraw to keep the loop running, until a system asked to end
        if self.app.end_asked() {
            return;
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod gamepad_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input_gate::hand_over;
    use crate::InputSource;
    use winit::keyboard::{KeyCode as WindowKey, NativeKeyCode};

    /// A key that a person pressed or released.
    fn change(key: WindowKey, state: ElementState) -> KeyChange {
        KeyChange {
            key: PhysicalKey::Code(key),
            state,
            repeat: false,
            synthetic: false,
        }
    }

    fn space(pressed: bool) -> Option<WindowReport> {
        Some(WindowReport::Key {
            key: KeyCode::Space,
            pressed,
        })
    }

    /// REQ-INPUT-001, criterion 2: no report, so nothing changes the state of a key. Every
    /// key code has a key (REQ-INPUT-008); a key that the system does not identify has none.
    /// REQ-INPUT-015, criterion 3: while a recording plays, only the size gets through.
    #[test]
    fn req_input_015_the_window_input_is_held_back_while_a_recording_plays() {
        let mut app = App::new();
        let input = [
            WindowReport::Key {
                key: KeyCode::Space,
                pressed: true,
            },
            WindowReport::PointerMoved { x: 1.0, y: 2.0 },
            WindowReport::PointerEntered,
            WindowReport::PointerLeft,
            WindowReport::RawMotion { x: 3.0, y: 4.0 },
            WindowReport::MouseButton {
                button: MouseButton::Left,
                pressed: true,
            },
            WindowReport::Scrolled {
                x: 0.0,
                y: 1.0,
                unit: crate::ScrollUnit::Lines,
                phase: crate::TouchPhase::Moved,
            },
            WindowReport::Touch {
                id: 1,
                x: 5.0,
                y: 6.0,
                phase: TouchPhase::Started,
            },
            WindowReport::Focused(false),
        ];
        let size = WindowReport::Resized {
            width: 640,
            height: 480,
        };
        let world = app.world_mut();
        for &report in input.iter().chain([&size]) {
            hand_over(world, report);
        }
        assert_eq!(world.event_count::<WindowReport>(), input.len() + 1);

        let mut app = App::new();
        let world = app.world_mut();
        world.insert_resource(InputSource::Recording);
        for &report in input.iter().chain([&size]) {
            hand_over(world, report);
        }
        assert_eq!(world.event_count::<WindowReport>(), 1, "only the size");
    }

    #[test]
    fn req_input_001_a_key_without_a_mapping_is_not_reported() {
        let unknown = [
            NativeKeyCode::Unidentified,
            NativeKeyCode::MacOS(0x7f),
            NativeKeyCode::Windows(0xff),
            NativeKeyCode::Xkb(0x1ff),
        ];
        let states = [ElementState::Pressed, ElementState::Released];
        for (native, state) in unknown.into_iter().flat_map(|n| states.map(|s| (n, s))) {
            let change = KeyChange {
                key: PhysicalKey::Unidentified(native),
                ..change(WindowKey::Space, state)
            };
            assert_eq!(KeyReports::default().report_of(change), None, "{native:?}");
        }
    }

    #[test]
    fn req_input_008_a_key_of_the_number_pad_and_one_of_navigation_are_reported() {
        let cases = [
            (WindowKey::Numpad0, KeyCode::Numpad0, ElementState::Pressed),
            (WindowKey::Numpad0, KeyCode::Numpad0, ElementState::Released),
            (WindowKey::Home, KeyCode::Home, ElementState::Pressed),
            (WindowKey::Home, KeyCode::Home, ElementState::Released),
        ];
        for (window_key, key, state) in cases {
            let pressed = state == ElementState::Pressed;
            let report = KeyReports::default().report_of(change(window_key, state));
            assert_eq!(report, Some(WindowReport::Key { key, pressed }));
        }
    }

    #[test]
    fn req_input_001_a_key_with_a_mapping_is_reported() {
        assert_eq!(
            KeyReports::default().report_of(change(WindowKey::Escape, ElementState::Pressed)),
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

    /// REQ-INPUT-004, criterion 3: the system tells a window that gets the focus which keys
    /// are down, and repeats the press of the last one. Neither is a new press.
    #[test]
    fn req_input_004_a_key_held_while_the_window_gets_the_focus_is_not_reported_as_pressed() {
        let mut keys = KeyReports::default();
        let pressed = change(WindowKey::Space, ElementState::Pressed);
        let released = change(WindowKey::Space, ElementState::Released);

        let at_focus = KeyChange {
            synthetic: true,
            ..pressed
        };
        assert_eq!(keys.report_of(at_focus), None);
        // X11 does not mark the first repeat after the focus as a repeat.
        assert_eq!(keys.report_of(pressed), None);

        assert_eq!(keys.report_of(released), space(false));
        assert_eq!(keys.report_of(pressed), space(true));
    }

    #[test]
    fn req_input_004_a_key_that_came_up_without_the_focus_is_reported_when_pressed_again() {
        let mut keys = KeyReports::default();
        let pressed = change(WindowKey::Space, ElementState::Pressed);
        let at_focus = KeyChange {
            synthetic: true,
            ..pressed
        };
        assert_eq!(keys.report_of(at_focus), None);
        keys.focus_lost();
        assert_eq!(keys.report_of(pressed), space(true));
    }

    #[test]
    fn req_input_004_a_repeated_press_is_not_reported() {
        let repeat = KeyChange {
            repeat: true,
            ..change(WindowKey::Space, ElementState::Pressed)
        };
        assert_eq!(KeyReports::default().report_of(repeat), None);
    }
}
