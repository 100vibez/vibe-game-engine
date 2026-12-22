//! Compare projected geometry to an independent segment/box slab intersection.
use glam::{Mat4, Quat, Vec2, Vec3};
use hold_the_sun::projection::{box_vertices, project, Part, Receiver};

fn hits(a: Vec3, b: Vec3) -> bool {
    let mut enter = 0.0_f32;
    let mut exit = 1.0_f32;
    for i in 0..3 {
        let delta = b[i] - a[i];
        if delta.abs() < 1e-7 {
            if a[i].abs() > 0.5 {
                return false;
            }
        } else {
            let (low, high) = ((-0.5 - a[i]) / delta, (0.5 - a[i]) / delta);
            enter = enter.max(low.min(high));
            exit = exit.min(low.max(high));
        }
    }
    enter <= exit
}

#[test]
fn req_demo_021_projected_convex_body_matches_light_segments() {
    let vertices = box_vertices();
    let tilt = Quat::from_rotation_z(0.35);
    let plane = Receiver {
        origin: Vec3::new(-1.0, 0.7, 0.2),
        across: tilt * Vec3::X,
        along: tilt * Vec3::NEG_Z,
        min: Vec2::splat(-7.0),
        max: Vec2::splat(7.0),
    };
    let lamp = plane.world(Vec2::new(-0.31, -2.0)) + tilt * Vec3::Y * 1.5;
    let mut seed = 9832_u32;
    let mut sample = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / 16_777_216.0 * 14.0 - 7.0
    };
    for (height, depth, angle) in [(1.2, 0.4, 0.0), (2.0, 0.5, 0.32), (0.4, 3.0, 0.7)] {
        let transform = Mat4::from_scale_rotation_translation(
            Vec3::new(0.8, height, depth),
            tilt * Quat::from_rotation_y(angle),
            plane.origin + tilt * Vec3::Y * (height * 0.44),
        );
        let part = Part {
            marked: true,
            transform,
            vertices: &vertices,
        };
        let shape = project(&part, lamp, plane).expect("marked body's footprint");
        let inv = transform.inverse();
        for _ in 0..4096 {
            let p = Vec2::new(sample(), sample());
            assert_eq!(
                shape.contains(p),
                hits(
                    inv.transform_point3(lamp),
                    inv.transform_point3(plane.world(p))
                ),
                "{p:?}"
            );
        }
        assert!(project(
            &Part {
                marked: false,
                ..part
            },
            lamp,
            plane
        )
        .is_none());
    }
}
