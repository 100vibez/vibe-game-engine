//! The red light of the two tail lamps on the road behind the car.

use vibe_engine::core::Parent;
use vibe_engine::ecs::{Entity, World};
use vibe_engine::prelude::*;

use super::knob;

/// Where the two tail lamps are, from the root of the drawn car, whose nose is along +Z:
/// a hand behind the rear face, so that the light falls on the road and not into the body.
const TAIL_LAMPS: [Vec3; 2] = [Vec3::new(-0.74, 0.65, -2.02), Vec3::new(0.74, 0.65, -2.02)];

/// Hangs a red light at each tail lamp of the car `car`, the root that the scenery made,
/// when `COPPER_LOOK_TAIL_LIGHTS=1` asks for them. They are left out otherwise: a light that
/// moves in every frame makes the engine draw the boxes of `mirror_the_grove` again for
/// the whole drive, which cost 0.4 to 1 ms a frame. The red return on the wet film is the
/// mirror image of the glowing lamps, and that stays.
pub fn light_tail_lamps(world: &mut World, car: Entity) {
    if knob("TAIL_LIGHTS", 0.0) <= 0.0 {
        return;
    }
    for place in TAIL_LAMPS {
        world.spawn((
            Name::new("Tail lamp light"),
            Parent(car),
            Transform::from_position(place),
            tail_light(knob("BRAKE", 0.0)),
            // Not from the seat: there they would only glint in the inside mirror.
            crate::scenery::CarView::Outside,
        ));
    }
}

/// The light of a tail lamp on the road behind the car, in candela, for its red return on
/// the wet surface. It sits at the lamp. `brake` from 0 (running) to 1.
pub fn tail_light(brake: f32) -> PointLight {
    PointLight::new(Vec3::new(1.0, 0.07, 0.03), 5.0)
        .with_intensity(knob("LAMP", 40.0) + 120.0 * brake.clamp(0.0, 1.0))
}
