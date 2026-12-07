//! Application lifecycle and ECS integration.
//!
//! Provides the `App` struct which manages the ECS world, systems schedule,
//! window creation, and the main game loop. The loop runs the phases of the frame once for each frame
//! that is drawn; there is no fixed time step (REQ-CORE-002).

use crate::ecs::{IntoSystem, Resource, Systems, World};
use crate::events::{drop_read_events, EventLists};
use crate::frame::{Frame, Phase};
use crate::{Time, WindowConfig, WindowHandle};
use std::sync::Arc;
use std::time::Instant;
use vibe_input::{Keyboard, Mouse, Touches};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

/// Resource to signal a pending window resize.
/// The render system should check for this and resize accordingly.
#[derive(Clone, Copy, Debug)]
pub struct PendingResize(pub u32, pub u32);
crate::resource!(PendingResize);

/// The main application container for the Vibe engine.
///
/// The `App` manages the ECS world and schedule, providing methods to
/// add systems, resources, and run the game loop.
///
/// # Example
///
/// ```no_run
/// use vibe_core::{App, WindowConfig};
///
/// fn main() {
///     let mut app = App::new();
///     app.insert_resource(WindowConfig::default())
///        .add_system(my_system);
///     app.run();
/// }
///
/// fn my_system() {
///     println!("Hello from system!");
/// }
/// ```
pub struct App {
    /// The ECS world containing all entities and components
    world: World,
    /// The systems of each phase of the frame
    frame: Frame,
    /// Systems of the engine that run once, before the startup systems
    pre_startup: Systems,
    /// Systems that run once, before the first frame
    startup: Systems,
    /// Whether the two kinds of startup systems have run
    started: bool,
    /// Whether to look for systems that change the same data with no order between them
    order_check: bool,
}

impl App {
    /// Creates a new application with an empty world and schedule.
    ///
    /// The `Time`, `Keyboard`, `Mouse`, and `Touches` resources are automatically inserted.
    #[must_use]
    pub fn new() -> Self {
        let mut world = World::new();
        world.insert_resource(Time::default());
        world.insert_resource(crate::FixedTime::default());
        world.insert_resource(EventLists::default());
        world.insert_resource(Keyboard::new());
        world.insert_resource(Mouse::default());
        world.insert_resource(Touches::default());

        let mut app = Self {
            world,
            frame: Frame::default(),
            pre_startup: Systems::default(),
            startup: Systems::default(),
            started: false,
            order_check: false,
        };
        app.add_system_in(Phase::Input, drop_read_events);
        app
    }

    /// Adds a system to the phase [`Phase::Update`], where the logic of a game runs.
    ///
    /// A system is a function whose parameters say what it reads and changes, or a function
    /// of the whole world. It runs once in each frame.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use vibe_core::App;
    /// use vibe_core::ecs::*;
    ///
    /// fn my_system() {
    ///     // System logic here
    /// }
    ///
    /// let mut app = App::new();
    /// app.add_system(my_system);
    /// ```
    pub fn add_system<M>(&mut self, system: impl IntoSystem<M>) -> &mut Self {
        self.add_system_in(Phase::Update, system)
    }

    /// Adds a system to a phase of the frame.
    ///
    /// Inside a phase, a system can state its order to another: `second.after(first)`,
    /// `first.before(second)`, or `(first, second).chain()` for a row. With no stated
    /// order between two systems, either can run first.
    ///
    /// # Example
    ///
    /// ```
    /// use vibe_core::ecs::*;
    /// use vibe_core::{App, Phase};
    ///
    /// fn fill_bounds() {}
    /// fn find_visible() {}
    ///
    /// let mut app = App::new();
    /// app.add_system_in(Phase::Derive, find_visible.after(fill_bounds));
    /// app.add_system_in(Phase::Derive, fill_bounds);
    /// app.update();
    /// ```
    pub fn add_system_in<M>(&mut self, phase: Phase, system: impl IntoSystem<M>) -> &mut Self {
        self.frame
            .systems_mut(phase)
            .add(system.into_library_systems());
        self
    }

