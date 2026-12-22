use glam::{Vec2, Vec3};
use hold_the_sun::{
    bowl::Bowl,
    shadow::{project, Post, Shadow},
};

const POST: Post = Post {
    marked: true,
    width: 0.8,
    height: 1.2,
};
fn light(distance: f32) -> Vec3 {
    Vec3::new(0.0, 1.5, -distance)
}

#[test]
fn req_demo_020_lid_grows_and_shrinks_one_sun() {
    let mut bowl = Bowl::new(Vec3::ZERO);
    assert!(!bowl.is_open());
    assert_eq!(bowl.diameter(), 0.004);
    bowl.toggle();
    bowl.animate(0.125);
    assert!((bowl.diameter() - 0.027).abs() < 0.0001);
    bowl.animate(1.0);
    assert!((bowl.diameter() - 0.05).abs() < 0.0001);
    bowl.toggle();
    bowl.animate(0.25);
    assert_eq!(bowl.diameter(), 0.004);
}

#[test]
fn req_demo_020_carry_and_reach_hold_height_and_are_independent_of_look() {
    let mut bowl = Bowl::new(light(1.0).with_y(0.0));
    bowl.toggle();
    let feet = Vec3::new(0.0, 0.0, -1.4);
    bowl.take(feet);
    for _ in 0..180 {
        bowl.follow(feet);
    }
    assert_eq!(bowl.position(), light(1.0));
    bowl.follow(feet - Vec3::Z * 0.5);
    assert_eq!(bowl.position(), light(1.5));
    bowl.reach(Vec3::new(0.0, 1.0, -0.2), feet - Vec3::Z * 0.5);
    assert!((bowl.position() - light(1.7)).length() < 0.0001);
    bowl.place(Vec3::X);
    bowl.follow(Vec3::ZERO);
    assert_eq!(bowl.position(), Vec3::new(1.0, 1.5, 0.0));
    bowl.take(Vec3::X);
    assert_eq!(bowl.recover(), Vec3::X);
    assert!(bowl.resting());
}

#[test]
fn req_demo_021_marked_post_projects_four_metres_then_six() {
    for (d, end) in [(1.0, 4.0), (1.5, 6.0), (2.0, 6.5)] {
        let path = project(POST, light(d), 6.5).expect("marked face");
        assert!((path.end - end).abs() < 0.001);
        assert!(path.contains(Vec2::new(0.0, end - 0.01)));
        assert!(!path.contains(Vec2::new(0.0, end + 0.01)));
    }
    assert!(project(
        Post {
            marked: false,
            ..POST
        },
        light(2.0),
        6.5
    )
    .is_none());
}

#[test]
fn req_demo_021_settle_freeze_reopen_and_release_only_after_stepping_off() {
    let mut shadow = Shadow::default();
    let at = light(1.75);
    let path = project(POST, at, 6.5);
    shadow.update(true, at, path, None, 0.0);
    shadow.update(true, at, path, None, 0.1);
    assert_eq!(shadow.surfaces().count(), 0);
    shadow.update(true, at, path, None, 0.16);
    assert_eq!(shadow.surfaces().next(), path);
    let moved = light(-3.0);
    let feet = Vec2::new(0.0, 3.0);
    shadow.update(false, moved, None, Some(feet), 86400.0);
    assert_eq!(shadow.surfaces().next(), path);
    shadow.update(true, moved, None, Some(feet), 0.01);
    let patch = shadow.surfaces().next().expect("support underfoot");
    assert!(patch.contains(feet));
    assert!(!patch.contains(feet + Vec2::Y));
    shadow.update(true, moved, None, Some(feet + Vec2::Y), 0.01);
    assert_eq!(shadow.surfaces().count(), 0);
}
