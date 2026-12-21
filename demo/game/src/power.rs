//! One-way switches and the delay from a switch to each of its lamps.

use std::time::Duration;

use vibe_engine::ecs::EventWriter;
use vibe_engine::prelude::*;

use crate::{Lever, PoweredLight};

/// A lever supplied power for the first time, in the fixed step that handled Use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeverUsed {
    /// The switch the player reached.
    pub entity: Entity,
    /// Its world position in metres.
    pub position: Vec3,
}
vibe_engine::event!(LeverUsed);

/// A powered lamp reached its delay. Its branch appears in the next frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LampLit {
    /// The light entity, separate from the fixture.
    pub entity: Entity,
    /// Its world position in metres.
    pub position: Vec3,
}
vibe_engine::event!(LampLit);

/// Fixed steps elapsed since power came on. This also marks an initialized lamp.
pub(crate) struct LampTimer(u32);
vibe_engine::component!(LampTimer);

/// Runs at startup and after requests for scenes in Input, before the first
/// picture even in a frame with no fixed step.
pub(crate) fn start_dark(
    mut commands: Commands,
    lamps: Query<Entity, (With<PoweredLight>, Without<LampTimer>)>,
) {
    for entity in lamps.iter() {
        commands.start_inactive(entity);
        commands.insert(entity, LampTimer(0));
    }
}

/// Read the current hierarchy even when the branch is off and the last derived
/// transform predates this step.
pub(crate) fn position(mut entity: Entity, places: &Query<(&Transform, Option<&Parent>)>) -> Vec3 {
    let mut point = Vec3::ZERO;
    while let Some((local, parent)) = places.get(entity) {
        point = local.to_matrix().transform_point3(point);
        let Some(parent) = parent else { break };
        entity = parent.0;
    }
    point
}

/// Advance before Use so the step of the lever itself is time zero.
pub(crate) fn light_lamps(
    time: Res<Time>,
    mut commands: Commands,
    levers: Query<&Lever>,
    mut lamps: Query<(Entity, &mut PoweredLight, &mut LampTimer)>,
    places: Query<(&Transform, Option<&Parent>)>,
    mut lit: EventWriter<LampLit>,
) {
    for (entity, mut lamp, mut timer) in lamps.iter_mut() {
        if lamp.lit
            || levers
                .get(lamp.lever.entity())
                .is_none_or(|lever| !lever.powered)
        {
            continue;
        }
        timer.0 += 1;
        if elapsed(timer.0, time.delta()) < lamp.delay {
            continue;
        }
        lamp.lit = true;
        commands.set_active(entity, true);
        lit.send(LampLit {
            entity,
            position: position(entity, &places),
        });
    }
}

/// The default step is 1/60 s truncated to nanoseconds. Compare at the authored
/// precision so a delay of 0.1 s takes six steps.
fn elapsed(steps: u32, step: Duration) -> f32 {
    if step == Duration::from_secs(1) / 60 {
        return steps as f32 / 60.0;
    }
    (step * steps).as_secs_f32()
}
