//! The whole lap: the ground closes on itself, a clean lap takes the time that was asked
//! for, and the same driving gives the same lap.

use glam::Quat;
use kart_track::driving::Controls;
use kart_track::sim::Sim;
use kart_track::{kart, track};
use vibe_engine::physics::{ColliderShape, QueryFilter};

/// Half the width of the kart over its rear tyres, in metres.
const HALF_WIDTH: f64 = 0.8;

/// The bits of where the kart is, as one number: for two runs, or two machines, to compare.
fn bits(sim: &Sim) -> u64 {
    let transform = sim.transform();
    let (place, turn) = (transform.position, transform.rotation);
    let numbers = [place.x, place.y, place.z, turn.x, turn.y, turn.z, turn.w];
    let mix =
        |sum: u64, number: &f32| (sum ^ u64::from(number.to_bits())).wrapping_mul(0x0100_0000_01b3);
    numbers.iter().fold(0xcbf2_9ce4_8422_2325, mix)
}

/// Twenty seconds from the grid with the driver that follows the middle of the track.
fn after_twenty_seconds() -> u64 {
    let mut sim = Sim::on_track(3.0);
    for _ in 0..1200 {
        sim.step_with_autopilot();
    }
    bits(&sim)
}

#[test]
fn the_same_driving_gives_the_same_place_bit_for_bit() {
    let first = after_twenty_seconds();
    println!("after 20 s the kart is at {first:#018x}");
    assert_eq!(first, after_twenty_seconds());
}

#[test]
fn a_tyre_rolls_over_the_start_line_without_a_step() {
    let mut sim = Sim::on_track(3.0);
    // A cast finds the ground from the step after the one in which it was made.
    sim.step(Controls::default(), true);
    let road = track::road();
    let tyre = ColliderShape::Sphere { radius: kart::TYRE };
    let filter = QueryFilter::new();
    // Every centimetre along 6 m of road, 2 m to the right of its middle: how far the tyre
    // comes down, and the most that this changes from one centimetre to the next.
    let along = |middle: f64| {
        let (mut most, mut step, mut before) = (0.0_f32, 0.0_f32, None::<f32>);
        for at in -300..=300 {
            let frame = road.frame(middle + f64::from(at) * 0.01);
            let over = (frame.centre + frame.right * 2.0 + frame.up * 1.0).as_vec3();
            let down = -frame.up.as_vec3();
            let hit = sim
                .physics()
                .shape_cast(&tyre, over, Quat::IDENTITY, down, 3.0, &filter);
            let way = hit.expect("the deck is under the tyre").distance;
            most = most.max((way - (1.0 - kart::TYRE)).abs());
            step = step.max(before.map_or(0.0, |before| (way - before).abs()));
            before = Some(way);
        }
        (most * 1000.0, step * 1000.0)
    };
    let (at_line, step_at_line) = along(0.0);
    let (elsewhere, step_elsewhere) = along(720.0);
    println!(
        "over the start line the tyre is within {at_line:.2} mm of the road and moves by {step_at_line:.3} mm in a centimetre; half a lap away {elsewhere:.2} mm and {step_elsewhere:.3} mm"
    );
    // The tyre is where the line of the road says, within a millimetre.
    assert!(at_line < 1.0, "{at_line} mm from the road");
    // No step: the line is driven over like any other place of the road.
    assert!(step_at_line < 0.2, "{step_at_line} mm in a centimetre");
    assert!(step_at_line <= step_elsewhere * 1.5 + 0.02);
}

