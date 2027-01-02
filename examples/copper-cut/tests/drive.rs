//! The car on its road, without a window: what a person at the wheel would find.

use copper_cut::car::MASS;
use copper_cut::driving::Controls;
use copper_cut::gearbox::Gear;
use copper_cut::sim::Sim;

const FULL: Controls = Controls {
    steer: 0.0,
    throttle: 1.0,
    brake: 0.0,
};
const BRAKE: Controls = Controls {
    steer: 0.0,
    throttle: 0.0,
    brake: 1.0,
};

#[test]
fn the_car_stands_at_the_start_until_the_pedal() {
    // Put at 2.5 m as the survey has it, 8 cm over the road, on a road that climbs.
    let mut sim = Sim::on_road(2.5);
    for _ in 0..120 {
        sim.step(Controls::default());
    }
    let settled = sim.transform().position;
    for _ in 0..180 {
        sim.step(Controls::default());
    }
    // Three seconds later it has not rolled a centimetre.
    let moved = sim.transform().position.distance(settled);
    assert!(moved < 0.01, "it moved {moved} m");
    assert!(sim.speed().abs() < 0.01);
    // It stands on all four wheels, with its weight on them: 43% at the front.
    let loads = sim.loads();
    let all: f32 = loads.iter().sum();
    assert!((all / (MASS * 9.81) - 1.0).abs() < 0.02, "{loads:?}");
    assert!(loads.iter().all(|load| *load > 2500.0), "{loads:?}");
    // In the right lane, 1.65 m from the middle.
    let (_, right) = sim.place.expect("the car is on the road");
    assert!((right - 1.65).abs() < 0.03, "{right}");
    assert!((sim.surveyed() - 2.5).abs() < 0.3, "{}", sim.surveyed());
}

#[test]
fn a_launch_on_dry_level_road_takes_about_four_seconds_to_100_kmh() {
    let mut sim = Sim::on_flat();
    for _ in 0..60 {
        sim.step(Controls::default());
    }
    let mut steps = 0;
    while sim.speed() < 100.0 / 3.6 && steps < 600 {
        sim.step(FULL);
        steps += 1;
    }
    let seconds = f64::from(steps) / 60.0;
    // The sheet: about 4 s, with the first change of gear in it.
    assert!((3.8..=4.6).contains(&seconds), "{seconds} s");
    assert_eq!(sim.driver.gearbox.gear, Gear::Forward(2));
    // It went straight: the two rear wheels drive alike.
    assert!(sim.transform().position.x.abs() < 0.05);
}

#[test]
fn full_braking_from_108_kmh_stops_the_car_in_about_45_m_and_it_stays() {
    let mut sim = Sim::on_flat();
    while sim.speed() < 30.0 {
        sim.step(FULL);
    }
    let from = sim.transform().position;
    let mut steps = 0;
    while sim.speed() > 0.6 && steps < 600 {
        sim.step(BRAKE);
        steps += 1;
    }
    let way = sim.transform().position.distance(from);
    // 10.5 m/s² from 30 m/s are 42.9 m and 2.9 s.
    assert!((41.0..=47.0).contains(&way), "{way} m");
    assert!(sim.transform().position.x.abs() < 0.2, "it stayed straight");
    // With the pedals released it stands.
    for _ in 0..120 {
        sim.step(Controls::default());
    }
    assert!(sim.speed().abs() < 0.02, "{}", sim.speed());
}

/// The car at a speed in m/s on level ground, and then with these controls until it stands,
/// for at most five seconds. Returns the seconds, the degrees that it turned, and the most
/// degrees between its nose and its way.
fn braked(from: f32, held: Controls) -> (f32, f32, f32) {
    let mut sim = Sim::on_flat();
    while sim.speed() < from {
        sim.step(FULL);
    }
    let (mut steps, mut turned, mut slides) = (0_u8, 0.0_f32, 0.0_f32);
    let mut nose = sim.transform().forward();
    while sim.velocity().length() > 0.6 && steps < 250 {
        sim.step(held);
        steps += 1;
        let (now, way) = (sim.transform().forward(), sim.velocity());
        turned += nose.angle_between(now).to_degrees();
        nose = now;
        if way.length() > 3.0 {
            slides = slides.max(way.angle_between(now).to_degrees());
        }
    }
    (f32::from(steps) / 60.0, turned, slides)
}

#[test]
fn the_brake_stops_the_car_with_the_wheel_hard_over_and_does_not_turn_it_around() {
    // #1699: from 90 km/h it still went 80 after four seconds.
    let (straight, ..) = braked(25.0, BRAKE);
    for steer in [0.5, 1.0] {
        let (seconds, turned, slides) = braked(25.0, Controls { steer, ..BRAKE });
        assert!(
            seconds < 1.35 * straight,
            "{seconds} s, straight {straight} s"
        );
        // It still goes round, with its nose nearly along its way.
        assert!((30.0..100.0).contains(&turned), "{turned} degrees");
        assert!(slides < 15.0, "{slides} degrees");
    }
}

