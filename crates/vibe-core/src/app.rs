//! Application lifecycle and ECS integration.
//!
//! Provides the `App` struct which manages the ECS world, systems schedule,
//! window creation, and the main game loop. The loop runs the schedule once for each frame
//! that is drawn; there is no fixed time step (REQ-CORE-002).

use crate::ecs::{IntoSystem, Resource, Schedule, World};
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

/// Type for render callbacks.
pub type RenderCallback = Box<dyn FnMut(&mut World) + Send>;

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
    /// The schedule containing all systems to run
    schedule: Schedule,
    /// Systems of the engine that run once, before the startup systems
    pre_startup: Schedule,
    /// Systems that run once, before the first run of `schedule`
    startup: Schedule,
    /// Whether the two startup schedules have run
    started: bool,
    /// Optional render callback called each frame
    render_callback: Option<RenderCallback>,
}

impl App {
    /// Creates a new application with an empty world and schedule.
    ///
    /// The `Time`, `Keyboard`, `Mouse`, and `Touches` resources are automatically inserted.
    #[must_use]
    pub fn new() -> Self {
        let mut world = World::new();
        world.insert_resource(Time::default());
        world.insert_resource(Keyboard::new());
        world.insert_resource(Mouse::default());
        world.insert_resource(Touches::default());

        Self {
            world,
            schedule: Schedule::default(),
            pre_startup: Schedule::default(),
            startup: Schedule::default(),
            started: false,
            render_callback: None,
        }
    }

    /// Sets a render callback that will be called each frame after systems run.
    ///
    /// The callback receives mutable access to the World and can perform
    /// custom rendering operations.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use vibe_core::App;
    ///
    /// let mut app = App::new();
    /// app.set_render_callback(|world| {
    ///     // Custom rendering code here
    /// });
    /// ```
    pub fn set_render_callback<F>(&mut self, callback: F) -> &mut Self
    where
        F: FnMut(&mut World) + Send + 'static,
    {
        self.render_callback = Some(Box::new(callback));
        self
    }

    /// Adds a system to the application's schedule.
    ///
    /// Systems are functions that operate on queries of components and resources.
    /// They will be run each frame during the game loop.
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
        self.schedule.add_systems(system.into_library_systems());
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
        self.startup.add_systems(system.into_library_systems());
        self
    }

    /// Adds a system that runs once, before every system added with
    /// [`App::add_startup_system`].
    ///
    /// The engine loads the initial scene of a game here, so that a startup system finds the
    /// entities of the scene. A game normally uses [`App::add_startup_system`].
    pub fn add_pre_startup_system<M>(&mut self, system: impl IntoSystem<M>) -> &mut Self {
        self.pre_startup.add_systems(system.into_library_systems());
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

    /// Runs a single update of the schedule.
    ///
    /// This executes all systems that have been added to the app.
    /// Typically called internally by the game loop. The first call runs the startup
    /// systems before them; no later call runs a startup system again.
    pub fn update(&mut self) {
        if !self.started {
            self.started = true;
            self.world.run_schedule(&mut self.pre_startup);
            self.world.run_schedule(&mut self.startup);
        }
        self.world.run_schedule(&mut self.schedule);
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

                // Run the schedule
                self.app.update();

                // Call render callback if set
                if let Some(ref mut render_callback) = self.app.render_callback {
                    render_callback(&mut self.app.world);
                }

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
