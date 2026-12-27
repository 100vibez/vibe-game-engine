//! The kart drives by the numbers of its build sheet.

use kart_track::driving::{Controls, SLOW_DOWN, SPEED_UP, TOP_SPEED};
use kart_track::sim::Sim;
use vibe_engine::physics::VehicleState;

const FULL_THROTTLE: Controls = Controls {
    steer: 0.0,
    throttle: 1.0,
    brake: 0.0,
    drift: false,
};
const FULL_BRAKE: Controls = Controls {
    steer: 0.0,
    throttle: 0.0,
    brake: 1.0,
    drift: false,
};

fn drive(sim: &mut Sim, controls: Controls, steps: u32) {
    for _ in 0..steps {
        sim.step(controls, true);
    }
}

#[test]
fn the_kart_speeds_up_at_7_metres_per_second_squared() {
    let mut sim = Sim::on_flat();
    drive(&mut sim, Controls::default(), 30);
    drive(&mut sim, FULL_THROTTLE, 120);
    let wanted = SPEED_UP * 2.0;
    assert!(
        (sim.speed() - wanted).abs() < 0.02 * wanted,
        "{} m/s after 2 s",
        sim.speed()
    );
}

#[test]
fn the_kart_reaches_22_metres_per_second_and_stays_there() {
    let mut sim = Sim::on_flat();
    drive(&mut sim, FULL_THROTTLE, 600);
    for _ in 0..600 {
        sim.step(FULL_THROTTLE, true);
        assert!((sim.speed() - TOP_SPEED).abs() < 0.1, "{} m/s", sim.speed());
    }
}

#[test]
fn the_kart_slows_down_at_10_metres_per_second_squared_and_stops() {
    let mut sim = Sim::on_flat();
    drive(&mut sim, FULL_THROTTLE, 600);
    let before = sim.speed();
    drive(&mut sim, FULL_BRAKE, 60);
    let lost = before - sim.speed();
    assert!(
        (lost - SLOW_DOWN).abs() < 0.02 * SLOW_DOWN,
        "{lost} m/s in a second"
    );
    drive(&mut sim, FULL_BRAKE, 120);
    assert!(sim.speed().abs() < 1.0e-3, "{} m/s", sim.speed());
}

#[test]
fn without_throttle_the_kart_slows_by_itself_and_does_not_go_back() {
    let mut sim = Sim::on_flat();
    drive(&mut sim, FULL_THROTTLE, 300);
    let before = sim.speed();
    drive(&mut sim, Controls::default(), 60);
    let lost = before - sim.speed();
    assert!((lost - 1.6).abs() < 0.05, "{lost} m/s in a second");
    drive(&mut sim, Controls::default(), 1200);
    assert!(sim.speed().abs() < 1.0e-3, "{} m/s", sim.speed());
}

/// Full throttle for three seconds, then full steering to the left, then the drift button.
fn into_a_drift_to_the_left(sim: &mut Sim) -> Controls {
    drive(sim, FULL_THROTTLE, 180);
    let left = Controls {
        steer: 1.0,
        ..FULL_THROTTLE
    };
    drive(sim, left, 20);
    let drift = Controls {
        drift: true,
        ..left
    };
    drive(sim, drift, 90);
    left
}

#[test]
fn a_drift_goes_around_the_circle_of_the_sheet_on_four_wheels() {
    let mut sim = Sim::on_flat();
    into_a_drift_to_the_left(&mut sim);
    assert_eq!(sim.driver.drift, 1.0);
    // At full steering the pull to the side is 18.5 m/s2: a circle of 26.2 m at 22 m/s.
    let speed = sim.velocity().length();
    let radius = speed / sim.yaw_rate();
    let wanted = (speed * speed / 18.5).max(6.0);
    println!("drift: {speed:.1} m/s on a circle of {radius:.1} m ({wanted:.1} m asked)");
    assert!((radius / wanted - 1.0).abs() < 0.05, "{radius} m");
    // The body that drives keeps its nose along its way, and its wheels on the ground.
    assert!(sim.body_slip().abs() < 3.0, "{} degrees", sim.body_slip());
    let state = sim.app.world().get::<VehicleState>(sim.kart);
    let wheels = &state.expect("the kart has wheels").wheels;
    assert!(wheels
        .iter()
        .all(vibe_engine::physics::WheelState::is_grounded));
}

#[test]
fn a_drift_shows_the_tail_out_and_ends_with_its_button() {
    let mut sim = Sim::on_flat();
    let left = into_a_drift_to_the_left(&mut sim);
    // The nose is shown turned into the bend by 24 degrees at full steering.
    let shown = sim.driver.shown_slip.to_degrees();
    assert!((shown - 24.0).abs() < 0.01, "{shown} degrees");

    // Without the button the drift is over, and the nose is back in 0.24 s.
    drive(&mut sim, left, 1);
    assert_eq!(sim.driver.drift, 0.0);
    drive(&mut sim, left, 5);
    let shown = sim.driver.shown_slip.to_degrees();
    assert!((shown - 14.0).abs() < 0.01, "{shown} degrees after 0.1 s");
    drive(&mut sim, left, 9);
    assert_eq!(sim.driver.shown_slip, 0.0);
    // Then the tyres hold the kart by their own grip again: 1.55 times its weight.
    drive(&mut sim, left, 60);
    let state = sim.app.world().get::<VehicleState>(sim.kart);
    let wheels = &state.expect("the kart has wheels").wheels;
    let pull = wheels
        .iter()
        .map(|wheel| wheel.side_force)
        .sum::<f32>()
        .abs()
        / 190.0;
    assert!((pull - 1.55 * 9.81).abs() < 0.05, "{pull} m/s2 by grip");
}

#[test]
fn braking_ends_a_drift() {
    let mut sim = Sim::on_flat();
    drive(&mut sim, FULL_THROTTLE, 180);
    let drift = Controls {
        steer: -1.0,
        drift: true,
        ..FULL_THROTTLE
    };
    drive(
        &mut sim,
        Controls {
            drift: false,
            ..drift
        },
        20,
    );
    drive(&mut sim, drift, 30);
    assert_eq!(sim.driver.drift, -1.0);
    drive(
        &mut sim,
        Controls {
            brake: 1.0,
            ..drift
        },
        2,
    );
    assert_eq!(sim.driver.drift, 0.0);
}