#[test]
fn a_clean_lap_on_the_middle_of_the_track_takes_60_to_90_seconds() {
    let mut sim = Sim::on_track(3.0);
    let road = track::road();
    let (mut steps, mut started) = (0_u32, None);
    // The least room between a wheel and the edge of the deck, the largest angle between
    // the nose and the way of the kart, and the slowest that it was after the start.
    let (mut room, mut slip, mut slowest) = (f64::MAX, 0.0_f32, f32::MAX);
    let mut at_speed = false;
    let lap = loop {
        let ended = sim.step_with_autopilot();
        steps += 1;
        let station = sim.station.expect("the kart is on the road");
        if started.is_none() && station < 100.0 {
            started = Some(steps);
        }
        let place = road.place_of(sim.transform().position.as_dvec3(), Some((station, 20.0)));
        room = room.min(road.width_at(station) * 0.5 - place.right.abs() - HALF_WIDTH);
        if started.is_some() {
            slip = slip.max(sim.body_slip().abs());
        }
        // The slowest bend, not the start: from where the kart is up to speed.
        at_speed |= sim.speed() > 20.0;
        if at_speed {
            slowest = slowest.min(sim.speed());
        }
        if ended {
            break (steps - started.expect("the lap began")) as f32 / 60.0;
        }
        assert!(
            steps < 60 * 150,
            "no lap in 150 s; the kart is at station {station:.0}"
        );
    };
    println!(
        "a lap on the middle of the track: {lap:.2} s; never nearer than {room:.2} m to the edge, never under {slowest:.1} m/s, the nose never more than {slip:.1} degrees off its way"
    );
    assert!((60.0..=90.0).contains(&lap), "{lap} s");
    assert!(room > 0.0, "a wheel left the deck by {} m", -room);
    assert!(slip < 5.0, "the kart slid: {slip} degrees");
}

/// The seconds in each of the two stretches that are timed, and the fastest and the
/// largest pull to the side in them, for the driver that follows the middle of the track.
fn through_the_bends(drifts: bool) -> [(f32, f32); 2] {
    let mut sim = Sim::on_track(3.0);
    if drifts {
        sim.drifts = track::DRIFT_BENDS.to_vec();
    }
    let mut seen = [(0.0_f32, f32::MAX); 2];
    for _ in 0..60 * 40 {
        sim.step_with_autopilot();
        let station = sim.station.expect("the kart is on the road");
        for (seen, (from, to)) in seen.iter_mut().zip(track::TIMED) {
            if (from..to).contains(&station) {
                seen.0 += 1.0 / 60.0;
                seen.1 = seen.1.min(sim.speed());
            }
        }
        if (440.0..1000.0).contains(&station) {
            break;
        }
    }
    seen
}

#[test]
fn a_drift_is_faster_through_the_tight_bend_than_grip() {
    let [tight, wide] = through_the_bends(false);
    let [tight_in_drift, wide_in_drift] = through_the_bends(true);
    println!(
        "stations 195 to 265: {:.2} s by grip (slowest {:.1} m/s), {:.2} s in a drift (slowest {:.1} m/s)",
        tight.0, tight.1, tight_in_drift.0, tight_in_drift.1
    );
    println!(
        "stations 340 to 430: {:.2} s by grip (slowest {:.1} m/s), {:.2} s in a drift (slowest {:.1} m/s)",
        wide.0, wide.1, wide_in_drift.0, wide_in_drift.1
    );
    // The tight bend asks a kart on grip to slow down; a drift holds more speed through it.
    assert!(tight.0 - tight_in_drift.0 > 0.2);
    // The wide bend holds the full 22 m/s by grip on the middle of the track, so a drift
    // has nothing to win there. It must not lose either.
    assert!(wide_in_drift.0 <= wide.0 + 0.05);
}

#[test]
fn the_deck_of_the_track_has_the_lanes_of_the_engine() {
    let swept = track::road().sweep(&track::section(), 2.0, track::GROUND_ROWS);
    // 2,880 rows of 14 lanes of two triangles: the track is 14 m wide at its widest, and
    // the program gives the sweep a deck of one piece.
    let deck = &swept.ground[&track::surface::DECK];
    assert_eq!(deck.indices.len(), 2_880 * 14 * 2);
}