#[test]
fn the_brake_at_a_standstill_drives_backwards_and_the_throttle_forwards_again() {
    let mut sim = Sim::on_flat();
    for _ in 0..180 {
        sim.step(BRAKE);
    }
    assert!(sim.speed() < -3.0 && sim.speed() > -6.5, "{}", sim.speed());
    assert_eq!(sim.driver.gearbox.gear, Gear::Reverse);
    for _ in 0..180 {
        sim.step(FULL);
    }
    assert!(sim.speed() > 5.0, "{}", sim.speed());
    assert_eq!(sim.driver.gearbox.gear, Gear::Forward(1));
}

/// What a proof run on the first 420 m was like.
#[derive(Debug, Default)]
struct Run {
    seconds: f64,
    /// The furthest that the car was from the middle of its lane, in metres, and where.
    off_lane: (f64, f64),
    /// The slowest and the fastest over the grate, from 114 m to 122 m.
    over_the_grate: (f32, f32),
    /// The fastest of the run, in m/s.
    fastest: f32,
    /// The steps with a wheel that carried nothing.
    in_the_air: u32,
}

fn proof_run(sim: &mut Sim) -> Run {
    let mut run = Run {
        over_the_grate: (f32::MAX, 0.0),
        ..Run::default()
    };
    let mut steps = 0;
    while sim.surveyed() < 420.0 && steps < 60 * 60 {
        sim.step_with_autopilot();
        steps += 1;
        let (surveyed, speed) = (sim.surveyed(), sim.speed());
        let off = (sim.place.map_or(0.0, |(_, right)| right) - 1.65).abs();
        if off > run.off_lane.0 {
            run.off_lane = (off, surveyed);
        }
        if (114.0..=122.0).contains(&surveyed) {
            run.over_the_grate = (
                run.over_the_grate.0.min(speed),
                run.over_the_grate.1.max(speed),
            );
        }
        run.fastest = run.fastest.max(speed);
        if steps > 60 && sim.loads().iter().any(|load| *load <= 0.0) {
            run.in_the_air += 1;
        }
    }
    run.seconds = f64::from(steps) / 60.0;
    run
}

#[test]
fn the_proof_run_drives_the_420_m_in_its_lane_and_stops_on_the_straight() {
    let mut sim = Sim::on_road(2.5);
    for _ in 0..60 {
        sim.step(Controls::default());
    }
    let run = proof_run(&mut sim);
    println!("{run:?}");
    // The sheet has about 28 s for the 420 m.
    assert!((24.0..=34.0).contains(&run.seconds), "{run:?}");
    // The lane is 3.3 m wide and the car 1.98 m: 0.66 m to each side.
    assert!(run.off_lane.0 < 0.6, "{run:?}");
    // 12 m/s steady over the grate, and never faster than the 21 m/s of the sheet.
    assert!(
        run.over_the_grate.0 > 10.5 && run.over_the_grate.1 < 13.5,
        "{run:?}"
    );
    assert!(run.fastest < 22.5, "{run:?}");
    assert_eq!(run.in_the_air, 0, "{run:?}");
    // After 420 m it stops on the straight, and stands.
    let mut steps = 0;
    while sim.speed() > 0.05 && steps < 60 * 20 {
        sim.step_with_autopilot();
        steps += 1;
    }
    for _ in 0..120 {
        sim.step_with_autopilot();
    }
    assert!(sim.speed().abs() < 0.05, "{}", sim.speed());
    assert!(
        (440.0..=470.0).contains(&sim.surveyed()),
        "{}",
        sim.surveyed()
    );
}

/// What the right wheels and the body did on a stretch: the lowest and the highest
/// travel of the front right wheel and height of the centre of the mass, and the lowest
/// and the highest load of the front right wheel.
#[derive(Debug, Clone, Copy)]
struct Dip {
    travel: (f32, f32),
    height: (f32, f32),
    load: (f32, f32),
    /// The nearest and the farthest that the middle of the car was to the right of the
    /// middle of the road.
    right: (f32, f32),
}

