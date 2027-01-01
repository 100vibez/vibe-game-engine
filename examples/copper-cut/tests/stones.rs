//! The small stones at the foot of the rock: a car that is held into the rock slides along
//! it on its wheels. It rode up on the stones, with the lower edge of its body, and tipped.

use copper_cut::collision;
use copper_cut::driving::Controls;
use copper_cut::route;
use copper_cut::sim::Sim;
use vibe_engine::physics::Velocity;
use vibe_engine::prelude::*;

/// Full throttle and full steering to the right, into the rock.
const INTO: Controls = Controls {
    steer: -1.0,
    throttle: 1.0,
    brake: 0.0,
};
/// The most that a car leans that slides along the rock, in degrees.
const LEANS: f32 = 15.0;

/// How far the car leans from upright, in degrees.
fn lean(sim: &Sim) -> f32 {
    let up = sim.transform().rotation * Vec3::Y;
    up.angle_between(Vec3::Y).to_degrees()
}

#[test]
#[ignore = "needs the pack of Fern Weir, which is not in the repository: COPPER_ROUTE=<pack>"]
fn a_car_held_into_the_rock_stays_on_its_wheels() {
    let folder = route::folder().expect("COPPER_ROUTE names the folder of the pack");
    let route = route::read(&folder).expect("the route of the pack");
    let solids = collision::read(&collision::folder_of(&folder)).expect("its solid things");
    let mut sim = Sim::on_solids(&solids, route.start);
    sim.course = Some(route.course.clone());
    let mut tipped = Vec::new();
    // The stones of the right side of Fern Weir lie from 340 to 402 m. 50, 72 and 100 km/h.
    for begins in [340.0, 345.0, 350.0, 355.0, 360.0, 370.0] {
        for speed in [14.0, 20.0, 27.8] {
            sim.app.world_mut().insert(sim.car, route.recovery(begins));
            sim.app.world_mut().insert(sim.car, Velocity::default());
            sim.place = None;
            for _ in 0..60 {
                sim.step(Controls::default());
            }
            sim.launch(speed);
            let mut most = 0.0_f32;
            for _ in 0..360 {
                sim.step(INTO);
                most = most.max(lean(&sim));
            }
            let end = (lean(&sim), sim.surveyed());
            let told = format!(
                "from {begins} at {speed} m/s: leans {most:.0} degrees at most, {:.0} at the end, at {:.0}",
                end.0, end.1
            );
            println!("{told}");
            if most > LEANS {
                tipped.push(told);
            }
        }
    }
    assert!(tipped.is_empty(), "{tipped:#?}");
}
