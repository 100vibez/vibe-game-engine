//! The system that moves the characters in the fixed step, with the kinematic character
//! controller of Rapier (REQ-PHYS-020 to REQ-PHYS-023, REQ-PHYS-030, ADR-0025, ADR-0113).

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

#[cfg(dim3)]
mod platform;

use crate::rapier::control::{CharacterCollision, CharacterLength, KinematicCharacterController};
use crate::rapier::dynamics::{RigidBodyHandle, RigidBodyType as LibraryBodyType};
use crate::rapier::geometry::{ActiveCollisionTypes, InteractionGroups, SharedShape};
use crate::rapier::math::Pose;
use crate::rapier::pipeline::{QueryFilter, QueryPipeline};
use vibe_core::ecs::{Active, Commands, DetectChanges, Entity, Mut, Query, Ref, Res, ResMut};
use vibe_core::Time;

use super::components::{CharacterController, CharacterMotion, CharacterState};
#[cfg(dim3)]
use super::exact::sunk_in;
use super::ground::{ground_under, Ground};
use super::push::push;
use super::stairs::step_up;
use super::{across, Vector};
use crate::config::PhysicsConfig;
use crate::world::PhysicsWorld;

/// The smallest gap to what the character touches. The library asks for one above zero.
const MIN_SKIN: f32 = 0.001;
/// How far under the character, in metres, ground still counts as touched, when the
/// character did not stand on the ground before the step.
const GROUND_REACH: f32 = 0.05;
/// How far from its skin to the ground, in metres, a character stays where it is.
const SETTLED: f32 = 1.0e-4;
/// The pairs of the library in which the collider of a character takes part: with every
/// kind of body, so that a sensor without a body notices a character.
const CHARACTER_PAIRS: ActiveCollisionTypes = ActiveCollisionTypes::all();

/// What the system reads and writes of a character.
type Character = (
    Entity,
    Ref<'static, CharacterController>,
    Option<&'static mut CharacterMotion>,
    Option<&'static mut CharacterState>,
);

/// Moves each character by its [`CharacterMotion`], and writes its [`CharacterState`].
///
/// It runs in the phase `FixedStep`, before the step of the simulation. It sets where the
/// kinematic body of the character goes in the step, so the step moves it, the `Transform`
/// follows, and the picture is drawn between two steps as for any body. It gives a
/// character without a `CharacterMotion` or a `CharacterState` these components.
///
/// A character needs a body that is kinematic by position, and a collider. Without them it
/// does not move, and a warning is logged when its `CharacterController` changes. Nothing
/// moves while `PhysicsConfig::paused` is set.
pub fn move_characters(
    config: Res<PhysicsConfig>,
    time: Res<Time>,
    mut world: ResMut<PhysicsWorld>,
    mut characters: Query<Character, Active>,
    mut commands: Commands,
) {
    let length = time.delta_secs();
    if config.paused || length <= 0.0 {
        return;
    }
    // In the order of the entities: the character that moves first pushes first, and the
    // order of a query changes with components that the physics does not know (`order`).
    let characters = crate::order::by_entity(characters.iter_mut(), |found| found.0);
    for (entity, controller, motion, state) in characters {
        let Some(body) = Body::of(&mut world, entity) else {
            if controller.is_changed() {
                log::warn!(
                    "the character {entity:?} needs a body that is kinematic by position \
                     and a collider; it does not move"
                );
            }
            continue;
        };
        let wish = motion.as_deref().copied().unwrap_or_default();
        #[cfg(dim3)]
        let before =
            platform::supported(&world, &body, state.as_deref().copied().unwrap_or_default());
        #[cfg(dim2)]
        let (body, before) = crate::one_way::drop_through(&world, body, &wish, state.as_deref());
        let gravity = config.gravity.y * controller.gravity_scale;
        let step = Step {
            controller: &controller,
            gravity,
            length,
        };
        let after = step.run(&mut world, &body, wish, before);
        finish(entity, (motion, state), after, &mut commands);
    }
}

