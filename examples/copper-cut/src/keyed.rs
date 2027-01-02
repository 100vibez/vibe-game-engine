//! The game without a window, driven by its keys alone: for a drive that is played from a
//! file, and for a test that sits at the keys.
//!
//! It is the same game with the same systems. Only nothing is drawn, so the models are not
//! read. Each frame is one step of physics long, whatever the clock of the machine says, so
//! the same keys give the same drive.

use vibe_engine::core::{Clock, FixedTime, WindowReport};
use vibe_engine::ecs::Entity;
use vibe_engine::input::GamepadChange;
use vibe_engine::physics::Velocity;
use vibe_engine::prelude::*;

use crate::flow::Flow;
use crate::game::{self, Car, CopperCutPlugin, Driven, Keys};
use crate::route::Route;
use crate::shown::Unseen;

/// The frames within which the ground is there and the car on it, before it is given up.
const LONGEST: u32 = 3000;
/// The frames in which the car settles on its wheels before the first key.
const SETTLES: u32 = 120;

/// The game, with its car at rest at the title.
pub struct Keyed {
    /// The app of the game.
    pub app: App,
    /// The car.
    pub car: Entity,
}

impl Keyed {
    /// The game on the road of the pack ([`crate::route::folder`]).
    ///
    /// # Errors
    ///
    /// When the car does not come to stand on the road.
    pub fn at_the_title() -> Result<Self, String> {
        let game = Game::new().resource(Unseen).plugin(CopperCutPlugin);
        let mut app = game.into_app();
        let step = app.world().resource::<FixedTime>().step();
        app.insert_resource(Clock::with_frames_of(step));
        for _ in 0..LONGEST {
            app.update();
            let car = app.world_mut().query::<(Entity, &Car)>();
            let car = { car }.iter(app.world()).next().map(|(car, _)| car);
            let Some(car) = car else {
                // The ground is cooked on a thread of its own.
                std::thread::sleep(std::time::Duration::from_millis(1));
                continue;
            };
            for _ in 0..SETTLES {
                app.update();
            }
            return Ok(Self { app, car });
        }
        Err("the car did not come onto the road".to_owned())
    }

    /// Presses a key or lets it go, for the next frame.
    pub fn press(&mut self, key: KeyCode, pressed: bool) {
        let report = WindowReport::Key { key, pressed };
        self.app.world_mut().send_event(report);
    }

    /// Lets the gamepad 0 report something, for the next frame.
    pub fn pad(&mut self, change: GamepadChange) {
        let report = WindowReport::Gamepad { pad: 0, change };
        self.app.world_mut().send_event(report);
    }

    /// One frame of the game.
    pub fn frame(&mut self) {
        self.app.update();
    }

    /// Puts the car on the road at a station of the survey, at rest.
    pub fn put_at(&mut self, station: f64) {
        let world = self.app.world_mut();
        let place = game::put(world.get_resource::<Route>(), Some(station));
        if let Some(mut body) = world.get_mut::<Transform>(self.car) {
            *body = place;
        }
        if let Some(mut velocity) = world.get_mut::<Velocity>(self.car) {
            *velocity = Velocity::default();
        }
        if let Some(mut car) = world.get_mut::<Car>(self.car) {
            *car = Car::default();
        }
    }

    /// What the car does.
    #[must_use]
    pub fn driven(&self) -> Driven {
        *self.app.world().resource::<Driven>()
    }

    /// Where the drive is, and its times.
    #[must_use]
    pub fn flow(&self) -> Flow {
        *self.app.world().resource::<Flow>()
    }

    /// What the keys ask for.
    #[must_use]
    pub fn keys(&self) -> Keys {
        *self.app.world().resource::<Keys>()
    }

    /// Where the car is, and how fast it goes.
    #[must_use]
    pub fn body(&self) -> (Transform, Vec3) {
        let world = self.app.world();
        let place = world.get::<Transform>(self.car);
        let velocity = world.get::<Velocity>(self.car);
        (
            place.copied().unwrap_or_default(),
            velocity.map_or(Vec3::ZERO, |velocity| velocity.linear),
        )
    }
}
