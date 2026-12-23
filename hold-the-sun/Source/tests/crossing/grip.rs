use super::*;
use vibe_engine::renderer::CameraView;

fn view(w: &mut Walk, size: Vec2) -> CameraView {
    let world = w.app.world_mut();
    let (camera, pose) = world
        .query::<(&Name, &Camera, &Transform)>()
        .iter(world)
        .find_map(|(name, lens, pose)| (name.as_str() == "Player view").then_some((lens, pose)))
        .expect("player camera");
    CameraView::new(camera, pose.to_matrix(), size)
}

#[test]
fn the_open_carried_bowl_frames_the_path_in_wide_and_narrow_views() {
    let mut w = Walk::new();
    w.aim(-std::f32::consts::FRAC_PI_2, 0.0);
    w.press(KeyCode::F);
    w.wait(110);
    w.press(KeyCode::E);
    w.wait(40);
    let at = w.play().light();
    for size in [Vec2::new(1920.0, 1080.0), Vec2::new(1440.0, 1080.0)] {
        w.app
            .world_mut()
            .insert_resource(vibe_engine::render::ScreenSize {
                width: size.x as u32,
                height: size.y as u32,
            });
        w.wait(1);
        let camera = view(&mut w, size);
        let centre = camera.point_of(at).expect("sun before eye") / size;
        let width = (camera
            .point_of(at + camera.rotation() * Vec3::X * 0.086)
            .expect("rim")
            - camera
                .point_of(at - camera.rotation() * Vec3::X * 0.086)
                .expect("rim"))
        .x / size.x;
        println!("GRIP {size:?} centre={centre:?} rim={width:.3}");
        assert!((0.68..0.72).contains(&centre.x) && (0.66..0.76).contains(&centre.y));
        assert!((0.16..0.19).contains(&width));
    }
    w.aim(-std::f32::consts::FRAC_PI_2, -25.0_f32.to_radians());
    let size = Vec2::new(1440.0, 1080.0);
    let camera = view(&mut w, size);
    let bowl = camera.point_of(at).expect("bowl") / size;
    let step = camera
        .point_of(w.feet() + Vec3::X * 1.7)
        .expect("path ahead")
        / size;
    assert!((bowl.x - step.x).abs() > 0.16);
}

#[test]
fn the_housing_pulls_back_from_a_real_wall_and_recovers_its_reach() {
    let mut walk = Walk::new();
    walk.press(KeyCode::E);
    walk.wait(35);
    let at = walk.feet();
    let free = walk.play().light();
    let wall = Transform::from_position(at + Vec3::new(0.39, 1.5, 0.0));
    let entity = walk.app.world_mut().spawn((
        wall,
        GlobalTransform::from(wall),
        RigidBodyType::Static,
        Collider::cuboid(0.01, 0.6, 0.8),
    ));
    walk.wait(4);
    let limited = walk.play().light();
    assert!(free.x - limited.x > 0.1);
    assert!(limited.x + 0.17 <= wall.position.x - 0.009);
    assert!(
        (limited.z - free.z).abs() < 0.002,
        "the wall preserves the sideways grip"
    );
    walk.app.world_mut().despawn(entity);
    walk.wait(4);
    assert!(walk.play().light().distance(free) < 0.001);
}

#[test]
fn the_stair_camera_continuously_descends_the_same_stair_as_the_feet() {
    let mut walk = Walk::new();
    walk.press(KeyCode::F);
    walk.wait(110);
    walk.press(KeyCode::E);
    walk.walk(-9.75, 1.66);
    walk.aim(-std::f32::consts::FRAC_PI_2, -0.27);
    let mut worst = [0.0_f32; 2];
    let mut previous = [
        walk.feet().y,
        view(&mut walk, Vec2::new(1920.0, 1080.0)).position().y,
    ];
    walk.key(KeyCode::W, true);
    for _ in 0..400 {
        walk.wait(1);
        let at = walk.feet();
        let now = [
            at.y,
            view(&mut walk, Vec2::new(1920.0, 1080.0)).position().y,
        ];
        for i in 0..2 {
            worst[i] = worst[i].max(previous[i] - now[i]);
        }
        previous = now;
        if at.x > -1.2 {
            break;
        }
    }
    walk.key(KeyCode::W, false);
    assert!(walk.feet().x > -1.2 && walk.feet().y.abs() < 0.1);
    println!(
        "STAIR max drop feet {:.5} m, eye {:.5} m per tick",
        worst[0], worst[1]
    );
    assert!(worst[1] < 0.03 && worst[1] < worst[0]);
}