/// Uses up the jump that was asked for, and writes the state.
fn finish(
    entity: Entity,
    (motion, state): (Option<Mut<CharacterMotion>>, Option<Mut<CharacterState>>),
    after: CharacterState,
    commands: &mut Commands,
) {
    match motion {
        Some(mut motion) if asks_once(&motion) => forget_once(&mut motion),
        Some(_) => {}
        None => commands.insert(entity, CharacterMotion::default()),
    }
    match state {
        Some(mut state) if *state != after => *state = after,
        Some(_) => {}
        None => commands.insert(entity, after),
    }
}

/// Whether the motion asks for something that one step uses: a jump, or a drop.
fn asks_once(motion: &CharacterMotion) -> bool {
    #[cfg(dim2)]
    let drop = motion.drop;
    #[cfg(dim3)]
    let drop = false;
    motion.jump || drop
}

/// Sets back what one step used.
fn forget_once(motion: &mut CharacterMotion) {
    motion.jump = false;
    #[cfg(dim2)]
    {
        motion.drop = false;
    }
}

/// The body of a character in the library, and what the queries need of it.
pub(crate) struct Body {
    handle: RigidBodyHandle,
    pub(crate) shape: SharedShape,
    groups: InteractionGroups,
    /// Where the pivot goes when the character does not move.
    pivot: Vector,
    /// Where the collision shape starts its sweeps, including its local pose.
    pub(crate) start: Pose,
    /// No one-way collider holds the character in this step (`PassOneWay`, or a drop).
    #[cfg(dim2)]
    pub(crate) pass: bool,
    /// The character drops through the one-way ground under it in this step.
    #[cfg(dim2)]
    pub(crate) drop: bool,
}

impl Body {
    /// The body of an entity, when it is kinematic by position and has a collider.
    fn of(world: &mut PhysicsWorld, entity: Entity) -> Option<Self> {
        let handle = world.body_handle(entity)?;
        let collider = world.collider_handle(entity)?;
        let body = world.bodies.get(handle)?;
        if body.body_type() != LibraryBodyType::KinematicPositionBased {
            return None;
        }
        let pivot = *body.next_position();
        let collider = world.colliders.get_mut(collider)?;
        let start = pivot * *collider.position_wrt_parent().unwrap_or(&Pose::IDENTITY);
        if collider.active_collision_types() != CHARACTER_PAIRS {
            collider.set_active_collision_types(CHARACTER_PAIRS);
        }
        Some(Self {
            handle,
            shape: collider.shared_shape().clone(),
            groups: collider.collision_groups(),
            pivot: pivot.translation,
            start,
            #[cfg(dim2)]
            pass: world.passing.contains(&handle),
            #[cfg(dim2)]
            drop: false,
        })
    }

    /// The queries see the colliders that the collider of the character touches, without
    /// its own and without sensors.
    fn filter(&self) -> QueryFilter<'static> {
        QueryFilter::new()
            .exclude_rigid_body(self.handle)
            .exclude_sensors()
            .groups(self.groups)
    }

    /// The pose after a move.
    fn moved(&self, translation: Vector) -> Pose {
        Pose::from_parts(self.start.translation + translation, self.start.rotation)
    }
}

/// One fixed step of one character.
struct Step<'a> {
    controller: &'a CharacterController,
    /// The part of gravity along Y, in metres per second squared, times the scale.
    gravity: f32,
    /// The length of the step, in seconds.
    length: f32,
}