/// Drives from one station of the survey to another and reads the front right wheel.
///
/// The driver that follows the road cuts a bend by a hand or two. So the line that it is
/// given is moved, a little in every step, until the middle of the car is `lane` metres
/// right of the middle of the road.
fn read_dip(sim: &mut Sim, to: f64, lane: f64) -> Dip {
    let mut dip = Dip {
        travel: (f32::MAX, f32::MIN),
        height: (f32::MAX, f32::MIN),
        load: (f32::MAX, f32::MIN),
        right: (f32::MAX, f32::MIN),
    };
    let span =
        |range: &mut (f32, f32), value: f32| *range = (range.0.min(value), range.1.max(value));
    while sim.surveyed() < to {
        sim.step_with_autopilot();
        let pose = sim.transform();
        let centre = pose.position + pose.rotation * glam::Vec3::new(0.0, 0.46, 0.189);
        let course = sim.course.as_ref().expect("the car is on the road");
        let place = course
            .road
            .place_of(centre.as_dvec3(), sim.place.map(|place| (place.0, 20.0)));
        span(&mut dip.travel, sim.travel()[1]);
        span(&mut dip.height, place.height as f32);
        span(&mut dip.load, sim.loads()[1]);
        span(&mut dip.right, place.right as f32);
        let off = lane - place.right;
        if off.abs() < 0.3 {
            sim.line.0 = (sim.line.0 + 0.01 * off).clamp(lane - 0.3, lane + 0.3);
        }
    }
    dip
}

/// Drives over the bed of the gutter at 12 m/s with the middle of the car `lane` metres
/// right of the middle of the road, and reads the front right wheel before the bed
/// (20 m to 24 m), on it (to 55 m) and after it (to 70 m).
fn pass_over_the_bed(lane: f64) -> (Sim, [Dip; 3]) {
    let mut sim = Sim::on_road_at(4.0, lane);
    sim.line = (lane, Some(12.0));
    read_dip(&mut sim, 20.0, lane);
    let dips = [24.0, 55.0, 70.0].map(|to| read_dip(&mut sim, to, lane));
    println!(
        "{lane} m right: before {:?}\non the bed {:?}\nafter {:?}",
        dips[0], dips[1], dips[2]
    );
    (sim, dips)
}

/// The load of a front wheel of the standing car, in N: 43% of 1,425 kg on two wheels.
const FRONT_AT_REST: f32 = 3006.0;

#[test]
fn at_12_m_s_the_right_wheels_beside_the_pools_ride_level() {
    // The right wheels 0.45 m inside the right edge of the asphalt: the middle of the car
    // 2.01 m right of the middle of the road. The pools of the gutter, from 24 m to 55 m,
    // are further out, and the bed keeps to the grade on this line.
    let (sim, [_, pools, after]) = pass_over_the_bed(2.01);
    assert!((sim.speed() - 12.0).abs() < 0.6, "{}", sim.speed());
    assert!((pools.right.0 - 2.01).abs() < 0.15 && (pools.right.1 - 2.01).abs() < 0.15);
    // The wheel stays within 5 mm of its rest and keeps its load.
    assert!(
        pools.travel.0 > -0.005 && pools.travel.1 < 0.005,
        "{pools:?}"
    );
    assert!(pools.load.0 > 0.9 * FRONT_AT_REST, "{pools:?}");
    assert!(pools.load.1 < 1.1 * FRONT_AT_REST, "{pools:?}");
    assert!(pools.height.1 - pools.height.0 < 0.005, "{pools:?}");
    assert!(after.load.0 > 0.9 * FRONT_AT_REST, "{after:?}");
}

#[test]
fn at_12_m_s_the_right_wheels_through_the_pools_drop_under_30_mm_without_a_blow() {
    // The right wheels through the pools themselves, which lie from 0.05 m to 0.25 m
    // inside the right edge and are 27 mm deep at most: five lines, a hand apart. What
    // the sheet of the road allows there at 12 m/s: the wheel drops 30 mm, the centre of
    // the mass 20 mm, the wheel is without load for a moment, and it lands without a
    // blow, which is taken here as less than twice the load of the standing car.
    for lane in [2.215, 2.265, 2.315, 2.365, 2.415] {
        let (sim, [_, pools, after]) = pass_over_the_bed(lane);
        assert!((sim.speed() - 12.0).abs() < 0.6, "{}", sim.speed());
        assert!((pools.right.0 - lane as f32).abs() < 0.15, "{pools:?}");
        assert!((pools.right.1 - lane as f32).abs() < 0.15, "{pools:?}");
        assert!(pools.travel.0 > -0.030, "{lane}: {pools:?}");
        assert!(pools.height.1 - pools.height.0 < 0.020, "{lane}: {pools:?}");
        assert!(pools.load.1 < 2.0 * FRONT_AT_REST, "{lane}: {pools:?}");
        // After the pools every wheel carries the car again.
        assert!(after.load.0 > 0.9 * FRONT_AT_REST, "{lane}: {after:?}");
        assert!(after.load.1 < 1.2 * FRONT_AT_REST, "{lane}: {after:?}");
    }
}
