//! The car on its ground without a window: for the tests, and to measure a drive.

use vibe_engine::core::{Clock, CorePlugin, FixedTime};
use vibe_engine::ecs::Entity;
use vibe_engine::physics::{
    ColliderShape, PhysicsPlugin, PhysicsWorld, SurfaceKind, Vehicle, VehicleDrive, VehicleState,
    Velocity, WheelState,
};
use vibe_engine::prelude::*;

use crate::autopilot::Autopilot;
use crate::driving::{is_backwards, Controls, Driver};
use crate::road::{self, Course};
use crate::{car, world};

/// A world with physics, a ground and the car.
pub struct Sim {
    /// The app.
    pub app: App,
    /// The car.
    pub car: Entity,
    /// The driver's side of the car.
    pub driver: Driver,
    /// The road, when the ground is the road.
    pub course: Option<Course>,
    /// The station of the car on the road of the engine, and how far it is to the right
    /// of the middle of the road.
    pub place: Option<(f64, f64)>,
    /// The line of the driver that follows the road, in metres to the right of its middle,
    /// and a steady speed in m/s in the place of the speeds of the proof run.
    pub line: (f64, Option<f64>),
}

impl Sim {
    /// The car at rest on a flat ground of 3 km, with its nose along -Z.
    #[must_use]
    pub fn on_flat() -> Self {
        let mut app = app();
        let ground = Transform::from_xyz(0.0, -0.5, -1400.0);
        app.world_mut()
            .spawn((ground, Collider::cuboid(100.0, 0.5, 1500.0)));
        let car = spawn_car(&mut app, Transform::default());
        Self {
            app,
            car,
            driver: Driver::default(),
            course: None,
            place: None,
            line: (crate::autopilot::LANE, None),
        }
    }

    /// The car on the road of the first drive, put at a station of the survey as a car is
    /// put back on the road.
    #[must_use]
    pub fn on_road(surveyed: f64) -> Self {
        Self::on_road_at(surveyed, crate::autopilot::LANE)
    }

    /// The car on the road of the first drive at a station of the survey, its middle
    /// `right` metres to the right of the middle of the road, with a driver that follows
    /// that line.
    #[must_use]
    pub fn on_road_at(surveyed: f64, right: f64) -> Self {
        let mut app = app();
        let course = Course::first_drive();
        for piece in world::made(&course).ground {
            let vertices = piece.positions.into_iter().map(Vec3::from).collect();
            let indices = piece.indices.as_chunks::<3>().0.to_vec();
            let shape = ColliderShape::TriMesh { vertices, indices };
            app.world_mut().spawn((
                Transform::default(),
                Collider::new(shape),
                SurfaceKind(piece.kind),
            ));
        }
        let mut place = road::recovery(surveyed);
        let aside = (right - crate::autopilot::LANE) as f32;
        place.position += place.rotation * Vec3::X * aside;
        let car = spawn_car(&mut app, place);
        Self {
            app,
            car,
            driver: Driver::default(),
            course: Some(course),
            place: None,
            line: (right, None),
        }
    }

    /// The car among the solid things of a pack, with its road contact at `at`.
    #[must_use]
    pub fn on_solids(solids: &crate::collision::Solids, at: Transform) -> Self {
        let mut app = app();
        for solid in solids.colliders() {
            app.world_mut().spawn(solid);
        }
        for trunk in solids.for_the_camera() {
            app.world_mut().spawn(trunk);
        }
        let car = spawn_car(&mut app, at);
        Self {
            app,
            car,
            driver: Driver::default(),
            course: None,
            place: None,
            line: (crate::autopilot::LANE, None),
        }
    }

    /// Whether something solid is under the car ([`crate::collision::is_over_ground`]).
    #[must_use]
    pub fn is_over_ground(&self) -> bool {
        let world = self.app.world().resource::<PhysicsWorld>();
        crate::collision::is_over_ground(world, self.car, self.transform().position)
    }

    /// Gives the car a speed along its nose, in m/s.
    pub fn launch(&mut self, speed: f32) {
        let linear = self.transform().forward() * speed;
        let velocity = Velocity {
            linear,
            ..Velocity::default()
        };
        self.app.world_mut().insert(self.car, velocity);
    }