impl Step<'_> {
    /// Moves the character, pushes what it hits, and gives its new state.
    fn run(
        &self,
        world: &mut PhysicsWorld,
        body: &Body,
        wish: CharacterMotion,
        before: CharacterState,
    ) -> CharacterState {
        let (rise, speed) = self.vertical(wish, &before);
        #[cfg(dim2)]
        let rise = crate::one_way::drop_rise(body, rise, self.skin());
        let walk = across(wish.walk) * self.length;
        let library = self.library_controller();
        let mut hits = Vec::new();
        let (moved, ground) = with_queries(world, body, |queries| {
            #[cfg(dim3)]
            {
                let support = before.ground.and_then(|e| world.collider_handle(e));
                self.travel_3d(
                    queries,
                    body,
                    (walk, rise),
                    &before,
                    support,
                    (&library, &mut hits),
                )
            }
            #[cfg(dim2)]
            self.travel(queries, body, (walk, rise), &before, (&library, &mut hits))
        });
        let (translation, state) = self.settle(world, (rise, speed), moved, ground);
        if let Some(moving) = world.bodies.get_mut(body.handle) {
            moving.set_next_kinematic_translation(body.pivot + translation);
        }
        let mass = self.controller.mass;
        if mass > 0.0 {
            let velocity = across(wish.walk) + Vector::Y * speed;
            push((&mut world.bodies, &world.colliders), &hits, velocity, mass);
        }
        state
    }

    /// Where the character gets to by the move, and the ground under it there.
    fn travel(
        &self,
        queries: &QueryPipeline,
        body: &Body,
        (walk, rise): (Vector, f32),
        before: &CharacterState,
        (library, hits): (&KinematicCharacterController, &mut Vec<CharacterCollision>),
    ) -> (Vector, Option<Ground>) {
        let shape = body.shape.as_ref();
        let wanted = walk + Vector::Y * rise;
        let moved = library
            .move_shape(self.length, queries, shape, &body.start, wanted, |hit| {
                hits.push(hit);
            })
            .translation;
        #[cfg(dim3)]
        if wanted == Vector::ZERO && moved.y < 0.0 {
            // The library pushes a character at rest out of what it is in, by the shortest way.
            // Out of a mesh that is down when the character is deep in it.
            let ground = sunk_in(queries, (shape, &body.start), self.skin());
            if let Some(ground) = ground.filter(|ground| self.walkable(ground.normal)) {
                return (Vector::ZERO, Some(ground));
            }
        }
        if let Some(climbed) = self.climb(queries, body, (across(walk), rise), before, moved) {
            return climbed;
        }
        let pose = body.moved(moved);
        let ground = self
            .reach(before, rise)
            .and_then(|reach| ground_under(queries, (shape, &pose), self.skin(), reach));
        (moved, ground)
    }

    /// The move onto a step, when a character that walks on the ground was stopped and
    /// gets further that way. The character stands on the step after it.
    fn climb(
        &self,
        queries: &QueryPipeline,
        body: &Body,
        (walk, rise): (Vector, f32),
        before: &CharacterState,
        moved: Vector,
    ) -> Option<(Vector, Option<Ground>)> {
        let height = self.controller.max_step_height;
        if !before.grounded || rise != 0.0 || height <= 0.0 {
            return None;
        }
        let progress = |translation: Vector| across(translation).dot(walk);
        let wanted = walk.length_squared();
        if wanted <= 0.0 || progress(moved) >= 0.99 * wanted {
            return None;
        }
        let start = (body.shape.as_ref(), &body.start);
        let (translation, mut ground) = step_up(queries, start, walk, height, self.skin())?;
        if !self.walkable(ground.normal) || progress(translation) <= progress(moved) {
            return None;
        }
        // The step up put the character onto the ground already.
        ground.distance = 0.0;
        Some((translation, Some(ground)))
    }

    /// The rise along Y in this step and the vertical speed after it, from gravity and a jump.
    fn vertical(&self, wish: CharacterMotion, before: &CharacterState) -> (f32, f32) {
        let mut speed = before.vertical_speed;
        if before.grounded && speed < 0.0 {
            speed = 0.0;
        }
        if wish.jump && before.grounded {
            speed = (2.0 * -self.gravity * self.controller.jump_height.max(0.0))
                .max(0.0)
                .sqrt();
        }
        if before.grounded && speed <= 0.0 {
            // The ground holds the character; it follows the ground by the snap.
            return (0.0, 0.0);
        }
        // The exact path under constant gravity, so the top of a jump does not depend on
        // the length of the step.
        let rise = (speed + 0.5 * self.gravity * self.length) * self.length;
        (rise, speed + self.gravity * self.length)
    }

    /// How far down to look for ground after the move. `None` while the character rises.
    fn reach(&self, before: &CharacterState, rise: f32) -> Option<f32> {
        if rise > 0.0 {
            return None;
        }
        let snap = if before.grounded {
            self.controller.snap_to_ground.max(0.0)
        } else {
            0.0
        };
        Some(snap.max(GROUND_REACH))
    }

    /// The translation of the step and the state after it: on ground that the character
    /// can stand on it goes down onto it, and elsewhere it keeps falling or rising.
    fn settle(
        &self,
        world: &PhysicsWorld,
        (rise, speed): (f32, f32),
        moved: Vector,
        ground: Option<Ground>,
    ) -> (Vector, CharacterState) {
        let mut translation = moved;
        let mut state = CharacterState::default();
        match ground {
            Some(ground) if self.walkable(ground.normal) => {
                // A character at rest does not move by the rounding of the queries.
                if ground.distance.abs() > SETTLED {
                    translation.y -= ground.distance;
                }
                state.grounded = true;
                state.ground = world.collider_entity(ground.collider);
            }
            Some(_) => {
                state.sliding = true;
                state.vertical_speed = self.blocked(rise, moved.y, speed);
            }
            None => state.vertical_speed = self.blocked(rise, moved.y, speed),
        }
        state.velocity = translation / self.length;
        (translation, state)
    }

    /// The vertical speed after a move that rose by `moved` of the `rise` it wanted.
    fn blocked(&self, rise: f32, moved: f32, speed: f32) -> f32 {
        if rise > 0.0 && moved < 0.5 * rise {
            // A ceiling stops the jump.
            return 0.0;
        }
        if rise < 0.0 && moved > 0.1 * rise {
            // Something under the character holds it. On a slope that it slides down the
            // speed stays: the slope turns the fall into a slide, as without friction.
            return 0.0;
        }
        speed
    }

    /// Whether the character can stand on ground with this normal.
    fn walkable(&self, normal: Vector) -> bool {
        let limit = self
            .controller
            .max_slope_degrees
            .clamp(0.0, 90.0)
            .to_radians();
        // The cosine of the engine, not of the machine: the same answer on every machine.
        let (_, cosine) = crate::exact::sin_cos(limit);
        normal.dot(Vector::Y) >= cosine - 1.0e-4
    }

    fn skin(&self) -> f32 {
        self.controller.skin.max(MIN_SKIN)
    }

    /// The controller of the library, with the settings of the component.
    fn library_controller(&self) -> KinematicCharacterController {
        let slope = self
            .controller
            .max_slope_degrees
            .clamp(0.0, 90.0)
            .to_radians();
        KinematicCharacterController {
            up: Vector::Y,
            offset: CharacterLength::Absolute(self.skin()),
            slide: true,
            // The system climbs steps on its own (`stairs.rs`).
            autostep: None,
            max_slope_climb_angle: slope,
            min_slope_slide_angle: slope,
            // The system snaps on its own, only onto ground the character can stand on.
            snap_to_ground: None,
            ..KinematicCharacterController::default()
        }
    }
}

/// Runs `with` on the queries of a character over the colliders of the world. In 2D they
/// see a one-way collider only where it holds the character (`crate::one_way`).
fn with_queries<R>(world: &PhysicsWorld, body: &Body, with: impl FnOnce(&QueryPipeline) -> R) -> R {
    #[cfg(dim2)]
    let holds = crate::one_way::Holds::character(world, body);
    #[cfg(dim2)]
    let admits = |handle, collider: &_| holds.admits(handle, collider);
    #[cfg(dim2)]
    let filter = body.filter().predicate(&admits);
    #[cfg(dim3)]
    let filter = body.filter();
    let queries = world.broad_phase.as_query_pipeline(
        &crate::cast::DISPATCHER,
        &world.bodies,
        &world.colliders,
        filter,
    );
    with(&queries)
}
