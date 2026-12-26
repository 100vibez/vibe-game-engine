//! Casts onto the seams of a mesh, and onto the real edges and corners of a collider
//! (REQ-PHYS-018, criterion 7).

use super::truth::first_time;
use super::*;

/// A level mesh of squares of 1 m, two triangles each, 20 m wide.
pub(super) fn squares() -> Box<dyn Shape> {
    let corner = |index: u32| index as f32 - 10.0;
    let row = |z: u32| (0..=20).map(move |x| Vec3::new(corner(x), 0.0, corner(z)));
    let corners = (0..=20).flat_map(row).collect();
    let square = |place: u32| {
        let first = place / 20 * 21 + place % 20;
        [
            [first, first + 21, first + 1],
            [first + 1, first + 21, first + 22],
        ]
    };
    let mesh = TriMesh::new(corners, (0..400).flat_map(square).collect());
    Box::new(mesh.expect("a mesh"))
}

/// A shape comes down within 0.3 m of a seam, straight and up to 75 degrees from the normal.
/// The triangle beside the one it lands on does not stop it before: it may be stopped where the
/// plane of both is, and nowhere else. The normal is that of the plane.
#[test]
fn req_phys_018_a_cast_onto_a_seam_ends_where_one_onto_the_whole_side_does() {
    let two = |half| grounds(half)[1].1.shape.clone_dyn();
    let meshes = [
        ("100 m", 40.0, two(50.0)),
        ("1 km", 400.0, two(500.0)),
        ("1 m", 5.0, squares()),
    ];
    for (mesh_name, reach, mesh) in &meshes {
        for (name, shape, depth) in &shapes() {
            for degrees in [0.0_f32, 30.0, 60.0, 75.0] {
                let case = format!("{mesh_name} {name} {degrees}");
                let most = onto_a_seam(&case, (&**mesh, *reach), (&**shape, *depth), degrees);
                println!("{case}: {:.4}", most * 1000.0);
                assert!(most < 0.001, "{case}: {most} m");
            }
        }
    }
}

/// The largest error of casts to within 0.3 m of the line from corner to corner, which is a
/// seam of the mesh.
fn onto_a_seam(
    case: &str,
    (mesh, reach): (&dyn Shape, f32),
    (shape, depth): (&dyn Shape, Depth),
    degrees: f32,
) -> f64 {
    let mut numbers = Numbers(11);
    let mut most = 0.0_f64;
    for index in 0..400 {
        let length = [0.1, 1.0, 10.0, 100.0][index % 4];
        let turn = if index / 4 % 2 == 0 {
            Quat::IDENTITY
        } else {
            numbers.turn()
        };
        let (sin, cos) = degrees.to_radians().sin_cos();
        let angle = numbers.next(-3.0, 3.0);
        let to = Vec3::new(angle.cos() * sin, -cos, angle.sin() * sin);
        let along = numbers.next(-reach, reach);
        let place = Vec3::new(along + numbers.next(-0.3, 0.3), 0.0, along);
        let down = depth(turn.as_dquat().normalize().inverse() * DVec3::NEG_Y);
        let start = place + Vec3::Y * down as f32 - to * length;
        let truth = (DVec3::from(start).y - down) / -f64::from(to.y);
        let pose = Pose::from_parts(start, turn);
        let options = ShapeCastOptions::with_max_time_of_impact(length + 2.0);
        let hit = hit((&pose, to), mesh, shape, options).expect("it lands");
        most = most.max((f64::from(hit.time_of_impact) - truth.max(0.0)).abs());
        assert!(hit.normal1.y > 0.9999, "{case} {index}: {}", hit.normal1);
    }
    most
}

/// How far a point is from a box, in `f64`.
fn to_box(point: DVec3, half: Vec3) -> f64 {
    (point.abs() - DVec3::from(half)).max(DVec3::ZERO).length()
}

/// A ball meets the edges and corners of a box, at a distance that it keeps too.
#[test]
fn req_phys_018_a_ball_meets_a_real_edge_and_a_real_corner_where_it_should() {
    let radius = 0.4_f32;
    for half in [2.0_f32, 50.0, 500.0] {
        let size = Vec3::splat(half);
        let mut numbers = Numbers(23);
        let (mut most, mut beside) = (0.0_f64, 0);
        for index in 0..1200 {
            let keep = [0.0, 0.02, 0.5][index % 3];
            let length = [1.0, 10.0, 100.0, 400.0][index % 4];
            let free = if index % 2 == 0 {
                numbers.next(-half, half)
            } else {
                half
            };
            let out = Vec3::new(1.0, 1.0, if index % 2 == 0 { 0.0 } else { 1.0 }).normalize();
            let near = Vec3::new(half, half, free) + out * numbers.next(0.0, 0.4);
            let aside = numbers.turn() * Vec3::X * 0.5;
            let to = (aside - out).normalize();
            let start = near - to * length;
            let gap = |time: f64| {
                let place = DVec3::from(start) + DVec3::from(to) * time;
                to_box(place, size) - f64::from(radius) - f64::from(keep)
            };
            let truth = first_time(gap, f64::from(length) + 1.0);
            let options = ShapeCastOptions {
                target_distance: keep,
                ..ShapeCastOptions::with_max_time_of_impact(length + 1.0)
            };
            let pose = Pose::from_translation(start);
            let hit =
                DISPATCHER.cast_shapes(&pose, to, &Cuboid::new(size), &Ball::new(radius), options);
            let hit = hit.expect("a pair that the library knows");
            let (Some(hit), Some(truth)) = (hit, truth) else {
                panic!("{half} {index}: {hit:?} and {truth:?}");
            };
            most = most.max((f64::from(hit.time_of_impact) - truth).abs());
            beside += usize::from(hit.normal1.max_element() < 0.999);
        }
        println!(
            "{half}: {:.4} mm, {beside} of 1200 on an edge or corner",
            most * 1000.0
        );
        assert!(
            beside > 600,
            "{half}: only {beside} met an edge or a corner"
        );
        assert!(most < 0.001, "{half}: {most} m");
    }
}

/// A character that slides over squares of 1 m, level or down by a little, meets nothing or the
/// plane of them all. The edge of the next triangle does not turn its way.
#[test]
fn req_phys_018_a_slide_over_the_seams_of_a_mesh_meets_no_edge() {
    let mesh = squares();
    for (name, shape, depth) in &shapes() {
        let mut numbers = Numbers(13);
        for index in 0..4000 {
            let down = [0.0_f32, 0.0001, 0.001, 0.01][index % 4];
            let over = [0.0_f32, 0.000_01, 0.0005][index % 3];
            let angle = numbers.next(-3.0, 3.0);
            let to = Vec3::new(0.3 * angle.cos(), -down, 0.3 * angle.sin());
            let height = depth(DVec3::NEG_Y) as f32 + 0.02 + over;
            let place = Vec3::new(numbers.next(-5.0, 5.0), height, numbers.next(-5.0, 5.0));
            let options = ShapeCastOptions {
                target_distance: 0.02,
                stop_at_penetration: false,
                ..ShapeCastOptions::with_max_time_of_impact(1.0)
            };
            let pose = Pose::from_translation(place);
            let hit = DISPATCHER.cast_shapes(&pose, to, &*mesh, &**shape, options);
            let hit = hit.expect("a pair that the library knows");
            let case = format!("{name} {index} {place} {to}: {hit:?}");
            assert!(hit.is_none_or(|hit| hit.normal1.y > 0.9999), "{case}");
            assert!(hit.is_some() || down <= over, "{case}");
        }
    }
}