    /// Adds a system that runs once, in the first update, before every system added with
    /// [`App::add_system`].
    ///
    /// Use it for work that is done one time, such as finding the player entity. What the
    /// system puts into the world through commands is there when the systems of the frame run.
    ///
    /// # Example
    ///
    /// ```
    /// use vibe_core::App;
    /// use vibe_core::ecs::*;
    ///
    /// fn setup(mut commands: Commands) {
    ///     commands.spawn_empty();
    /// }
    ///
    /// let mut app = App::new();
    /// app.add_startup_system(setup);
    /// app.update();
    /// app.update();
    /// assert_eq!(app.world().entity_count(), 1);
    /// ```
    pub fn add_startup_system<M>(&mut self, system: impl IntoSystem<M>) -> &mut Self {
        self.startup.add(system.into_library_systems());
        self
    }

    /// Adds a system that runs once, before every system added with
    /// [`App::add_startup_system`].
    ///
    /// The engine loads the initial scene of a game here, so that a startup system finds the
    /// entities of the scene. A game normally uses [`App::add_startup_system`].
    pub fn add_pre_startup_system<M>(&mut self, system: impl IntoSystem<M>) -> &mut Self {
        self.pre_startup.add(system.into_library_systems());
        self
    }

    /// Adds a plugin to the app.
    ///
    /// Plugins are a way to organize and encapsulate related functionality.
    ///
    /// # Example
    ///
    /// ```
    /// use vibe_core::{App, Plugin, CorePlugin};
    ///
    /// struct MyPlugin;
    ///
    /// impl Plugin for MyPlugin {
    ///     fn build(&self, app: &mut App) {
    ///         // Configure app
    ///     }
    /// }
    ///
    /// let mut app = App::new();
    /// app.add_plugin(CorePlugin);
    /// app.add_plugin(MyPlugin);
    /// ```
    #[allow(clippy::needless_pass_by_value)]
    pub fn add_plugin<P: crate::Plugin>(&mut self, plugin: P) -> &mut Self {
        let name = plugin.name();
        log::debug!("Adding plugin: {name}");
        plugin.build(self);
        self
    }

    /// Inserts a resource into the world.
    ///
    /// Resources are singleton-like data that can be accessed by systems.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use vibe_core::App;
    /// use vibe_core::WindowConfig;
    ///
    /// let mut app = App::new();
    /// app.insert_resource(WindowConfig {
    ///     title: "My Game".to_string(),
    ///     width: 1280,
    ///     height: 720,
    ///     resizable: true,
    ///     vsync: true,
    /// });
    /// ```
    pub fn insert_resource<R: Resource>(&mut self, resource: R) -> &mut Self {
        self.world.insert_resource(resource);
        self
    }

    /// Starts the game loop and runs the application.
    ///
    /// This method consumes the `App` and does not return until the application exits.
    /// It creates the window, initializes the event loop, and begins running systems.
    ///
    /// # Panics
    ///
    /// Panics if the event loop or window cannot be created.
    pub fn run(mut self) {
        // Ensure WindowConfig exists, using default if not provided
        if !self.world.contains_resource::<WindowConfig>() {
            self.world.insert_resource(WindowConfig::default());
        }

        let event_loop = EventLoop::new().expect("Failed to create event loop");
        event_loop.set_control_flow(ControlFlow::Poll);

        let mut app_runner = AppRunner {
            app: self,
            window: None,
            last_update: Instant::now(),
            window_initialized: false,
        };

        event_loop
            .run_app(&mut app_runner)
            .expect("Failed to run event loop");
    }

    /// Runs one frame: every phase once, in the order of [`Phase::ALL`].
    ///
    /// The game loop calls this for each frame of the window. The first call runs the
    /// startup systems before the frame; no later call runs a startup system again.
    ///
    /// # Panics
    ///
    /// Panics when the stated orders of the systems of a phase form a loop. The message
    /// names the systems.
    pub fn update(&mut self) {
        if !self.started {
            self.started = true;
            run_once(&mut self.pre_startup, &mut self.world, "before startup");
            run_once(&mut self.startup, &mut self.world, "startup");
        }
        self.frame.run(&mut self.world, self.order_check);
    }

    /// The phases of the frame, each with the names of its systems in the order in which
    /// they run.
    ///
    /// # Panics
    ///
    /// Panics as [`App::update`] does, when the orders of a phase form a loop.
    pub fn systems(&mut self) -> Vec<(Phase, Vec<String>)> {
        self.frame.prepare(&mut self.world, self.order_check);
        self.frame.names()
    }