    /// One step of 1/60 s with what a driver does.
    pub fn step(&mut self, controls: Controls) {
        let length = self.app.world().resource::<FixedTime>().step();
        let state = self.app.world().get::<VehicleState>(self.car);
        let asked = self
            .driver
            .step(controls, self.speed(), state, length.as_secs_f32());
        self.app.world_mut().insert(self.car, asked);
        let brakes = controls.brake > 0.0 && !is_backwards(controls, self.speed());
        let tyres = self.app.world_mut().get_mut::<Vehicle>(self.car);
        tyres.expect("the car has wheels").sharing = car::sharing(brakes);
        self.app
            .world_mut()
            .resource_mut::<Clock>()
            .set_frame(length);
        self.app.update();
        if let Some(course) = &self.course {
            let near = self.place.map(|(station, _)| (station, 20.0));
            let place = course
                .road
                .place_of(self.transform().position.as_dvec3(), near);
            self.place = Some((place.station, place.right));
        }
    }

    /// One step with the driver that follows the right lane. Returns what it did.
    ///
    /// # Panics
    ///
    /// On a ground that is not the road.
    pub fn step_with_autopilot(&mut self) -> Controls {
        let course = self.course.as_ref().expect("the autopilot follows a road");
        let transform = self.transform();
        let nose = (
            transform.position.as_dvec3(),
            transform.forward().as_dvec3(),
        );
        let station = self.place.map_or_else(
            || course.road.place_of(nose.0, None).station,
            |(station, _)| station,
        );
        let driver = Autopilot {
            course,
            lane: self.line.0,
            pace: self.line.1,
        };
        let controls = driver.controls(station, nose, self.speed());
        self.step(controls);
        controls
    }

    /// The station of the survey at which the car is.
    #[must_use]
    pub fn surveyed(&self) -> f64 {
        let (Some(course), Some((station, _))) = (&self.course, self.place) else {
            return 0.0;
        };
        course.surveyed(station)
    }

    /// Where the car is.
    ///
    /// # Panics
    ///
    /// When the car is gone.
    #[must_use]
    pub fn transform(&self) -> Transform {
        let transform = self.app.world().get::<Transform>(self.car);
        *transform.expect("the car has a place")
    }

    /// The speed of the car, in the world.
    #[must_use]
    pub fn velocity(&self) -> Vec3 {
        let velocity = self.app.world().get::<Velocity>(self.car);
        velocity.map_or(Vec3::ZERO, |velocity| velocity.linear)
    }

    /// The speed of the car along its nose, in m/s.
    #[must_use]
    pub fn speed(&self) -> f32 {
        self.velocity().dot(self.transform().forward())
    }

    /// Something of each wheel after the last step: front left, front right, rear left, rear
    /// right.
    fn of_wheels(&self, read: impl Fn(&WheelState) -> f32) -> [f32; 4] {
        let state = self.app.world().get::<VehicleState>(self.car);
        let wheels = &state.expect("the car has driven a step").wheels;
        assert_eq!(wheels.len(), 4, "the wheels of the car");
        std::array::from_fn(|wheel| read(&wheels[wheel]))
    }

    /// How far each wheel is pushed in from its rest, in metres.
    ///
    /// # Panics
    ///
    /// Before the first step.
    #[must_use]
    pub fn travel(&self) -> [f32; 4] {
        self.of_wheels(|wheel| wheel.travel)
    }

    /// The load on each wheel, in N: front left, front right, rear left, rear right.
    ///
    /// # Panics
    ///
    /// Before the first step.
    #[must_use]
    pub fn loads(&self) -> [f32; 4] {
        self.of_wheels(|wheel| wheel.load)
    }
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    app
}

fn spawn_car(app: &mut App, at: Transform) -> Entity {
    app.world_mut().spawn((
        at,
        RigidBodyType::Dynamic,
        car::shell(),
        car::mass(),
        car::tune(),
        VehicleDrive::default(),
        Velocity::default(),
    ))
}
