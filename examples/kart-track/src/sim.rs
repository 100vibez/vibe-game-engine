//! The kart on its ground without a window: for the tests, and to measure a lap.

use glam::{DVec3, Mat3};
use vibe_engine::assets::road::{Gates, Passed, Progress, Road};
use vibe_engine::core::{Clock, CorePlugin, FixedTime};
use vibe_engine::ecs::Entity;
use vibe_engine::physics::{
    ColliderShape, PhysicsPlugin, PhysicsWorld, SurfaceKind, VehicleDrive, VehicleState, Velocity,
};
use vibe_engine::prelude::*;

use crate::autopilot::Autopilot;
use crate::driver::{Driver, Seen};
use crate::driving::Controls;
use crate::{kart, track};

/// A world with physics, a ground and the kart.
pub struct Sim {
    /// The app.
    pub app: App,
    /// The kart.
    pub kart: Entity,
    /// The driver's side of the kart.
    pub driver: Driver,
    /// The road, when the ground is the track.
    pub road: Option<Road>,
    /// The station of the kart on the road.
    pub station: Option<f64>,
    /// Its gates and laps.
    pub lap: Progress,
    /// The stretches of the road in which the driver that follows the road drifts.
    pub drifts: Vec<(f64, f64)>,
    gates: Option<Gates>,
}

impl Sim {
    /// The kart at rest on a flat ground of 3 km, with its nose along -Z.
    #[must_use]
    pub fn on_flat() -> Self {
        let mut app = app();
        let ground = Transform::from_xyz(0.0, -0.5, -1400.0);
        app.world_mut()
            .spawn((ground, Collider::cuboid(100.0, 0.5, 1500.0)));
        let kart = spawn_kart(&mut app, Transform::default());
        Self::with(app, kart, None)
    }

    /// The kart on the track, `behind` metres before the start line.
    #[must_use]
    pub fn on_track(behind: f64) -> Self {
        let mut app = app();
        let road = track::road();
        let swept = road.sweep(&track::section(), 1000.0, track::GROUND_ROWS);
        for (kind, mesh) in swept.ground {
            let vertices = mesh.positions.into_iter().map(Vec3::from).collect();
            let shape = ColliderShape::TriMesh {
                vertices,
                indices: mesh.indices,
            };
            app.world_mut().spawn((
                Transform::default(),
                Collider::new(shape),
                SurfaceKind(kind),
            ));
        }
        let frame = road.frame(-behind);
        let narrow = |vector: DVec3| vector.as_vec3();
        let axes = Mat3::from_cols(
            narrow(frame.right),
            narrow(frame.up),
            -narrow(frame.forward),
        );
        let pose =
            Transform::from_position(narrow(frame.centre)).with_rotation(Quat::from_mat3(&axes));
        let kart = spawn_kart(&mut app, pose);
        Self::with(app, kart, Some(road))
    }

    fn with(app: App, kart: Entity, road: Option<Road>) -> Self {
        Self {
            app,
            kart,
            driver: Driver::default(),
            gates: road.as_ref().map(track::gates),
            road,
            station: None,
            lap: Progress::default(),
            drifts: Vec::new(),
        }
    }

    /// One step of 1/60 s with what a driver does. `keys` as in [`Driver::step`]. Says
    /// whether the step ended a lap.
    pub fn step(&mut self, controls: Controls, keys: bool) -> bool {
        let length = self.app.world().resource::<FixedTime>().step();
        let seen = Seen {
            speed: self.speed(),
            state: self.app.world().get::<VehicleState>(self.kart),
        };
        let asked = self.driver.step(controls, keys, seen, length.as_secs_f32());
        self.app.world_mut().insert(self.kart, asked);
        self.app
            .world_mut()
            .resource_mut::<Clock>()
            .set_frame(length);
        self.app.update();
        self.find_on_road()
    }

    /// One step with the driver that follows the middle of the track.
    ///
    /// # Panics
    ///
    /// On a ground that is not the track.
    pub fn step_with_autopilot(&mut self) -> bool {
        let road = self.road.as_ref().expect("the autopilot follows a road");
        let transform = self.transform();
        let nose = (
            transform.position.as_dvec3(),
            transform.forward().as_dvec3(),
        );
        let station = self
            .station
            .unwrap_or_else(|| road.line.nearest(nose.0, None));
        let driver = Autopilot {
            road,
            drifts: &self.drifts,
        };
        let controls = driver.controls(station, nose, self.speed(), self.driver.drift);
        self.step(controls, false)
    }

    /// Where the kart is.
    ///
    /// # Panics
    ///
    /// When the kart is gone.
    #[must_use]
    pub fn transform(&self) -> Transform {
        let transform = self.app.world().get::<Transform>(self.kart);
        *transform.expect("the kart has a place")
    }

    /// The speed of the kart, in the world.
    #[must_use]
    pub fn velocity(&self) -> Vec3 {
        let velocity = self.app.world().get::<Velocity>(self.kart);
        velocity.map_or(Vec3::ZERO, |velocity| velocity.linear)
    }

    /// The speed of the kart along its nose, in m/s.
    #[must_use]
    pub fn speed(&self) -> f32 {
        self.velocity().dot(self.transform().forward())
    }

    /// How fast the kart turns about its up axis, in rad/s: positive to the left.
    #[must_use]
    pub fn yaw_rate(&self) -> f32 {
        let velocity = self.app.world().get::<Velocity>(self.kart);
        velocity.map_or(0.0, |velocity| velocity.angular.dot(self.transform().up()))
    }

    /// The angle between the nose of the kart and its way, in degrees: positive when it
    /// goes to the right of its nose.
    #[must_use]
    pub fn body_slip(&self) -> f32 {
        let aside = self.velocity().dot(self.transform().right());
        aside.atan2(self.speed()).to_degrees()
    }

    /// The world of the physics.
    #[must_use]
    pub fn physics(&self) -> &PhysicsWorld {
        self.app.world().resource::<PhysicsWorld>()
    }

    /// Finds the kart on the road, and counts its gates. Says whether a lap ended.
    fn find_on_road(&mut self) -> bool {
        let (Some(road), Some(gates)) = (&self.road, &self.gates) else {
            return false;
        };
        let near = self.station.map(|station| (station, 20.0));
        let place = road.place_of(self.transform().position.as_dvec3(), near);
        self.station = Some(place.station);
        matches!(
            gates.step(&mut self.lap, place.station, true, 5.0),
            Passed::Lap(_)
        )
    }
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    app
}

fn spawn_kart(app: &mut App, at: Transform) -> Entity {
    app.world_mut().spawn((
        at,
        RigidBodyType::Dynamic,
        kart::shell(),
        kart::mass(),
        kart::tune(),
        VehicleDrive::default(),
        Velocity::default(),
    ))
}
