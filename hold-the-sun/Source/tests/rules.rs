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
    for (degrees, diameter, brightness, height) in [
        (8.0, 0.001, 0.50, 0.0),
        (20.0, 0.006, 0.60, 0.08),
        (30.0, 0.016, 0.725, 0.29),
        (40.0, 0.026, 0.85, 0.50),
        (60.0, 0.05, 1.0, 1.0),
        (110.0, 0.05, 1.0, 1.0),
    ] {
        let sun = Bowl::optics(degrees / 110.0);
        assert!((sun.diameter - diameter).abs() < 0.00001);
        assert!((sun.brightness - brightness).abs() < 0.00001);
        assert!((sun.height - height).abs() < 0.00001);
    }
    bowl.animate(0.1);
    assert_eq!(bowl.aperture(), 0.0);
    bowl.animate(0.7);
    assert!(bowl.aperture() > 0.1 && bowl.aperture() < 0.8);
    bowl.animate(0.95);
    assert!((bowl.aperture() - 1.0).abs() < 0.0001);
    bowl.toggle();
    bowl.animate(0.5);
    assert_eq!(bowl.sun().diameter, 0.0005);
}

#[test]
fn req_demo_020_free_look_then_walk_turns_the_carried_bowl_smoothly() {
    let mut bowl = Bowl::new(Vec3::NEG_Z * 0.6);
    let mut feet = Vec3::ZERO;
    bowl.take(feet);
    bowl.follow(feet, Vec3::NEG_Z, 0.35);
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
    assert!(bowl.position().z > feet.z + 0.419);
}

#[test]
fn resting_contact_corrections_do_not_turn_the_grip_toward_the_gaze() {
    let mut bowl = Bowl::new(Vec3::ZERO);
    bowl.take(Vec3::ZERO);
    bowl.follow(Vec3::ZERO, Vec3::NEG_Z, 0.35);
    let offset = bowl.position();
    for frame in 0..60 {
        let feet = Vec3::X * (frame % 2) as f32 * 0.0004;
        bowl.follow(feet, Vec3::X, 1.0 / 60.0);
        assert!(bowl.position().distance(feet + offset) < 1e-6);
    }
}

#[test]
fn req_demo_020_long_pickup_and_reach_ease_without_a_jump() {
    let start = Vec3::NEG_Z * 1.6;
    let mut bowl = Bowl::new(start);
    bowl.take(Vec3::ZERO);
    let picked = bowl.position();
    bowl.follow(Vec3::ZERO, Vec3::NEG_Z, 0.01);
    assert!(bowl.position().distance(picked) < 0.017);
    bowl.follow(Vec3::ZERO, Vec3::NEG_Z, 0.165);
    assert!((bowl.position().y - 1.56).abs() < 0.001);
    bowl.follow(Vec3::ZERO, Vec3::NEG_Z, 0.175);
    assert!((bowl.position() - Vec3::new(0.20, 1.50, -0.42)).length() < 0.001);
    let carried = bowl.position();
    bowl.place(Vec3::X);
    assert_eq!(bowl.position(), carried);
    bowl.follow(Vec3::ZERO, Vec3::NEG_Z, 0.175);
    assert!(bowl.position().y > 1.55);
    bowl.follow(Vec3::ZERO, Vec3::NEG_Z, 0.175);
    assert_eq!(bowl.position(), Vec3::new(1.0, 1.50, 0.0));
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
fn req_demo_021_only_the_pedestal_settles_and_closing_captures_the_current_projection() {
    let mut s = Shadow::default();
    let long = footprint(1.6);
    let short = footprint(1.0);
    s.update(true, true, light(1.6), Some(&long), 0.26);
    assert_eq!(s.surfaces().next(), Some(&long));
    s.update(true, false, light(1.0), Some(&short), 10.0);
    assert_eq!(s.surfaces().count(), 0);
    s.update(false, false, light(1.6), Some(&long), 0.001);
    assert_eq!(s.surfaces().next(), Some(&short));
    s.update(false, false, light(2.0), None, 86400.0);
    assert_eq!(s.surfaces().next(), Some(&short));
    s.update(true, false, light(2.0), Some(&long), 0.001);
    assert_eq!(s.surfaces().count(), 0);
}
