//! The stops are the ordered children of the route, in world space (REQ-DEMO-009).

use vibe_engine::advanced::serde::{Deserialize, Serialize};
use vibe_engine::ecs::EventWriter;
use vibe_engine::prelude::*;
use vibe_engine::scene::EntityRef;

/// A position-driven platform that retraces its route from the last stop.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct MovingPlatform {
    /// Parent of the stops, in travel order.
    pub stops: Option<EntityRef>,
    /// Travel speed in metres per second.
    pub speed: f32,
    /// Seconds to spend at each stop, including the first.
    pub wait: f32,
    #[serde(skip)]
    trip: Trip,
}

impl Default for MovingPlatform {
    fn default() -> Self {
        Self {
            stops: None,
            speed: 1.,
            wait: 2.,
            trip: Trip::default(),
        }
    }
}
component!(MovingPlatform);

#[derive(Clone, Debug, Default)]
struct Trip {
    from: usize,
    back: bool,
    elapsed: f64,
    travelling: bool,
}

/// Sent on the first step away from a stop, for the sound of the platform.
#[derive(Clone, Copy, Debug)]
pub struct PlatformDeparted {
    /// The moving body.
    pub platform: Entity,
    /// The stop it just left.
    pub stop: Entity,
}
event!(PlatformDeparted);

impl MovingPlatform {
    fn advance(&mut self, stops: &[(Entity, Vec3)], dt: f32) -> Option<(Vec3, Option<Entity>)> {
        let trip = &mut self.trip;
        let &(stop, start) = stops.get(trip.from)?;
        let next = if trip.back {
            trip.from.checked_sub(1)?
        } else {
            trip.from + 1
        };
        let end = stops.get(next)?.1;
        let length = start.distance(end);
        if !(length > 0. && self.speed > 0. && self.wait >= 0. && dt > 0.) {
            return None;
        }
        if !trip.travelling && trip.elapsed + f64::from(dt) * 0.5 < f64::from(self.wait) {
            trip.elapsed += f64::from(dt);
            return Some((start, None));
        }
        let departure = (!trip.travelling).then_some(stop);
        if departure.is_some() {
            trip.elapsed = 0.;
            trip.travelling = true;
        }
        trip.elapsed += f64::from(dt);
        let distance = (trip.elapsed * f64::from(self.speed)) as f32;
        // Whole steps can fall a fraction of a micrometre short at 60 Hz.
        if distance + 1e-6 < length {
            return Some((start.lerp(end, distance / length), departure));
        }
        trip.from = next;
        trip.back = next + 1 == stops.len() || (trip.back && next != 0);
        trip.elapsed = 0.;
        trip.travelling = false;
        Some((end, departure))
    }
}

// Read the local transforms on the very first step too, before propagation.
type Route<'a> = (&'a Transform, Option<&'a Parent>);
fn world(places: &Query<Route<'static>, Without<MovingPlatform>>, entity: Entity) -> Option<Mat4> {
    let (at, mut parent) = places.get(entity)?;
    let mut result = at.to_matrix();
    while let Some(above) = parent {
        let (place, next) = places.get(above.0)?;
        result = place.to_matrix() * result;
        parent = next;
    }
    Some(result)
}

pub(crate) fn travel(
    mode: Res<crate::mode::Mode>,
    time: Res<Time>,
    mut decks: Query<(
        Entity,
        &mut MovingPlatform,
        &mut Transform,
        Option<&Parent>,
        &RigidBodyType,
        &Collider,
    )>,
    routes: Query<&Children>,
    places: Query<Route<'static>, Without<MovingPlatform>>,
    mut events: EventWriter<PlatformDeparted>,
) {
    if !mode.plays() {
        return;
    }
    for (platform, mut deck, mut at, parent, body, collider) in decks.iter_mut() {
        if *body != RigidBodyType::KinematicPositionBased || collider.sensor {
            continue;
        }
        let Some(children) = deck.stops.and_then(|route| routes.get(route.entity())) else {
            continue;
        };
        let stops: Option<Vec<_>> = children
            .iter()
            .map(|&id| Some((id, world(&places, id)?.transform_point3(Vec3::ZERO))))
            .collect();
        let Some(stops) = stops else { continue };
        let Some((point, departure)) = deck.advance(&stops, time.delta_secs()) else {
            continue;
        };
        let local = parent
            .and_then(|p| world(&places, p.0))
            .map_or(point, |m| m.inverse().transform_point3(point));
        if at.position != local {
            at.position = local;
        }
        if let Some(stop) = departure {
            events.send(PlatformDeparted { platform, stop });
        }
    }
}
