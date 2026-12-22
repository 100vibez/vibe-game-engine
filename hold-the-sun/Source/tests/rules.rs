use glam::{Mat4, Quat, Vec2, Vec3};
use hold_the_sun::{
    bowl::Bowl,
    projection::{box_vertices, project, Part, Path, Receiver},
    shadow::Shadow,
};

fn light(distance: f32) -> Vec3 {
    Vec3::new(0.0, 1.5, distance)
}

fn footprint(d: f32) -> Path {
    let vertices = box_vertices();
    // The far face of a 20 cm deep post is flush with the near lip, z=0.
    let part = Part {
        marked: true,
        vertices: &vertices,
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(0.8, 1.2, 0.2),
            Quat::IDENTITY,
            Vec3::new(0.0, 0.6, 0.1),
        ),
    };
    project(&part, light(d), plane()).expect("post crosses the receiver")
}
fn plane() -> Receiver {
    Receiver {
        origin: Vec3::ZERO,
        across: Vec3::X,
        along: Vec3::NEG_Z,
        min: Vec2::new(-6.0, 0.0),
        max: Vec2::new(6.0, 6.5),
    }
}

#[test]
fn req_demo_020_lid_grows_and_shrinks_one_sun() {
    let mut bowl = Bowl::new(Vec3::ZERO);
    assert!(!bowl.is_open());
    assert_eq!(bowl.sun().diameter, 0.0005);
    bowl.toggle();
    let mut previous = 0.0;
    for (degrees, diameter, brightness, height) in [
        (8.0, 0.001, 0.50, 0.0),
        (20.0, 0.006, 0.60, 0.08),
        (30.0, 0.016, 0.725, 0.29),
        (40.0, 0.026, 0.85, 0.50),
        (60.0, 0.05, 1.0, 1.0),
        (110.0, 0.05, 1.0, 1.0),
    ] {
        bowl.animate((degrees - previous) / 440.0);
        let sun = bowl.sun();
        assert!((sun.diameter - diameter).abs() < 0.00001);
        assert!((sun.brightness - brightness).abs() < 0.00001);
        assert!((sun.height - height).abs() < 0.00001);
        previous = degrees;
    }
    bowl.toggle();
    bowl.animate(0.25);
    assert_eq!(bowl.sun().diameter, 0.0005);
}

#[test]
fn req_demo_020_free_look_then_walk_turns_the_carried_bowl_smoothly() {
    let mut bowl = Bowl::new(Vec3::NEG_Z * 0.6);
    let mut feet = Vec3::ZERO;
    bowl.take(feet);
    let at = bowl.position();
    for frame in 0..180 {
        let turn = Quat::from_rotation_y(frame as f32 * std::f32::consts::PI / 180.0);
        bowl.follow(feet, turn * Vec3::NEG_Z, 1.0 / 60.0);
        assert!(bowl.position().distance(at) < 1e-5);
    }
    for _ in 0..120 {
        feet += Vec3::Z * 0.02;
        let before = bowl.position();
        bowl.follow(feet, Vec3::Z, 1.0 / 60.0);
        assert!(bowl.position().distance(before) < 0.065);
        assert_eq!(bowl.position().y, 1.5);
    }
    assert!(bowl.position().z > feet.z + 0.59);
}

#[test]
fn req_demo_020_long_pickup_and_reach_ease_without_a_jump() {
    let start = Vec3::NEG_Z * 1.6;
    let mut bowl = Bowl::new(start);
    bowl.take(Vec3::ZERO);
    bowl.reach(-0.2);
    let picked = bowl.position();
    bowl.follow(Vec3::ZERO, Vec3::X, 0.01);
    assert!(bowl.position().distance(picked) < 0.017);
    for _ in 0..100 {
        bowl.follow(Vec3::ZERO, Vec3::X, 0.01);
    }
    assert!((bowl.position().z + 0.8).abs() < 0.001);
    bowl.place(Vec3::X);
    bowl.take(Vec3::X);
    assert_eq!(bowl.recover(), Vec3::X);
    assert!(bowl.resting());
}

#[test]
fn req_demo_021_real_post_reaches_four_metres_then_six() {
    for (d, end) in [(1.0, 4.0), (1.5, 6.0), (2.0, 6.5)] {
        let path = footprint(d);
        let farthest = path.0.iter().map(|p| p.y).fold(0.0, f32::max);
        assert!((farthest - end).abs() < 0.001);
        assert!(path.contains(Vec2::new(0.0, end - 0.01)));
        assert!(!path.contains(Vec2::new(0.0, end + 0.01)));
    }
}

#[test]
fn req_demo_021_settle_freeze_reopen_and_release_only_after_stepping_off() {
    let mut shadow = Shadow::default();
    let at = light(1.75);
    let path = footprint(1.75);
    shadow.update(true, at, Some(&path), None, 0.0);
    shadow.update(true, at, Some(&path), None, 0.15);
    shadow.update(true, at + Vec3::X * 0.003, Some(&path), None, 0.15);
    assert_eq!(shadow.surfaces().count(), 0);
    shadow.update(true, at + Vec3::X * 0.003, Some(&path), None, 0.26);
    shadow.update(true, at + Vec3::X * 0.028, Some(&path), None, 0.01);
    assert_eq!(shadow.surfaces().next(), Some(&path));
    let feet = Vec2::new(0.0, 3.0);
    shadow.update(false, light(-3.0), None, Some(feet), 86400.0);
    assert_eq!(shadow.surfaces().next(), Some(&path));
    shadow.update(true, at + Vec3::X * 0.035, Some(&path), Some(feet), 0.01);
    let patch = shadow.surfaces().next().expect("support underfoot");
    assert!(patch.contains(feet));
    assert!(!patch.contains(feet + Vec2::Y));
    shadow.update(true, light(-3.0), None, Some(feet + Vec2::Y), 0.01);
    assert_eq!(shadow.surfaces().count(), 0);
}
