//! Application lifecycle and ECS integration.
//!
//! Provides the `App` struct which manages the ECS world, systems schedule,
//! window creation, and the main game loop. The loop runs the phases of the frame once for each frame
//! that is drawn.

use crate::clock::{advance_time, Clock};
use crate::cursor_grab::{follow_window, tell_window, CursorGrab, WindowCursor};
use crate::ecs::{world_system, IntoSystem, Resource, SystemOrder, World};
use crate::events::{drop_read_events, EventLists};
use crate::frame::{Frame, Phase, StartOfFrame, WindowInput};
use crate::window_loop::note_resize;
use crate::{EndRequest, Time, WindowConfig, WindowReport};
use vibe_ecs::engine::Systems;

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
    /// Creates a new application with an empty world and the systems that start a frame.
    ///
    /// The resources [`Time`], [`Clock`](crate::Clock), [`FixedTime`](crate::FixedTime),
    /// [`WorldClock`](crate::WorldClock),
    /// [`CursorGrab`], [`InputSource`](crate::InputSource) and [`EndRequest`] are there. The input state comes with the plugin of `vibe-input`, which
    /// a `Game` and the default plugins of the engine add.
    #[must_use]
    pub fn new() -> Self {
        let mut world = World::new();
        world.insert_resource(Time::default());
        world.insert_resource(Clock::default());
        world.insert_resource(crate::FixedTime::default());
        world.insert_resource(crate::WorldClock::default());
        world.insert_resource(EventLists::default());
        world.insert_resource(CursorGrab::default());
        world.insert_resource(WindowCursor::default());
        world.insert_resource(crate::InputSource::default());
        world.insert_resource(EndRequest::default());

        let mut app = Self {
            world,
            frame: Frame::default(),
            pre_startup: Systems::default(),
            startup: Systems::default(),
            started: false,
            order_check: false,
        };
        app.add_event::<WindowReport>();
        app.add_system_in(
            Phase::Input,
            (advance_time, world_system(drop_read_events))
                .chain()
                .in_group(StartOfFrame),
        );
        app.add_system_in(
            Phase::Input,
            (note_resize, follow_window)
                .after(StartOfFrame)
                .in_group(WindowInput),
        );
        app.add_system_in(Phase::Collect, tell_window);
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

    /// Registers an engine callback to synchronize activation changes before
    /// Input, even on a frame with no fixed step. Runs in registration order.
    pub fn before_input(&mut self, callback: fn(&mut World)) -> &mut Self {
        self.frame.before_input.push(callback);
        self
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
        self.frame.systems_mut(phase).add(system);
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
        self.startup.add(system);
        self
    }

    /// Adds a system that runs once, before every system added with
    /// [`App::add_startup_system`].
    ///
    /// The engine loads the initial scene of a game here, so that a startup system finds the
    /// entities of the scene. A game normally uses [`App::add_startup_system`].
    pub fn add_pre_startup_system<M>(&mut self, system: impl IntoSystem<M>) -> &mut Self {
        self.pre_startup.add(system);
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
    /// use vibe_core::{WindowConfig, WindowTheme};
    ///
    /// let mut app = App::new();
    /// app.insert_resource(WindowConfig {
    ///     title: "My Game".to_string(),
    ///     width: 1280,
    ///     height: 720,
    ///     resizable: true,
    ///     vsync: true,
    ///     theme: WindowTheme::System,
    /// });
    /// ```
    pub fn insert_resource<R: Resource>(&mut self, resource: R) -> &mut Self {
        self.world.insert_resource(resource);
        self
    }

    /// Opens the window and runs frames until the window is closed or a system asks to end
    /// with [`EndRequest`].
    ///
    /// The frame in which a system asks runs to its end, and no frame follows. Then the window
    /// closes, the world is dropped, and `run` returns.
    ///
    /// # Panics
    ///
    /// Panics if the event loop or window cannot be created.
    pub fn run(mut self) {
        // Ensure WindowConfig exists, using default if not provided
        if !self.world.contains_resource::<WindowConfig>() {
            self.world.insert_resource(WindowConfig::default());
        }

        crate::window_loop::run(self);
    }

    /// Runs frames without a window until a system asks to end with [`EndRequest`], and
    /// returns after the frame in which it asked. It runs at least one frame.
    ///
    /// The frames follow one another at once, as fast as they run. The app is kept, so the
    /// caller can read its world afterwards.
    ///
    /// # Panics
    ///
    /// Panics as [`App::update`] does.
    pub fn run_without_window(&mut self) {
        loop {
            self.update();
            if self.end_asked() {
                return;
            }
        }
    }

    /// Whether a system asked the app to end with [`EndRequest`]. The loops of the engine
    /// read it after each frame.
    #[must_use]
    pub fn end_asked(&self) -> bool {
        self.world
            .get_resource::<EndRequest>()
            .is_some_and(EndRequest::is_asked)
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

#[cfg(test)]
mod tests;
