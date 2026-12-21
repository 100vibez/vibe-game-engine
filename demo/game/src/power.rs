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

/// Seconds elapsed since power came on. This also marks an initialized lamp.
pub(crate) struct LampTimer(f64);
vibe_engine::component!(LampTimer);

/// Runs at startup and after requests for scenes in Input, before the first
/// picture even in a frame with no fixed step.
pub(crate) fn start_dark(
    mut commands: Commands,
    lamps: Query<Entity, (With<PoweredLight>, Without<LampTimer>)>,
) {
    for entity in lamps.iter() {
        commands.start_inactive(entity);
        commands.insert(entity, LampTimer(0.0));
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

/// Keep the warning local to this consumer for its lifetime in the scene.
pub(crate) struct MissingLever;
vibe_engine::component!(MissingLever);

pub(crate) fn has_power(
    consumer: Entity,
    target: Entity,
    levers: &Query<&Lever>,
    warned: &Query<&MissingLever>,
    commands: &mut Commands,
) -> bool {
    if let Some(lever) = levers.get(target) {
        return lever.powered;
    }
    if warned.get(consumer).is_none() {
        log::warn!("Power connection on {consumer:?} points to {target:?} without a Lever");
        commands.insert(consumer, MissingLever);
    }
    false
}

/// Advance before Use so the step of the lever itself is time zero.
pub(crate) fn light_lamps(
    mode: Res<crate::mode::Mode>,
    time: Res<Time>,
    mut commands: Commands,
    levers: Query<&Lever>,
    warned: Query<&MissingLever>,
    mut lamps: Query<(Entity, &mut PoweredLight, &mut LampTimer)>,
    places: Query<(&Transform, Option<&Parent>)>,
    mut lit: EventWriter<LampLit>,
) {
    if !mode.plays() {
        return;
    }
    let seconds = step_seconds(time.delta());
    for (entity, mut lamp, mut timer) in lamps.iter_mut() {
        if lamp.lit || !has_power(entity, lamp.lever.entity(), &levers, &warned, &mut commands) {
            continue;
        }
        timer.0 += seconds;
        if (timer.0 as f32) < lamp.delay {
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

/// Recover an integer rate only within the nanosecond lost to Duration.
/// Other steps retain their actual length, including changes while waiting.
fn step_seconds(step: Duration) -> f64 {
    let seconds = step.as_secs_f64();
    let rate = seconds.recip().round();
    if rate > 0.0 && (seconds - rate.recip()).abs() < 1e-9 {
        return rate.recip();
    }
    seconds
}
