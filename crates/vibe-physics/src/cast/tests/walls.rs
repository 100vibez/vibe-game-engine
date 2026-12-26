//! The casts with which a character moves (REQ-PHYS-020, criterion 9).

use super::*;

/// How a set of moves goes, in metres: along the wall, and into it.
type Move = (f32, f32);

/// Straight into the wall, along it with a slight lean, and moves of up to 5 m.
const MOVES: [Move; 12] = [
    (0.05, 0.05),
    (0.45, 0.05),
    (0.05, 0.001),
    (0.45, 0.001),
    (0.07, 0.005),
    (0.45, 0.005),
    (0.3, 0.001),
    (0.6, 0.05),
    (1.0, 0.05),
    (2.0, 0.05),
    (5.0, 0.05),
    (0.0, 0.07),
];

/// A character at a wall keeps 0.02 m, starts within half a millimetre of that, and moves
/// into the wall. No cast misses the wall, and none lets it go more than a millimetre too far.
fn no_cast_misses(half: f32, moves: &[Move], casts: usize) {
    for (ground_name, ground) in &grounds(half) {
        for (name, shape, depth) in &shapes() {
            let depth = depth(DVec3::NEG_Y);
            let mut numbers = Numbers(5);
            for way in moves {
                let case = format!("{} m {ground_name} {name} {way:?}", 2.0 * half);
                let cast = |_| too_far((half, ground), (&**shape, depth), *way, &mut numbers);
                let casts = (0..casts).map(cast);
                let most = casts.map(|far| far.unwrap_or_else(|| panic!("{case}: missed")));
                let most = most.fold(f64::NEG_INFINITY, f64::max);
                assert!(most <= 0.001, "{case}: {most} m");
            }
        }
    }
}

/// How much deeper than its skin a cast lets a shape go, from the next place. `None` when it
/// misses the wall.
fn too_far(
    (half, ground): (f32, &Ground),
    (shape, depth): (&dyn Shape, f64),
    (along, into): Move,
    numbers: &mut Numbers,
) -> Option<f64> {
    // The move ends over the wall too.
    let inside = half - 0.95;
    let place = [
        numbers.next(-inside, (inside - along).max(-inside)),
        numbers.next(-inside, inside),
    ];
    let height = ground.top + depth as f32 + 0.02 + numbers.next(-0.0005, 0.0005);
    let gap = f64::from(height) - f64::from(ground.top) - depth - f64::from(0.02_f32);
    // A move that does not come as near as the skin meets nothing.
    let into = into + gap.max(0.0) as f32;
    let options = ShapeCastOptions {
        max_time_of_impact: 1.0,
        target_distance: 0.02,
        stop_at_penetration: false,
        compute_impact_geometry_on_penetration: true,
    };
    let to = Vec3::new(along, -into, 0.0);
    let pose = Pose::from_translation(Vec3::new(place[0], height, place[1]));
    let hit = DISPATCHER.cast_shapes(&pose, to, &*ground.shape, shape, options);
    let hit = hit.expect("a pair that the library knows")?;
    Some(f64::from(hit.time_of_impact) * f64::from(into) - gap.max(0.0))
}

/// With the library alone 1,000 to 1,600 of 6,000 moves of 1 mm into a wall of 100 m miss it.
#[test]
fn req_phys_020_no_cast_of_a_character_misses_a_large_wall() {
    no_cast_misses(50.0, &MOVES, 800);
}

#[test]
fn req_phys_020_no_cast_of_a_character_misses_a_wall_of_6_to_16_metres() {
    for half in [3.0, 4.0, 6.0, 8.0] {
        no_cast_misses(half, &MOVES, 200);
    }
}

/// Slides that go down by half a millimetre to 2 cm. With the library alone a tenth to four
/// tenths of them find nothing.
#[test]
fn req_phys_020_no_slide_over_a_floor_of_a_kilometre_misses_it() {
    let lengths = [0.05, 0.3, 1.0, 3.0];
    let moves = lengths.map(|along| [0.0005, 0.005, 0.02].map(|into| (along, into)));
    no_cast_misses(500.0, moves.as_flattened(), 400);
}
