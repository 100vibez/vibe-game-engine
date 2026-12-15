//! The step of the simulation, and the events that it sends (REQ-PHYS-001, REQ-PHYS-014,
//! REQ-PHYS-032).

// System functions take their parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::sync::Mutex;

use vibe_core::ecs::{EventWriter, Res, ResMut};
use vibe_core::Time;

use crate::rapier::prelude::*;

use crate::config::PhysicsConfig;
use crate::events::{CollisionStarted, CollisionStopped, ContactImpact};
use crate::impacts::{self, Pressed};
use crate::world::PhysicsWorld;

/// Keeps what the library reports during one step: the collisions, and the pairs whose
/// impulse was above their threshold.
#[derive(Default)]
struct Reported(Mutex<Vec<CollisionEvent>>, Mutex<Vec<Pressed>>);

impl EventHandler for Reported {
    fn handle_collision_event(
        &self,
        _bodies: &RigidBodySet,
        _colliders: &ColliderSet,
        event: CollisionEvent,
        _contact_pair: Option<&ContactPair>,
    ) {
        if let Ok(mut reported) = self.0.lock() {
            reported.push(event);
        }
    }

    fn handle_contact_force_event(
        &self,
        _dt: Real,
        _bodies: &RigidBodySet,
        colliders: &ColliderSet,
        contact_pair: &ContactPair,
        _total_force_magnitude: Real,
    ) {
        let Some(pressed) = impacts::pressed(colliders, contact_pair) else {
            return;
        };
        if let Ok(mut reported) = self.1.lock() {
            reported.push(pressed);
        }
    }

    fn handle_soft_body_tear_event(&self, _soft_bodies: &SoftBodySet, _event: &SoftBodyTearEvent) {}
}

/// Advances the simulation by the time of the step that is running, and sends an event for
/// each pair of colliders that started or stopped touching, and a `ContactImpact` for each
/// pair that met with force.
///
/// `PhysicsPlugin` runs it in the phase `FixedStep`, where [`Time::delta`] is the length of
/// the fixed step. Nothing moves while `PhysicsConfig::paused` is set; the tree that queries
/// walk is still brought up to date.
pub fn physics_step(
    config: Res<PhysicsConfig>,
    time: Res<Time>,
    mut world: ResMut<PhysicsWorld>,
    mut started: EventWriter<CollisionStarted>,
    mut stopped: EventWriter<CollisionStopped>,
    mut impacts: EventWriter<ContactImpact>,
) {
    if config.paused {
        // Nothing moves, but queries still find what was added or moved (REQ-PHYS-019).
        world.refresh_query_tree();
        return;
    }
    let step = time.delta_secs();
    if step <= 0.0 {
        return;
    }
    world.integration_parameters.dt = step;
    world.integration_parameters.num_solver_iterations = config.solver_iterations as usize;

    let before = impacts::velocities_before(&world);
    let reported = Reported::default();
    advance(&mut world, config.gravity, &reported);

    for event in reported.0.into_inner().unwrap_or_default() {
        send(&world, event, &mut started, &mut stopped);
    }
    let pressed = reported.1.into_inner().unwrap_or_default();
    impacts::send(&mut world, pressed, &before, &mut impacts);
}

/// Steps the pipeline of the library by `world.integration_parameters.dt`. In 2D it passes
/// the hook of the one-way colliders (`crate::one_way`).
fn advance(world: &mut PhysicsWorld, gravity: crate::rapier::math::Vector, reported: &Reported) {
    #[cfg(dim2)]
    let step = world.integration_parameters.dt;
    let PhysicsWorld {
        physics_pipeline,
        integration_parameters,
        island_manager,
        broad_phase,
        narrow_phase,
        bodies,
        colliders,
        impulse_joints,
        multibody_joints,
        soft_bodies,
        ccd_solver,
        #[cfg(dim2)]
        one_way,
        #[cfg(dim2)]
        passing,
        ..
    } = world;
    #[cfg(dim2)]
    let hooks = crate::one_way::OneWayHooks {
        normals: one_way,
        passing,
        step,
    };
    #[cfg(dim3)]
    let hooks = ();
    physics_pipeline.step(
        gravity,
        integration_parameters,
        island_manager,
        broad_phase,
        narrow_phase,
        bodies,
        colliders,
        impulse_joints,
        multibody_joints,
        soft_bodies,
        ccd_solver,
        &hooks,
        reported,
    );
}

/// Sends the event of the engine for one report of the library. A collider whose entity is
/// gone has no event.
fn send(
    world: &PhysicsWorld,
    event: CollisionEvent,
    started: &mut EventWriter<CollisionStarted>,
    stopped: &mut EventWriter<CollisionStopped>,
) {
    let (first, second) = (event.collider1(), event.collider2());
    let entities = (world.collider_entity(first), world.collider_entity(second));
    let (Some(entity_a), Some(entity_b)) = entities else {
        return;
    };
    if event.stopped() {
        stopped.send(CollisionStopped::new(entity_a, entity_b));
        return;
    }
    let is_sensor = |handle| {
        let collider = world.colliders.get(handle);
        collider.is_some_and(Collider::is_sensor)
    };
    started.send(CollisionStarted {
        entity_a,
        entity_b,
        sensor_a: is_sensor(first),
        sensor_b: is_sensor(second),
    });
}
