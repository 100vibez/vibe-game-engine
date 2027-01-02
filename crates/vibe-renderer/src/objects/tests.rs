//! Tests of the table and of the places of its objects.

use super::*;
use glam::Vec3;
use vibe_core::ecs::World;

use crate::pass::test_context;

#[test]
fn bounds_contain_their_points() {
    let points = [
        Vec3::ZERO,
        Vec3::new(2.0, 0.0, 0.0),
        Vec3::new(1.0, 3.0, 1.0),
    ];
    let bounds = Bounds::around(points.into_iter());
    for point in points {
        assert!(bounds.center.distance(point) <= bounds.radius + 1e-6);
        assert_eq!(bounds.box_distance(point), 0.0);
    }
    assert_eq!(bounds.half_size, Vec3::new(1.0, 1.5, 0.5));
    assert!((bounds.box_distance(Vec3::new(1.0, 5.0, 0.5)) - 2.0).abs() < 1e-6);
}

#[test]
fn bounds_follow_a_transform() {
    let bounds = Bounds {
        center: Vec3::X,
        radius: 1.0,
        half_size: Vec3::new(1.0, 0.5, 0.25),
    };
    let transform =
        Mat4::from_translation(Vec3::Y * 5.0) * Mat4::from_scale(Vec3::new(2.0, 1.0, 3.0));
    let moved = bounds.transformed(&transform);
    assert_eq!(moved.center, Vec3::new(2.0, 5.0, 0.0));
    assert!((moved.radius - 3.0).abs() < 1e-6);
    assert_eq!(moved.half_size, Vec3::new(2.0, 0.5, 0.75));
    // A quarter turn about y swaps the sizes along x and z.
    let turned = bounds.transformed(&Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2));
    assert!(turned
        .half_size
        .abs_diff_eq(Vec3::new(0.25, 0.5, 1.0), 1e-6));
}

// REQ-RND-172, criterion 6: a game can fill the table with the objects of an entity in any order.
#[test]
fn req_rnd_172_the_rows_of_an_entity_can_come_in_any_order() {
    let Some(context) = test_context() else {
        return;
    };
    let device = &context.device;
    let buffer = Arc::new(device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
        mapped_at_creation: false,
    }));
    let place = Bounds::around([Vec3::ZERO, Vec3::ONE].into_iter());
    let entity = World::new().spawn(());
    let object = |row: u32| DrawObject {
        entity,
        vertex_buffer: Arc::clone(&buffer),
        second_coordinates: None,
        index_buffer: Arc::clone(&buffer),
        indices: 0..3,
        material: None,
        ground: None,
        kind: SurfaceKind::Opaque,
        double_sided: false,
        seen: true,
        cast_shadows: true,
        hides_repeats: false,
        is_water: false,
        row,
        local: place,
        bounds: place,
        moving: false,
        in_levels: None,
    };
    let mut table = ObjectTable::new(device);
    let mut change = |tones: [f32; 2], order: [u32; 2]| {
        let rows = tones.map(|tone| ModelUniformPbr {
            base_color: [tone, tone, tone, 1.0],
            ..Default::default()
        });
        table.replace(device, rows.into(), order.map(object).into(), Vec::new());
        table.surfaces_changed()
    };
    assert!(!change([0.2, 0.8], [1, 0]), "nothing was there");
    assert!(!change([0.2, 0.8], [0, 1]), "the same in another order");
    assert!(change([0.2, 0.7], [1, 0]), "another colour of the second");
    assert!(!change([0.2, 0.7], [1, 0]), "the same again");
}

#[test]
fn balls_that_meet_touch() {
    let ball = |x: f32| Bounds {
        center: Vec3::X * x,
        radius: 1.0,
        half_size: Vec3::ONE,
    };
    assert!(ball(0.0).touches(&ball(1.9)));
    assert!(!ball(0.0).touches(&ball(2.1)));
}