    /// Turns on or off the search for systems of one phase that change the same data with
    /// no order between them. It is off unless a tool or a test turns it on, before the
    /// first frame.
    pub fn check_order(&mut self, on: bool) -> &mut Self {
        self.order_check = on;
        self
    }

    /// The systems that [`App::check_order`] found, as text for each phase that has some.
    ///
    /// # Panics
    ///
    /// Panics as [`App::update`] does, when the orders of a phase form a loop.
    pub fn unordered_systems(&mut self) -> Vec<(Phase, String)> {
        self.frame.prepare(&mut self.world, self.order_check);
        self.frame.unordered()
    }

    /// Gets a reference to the world.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Gets a mutable reference to the world.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

/// Runs systems that run one time.
fn run_once(systems: &mut Systems, world: &mut World, kind: &str) {
    if let Err(problem) = systems.prepare(world, false) {
        panic!("the {kind} systems cannot run: {problem}");
    }
    systems.run(world);
}

/// Internal struct that implements winit's `ApplicationHandler`.
struct AppRunner {
    app: App,
    window: Option<Arc<Window>>,
    last_update: Instant,
    window_initialized: bool,
}

impl ApplicationHandler for AppRunner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            // Get window config from resources
            let config = self
                .app
                .world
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
            self.last_update = Instant::now();

            // Store window handle as resource
            self.app
                .world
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
            WindowEvent::Resized(size) => {
                let width = size.width;
                let height = size.height;
                log::debug!("Window resized to {width}x{height}");
                // Store new size as a resource so the render system can pick it up
                self.app
                    .world
                    .insert_resource(PendingResize(size.width, size.height));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                // Process keyboard input
                if let winit::keyboard::PhysicalKey::Code(key_code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    let key = vibe_input::KeyCode::from(key_code);
                    if let Some(mut keyboard) = self.app.world.get_resource_mut::<Keyboard>() {
                        keyboard.process_key_event(key, pressed);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                // Process mouse movement
                if let Some(mut mouse) = self.app.world.get_resource_mut::<Mouse>() {
                    mouse.process_motion(position.x as f32, position.y as f32);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                // Process mouse buttons
                let pressed = state == ElementState::Pressed;
                let btn = vibe_input::MouseButton::from(button);
                if let Some(mut mouse) = self.app.world.get_resource_mut::<Mouse>() {
                    mouse.process_button(btn, pressed);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // Process mouse wheel
                if let Some(mut mouse) = self.app.world.get_resource_mut::<Mouse>() {
                    match delta {
                        winit::event::MouseScrollDelta::LineDelta(x, y) => {
                            mouse.process_scroll(x, y);
                        }
                        winit::event::MouseScrollDelta::PixelDelta(pos) => {
                            mouse.process_scroll(pos.x as f32, pos.y as f32);
                        }
                    }
                }
            }
            WindowEvent::Touch(touch) => {
                // Process touch input
                let phase = vibe_input::TouchPhase::from(touch.phase);
                if let Some(mut touches) = self.app.world.get_resource_mut::<Touches>() {
                    touches.process_touch(
                        touch.id,
                        (touch.location.x as f32, touch.location.y as f32),
                        phase,
                    );
                }
            }
            WindowEvent::RedrawRequested => {
                // Update time
                let now = Instant::now();
                let delta = now.duration_since(self.last_update);
                self.last_update = now;

                if let Some(mut time) = self.app.world.get_resource_mut::<Time>() {
                    time.update(delta);
                }

                // Run the frame; its last phase draws the picture
                self.app.update();

                // Clear input frame state at end of frame
                if let Some(mut keyboard) = self.app.world.get_resource_mut::<Keyboard>() {
                    keyboard.clear_just_states();
                }
                if let Some(mut mouse) = self.app.world.get_resource_mut::<Mouse>() {
                    mouse.clear_frame_state();
                }
                if let Some(mut touches) = self.app.world.get_resource_mut::<Touches>() {
                    touches.clear_frame_state();
                }

                // Request next frame
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            _ => {}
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
mod tests;
