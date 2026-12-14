//! Bodies that are put elsewhere, that begin, end, rest or pause (REQ-PHYS-003, criterion 2).

use super::*;

/// Puts a body at a place, as a system of the game does in the phase `Update`.
fn put(app: &mut App, entity: Entity, position: Vec3) {
    let transform = app.world_mut().get_mut::<Transform>(entity);
    transform.expect("the entity has a transform").position = position;
}

fn put_far(mut bodies: Query<&mut Transform>, time: Res<Time>) {
    if time.frame_count() == 20 {
        for mut transform in &mut bodies {
            transform.position.x = 100.0;
        }
    }
}

/// Checks that a body which was put at 100 m is not drawn on the way there.
fn assert_no_slide(places: &[f32]) {
    let far = places.iter().position(|x| *x >= 99.9);
    let far = far.expect("the body was drawn at its new place");
    assert!(places[..far].iter().all(|x| *x < 5.0), "{places:?}");
    assert!(places[far..].iter().all(|x| *x >= 99.9), "{places:?}");
}

#[test]
fn req_phys_003_a_body_that_the_game_puts_elsewhere_is_not_drawn_on_the_way() {
    let kinds = [
        RigidBodyType::Dynamic,
        RigidBodyType::KinematicVelocityBased,
        RigidBodyType::KinematicPositionBased,
        RigidBodyType::Static,
    ];
    for kind in kinds {
        let mut app = app();
        app.add_system(put_far);
        let body = mover(&mut app, kind);
        let places = drawn_x(&mut app, body, 40);
        assert_no_slide(&places);
        // It is at its new place in the picture of the same frame.
        assert!(places[19] >= 99.9, "{places:?}");
    }
}

#[test]
fn req_phys_003_a_body_that_the_fixed_step_puts_elsewhere_is_not_drawn_on_the_way() {
    let orders: [fn() -> OrderedSystems; 2] = [
        || put_far.before(sync_removed_bodies),
        || put_far.after(sync_velocities_from_rapier),
    ];
    for order in orders {
        let mut app = app();
        app.add_system_in(Phase::FixedStep, order());
        let body = mover(&mut app, RigidBodyType::Dynamic);
        // Frames of one step and a bit, so that the step of frame 20 runs.
        let length = Duration::from_micros(17_500);
        let places: Vec<f32> = (0..40)
            .map(|_| position(drawn(&frame(&mut app, length), body)).x)
            .collect();
        assert_no_slide(&places);
    }
}

#[test]
fn req_phys_003_a_body_goes_on_evenly_after_it_was_put_elsewhere() {
    let mut app = app();
    let body = mover(&mut app, RigidBodyType::Dynamic);
    run_steps(&mut app, 3);
    put(&mut app, body, Vec3::new(100.0, 0.0, 0.0));
    run_steps(&mut app, 2);
    assert_even(&advances(&drawn_x(&mut app, body, 30)), SPEED);
}

#[test]
fn req_phys_003_a_body_begins_at_the_place_where_it_was_made() {
    let mut app = app();
    let start = Vec3::new(50.0, 2.0, 0.0);
    run_steps(&mut app, 3);
    let body = mover(&mut app, RigidBodyType::Dynamic);
    put(&mut app, body, start);

    // No step has run yet.
    let scene = frame(&mut app, Duration::ZERO);
    assert_eq!(position(drawn(&scene, body)), start);
    // From its first step on it goes evenly from there.
    let places = drawn_x(&mut app, body, 30);
    let moving: Vec<f32> = places.into_iter().skip_while(|x| *x == start.x).collect();
    assert!(moving.len() >= 27, "{moving:?}");
    assert!(moving[0] - start.x <= SPEED * FRAME.as_secs_f32() + 1e-3);
    assert_even(&advances(&moving), SPEED);
}

#[test]
fn req_phys_003_a_body_whose_physics_is_removed_is_drawn_at_its_transform() {
    let mut app = app();
    let body = mover(&mut app, RigidBodyType::Dynamic);
    run_steps(&mut app, 3);
    assert_ne!(drawn(&frame(&mut app, FRAME / 8), body), global(&app, body));

    app.world_mut().remove::<RigidBodyType>(body);
    run_steps(&mut app, 1);
    for _ in 0..10 {
        let scene = frame(&mut app, FRAME);
        assert_eq!(drawn(&scene, body), global(&app, body));
    }
    assert!(DrawnPlaces::of(app.world()).is_none());

    // The same for an entity that is gone.
    let body = mover(&mut app, RigidBodyType::Dynamic);
    run_steps(&mut app, 2);
    app.world_mut().despawn(body);
    frame(&mut app, FRAME);
    assert!(DrawnPlaces::of(app.world()).is_none());
}

#[test]
fn req_phys_003_a_body_that_stands_still_is_drawn_with_the_same_bits() {
    let mut app = app();
    let turned = Quat::from_euler(glam::EulerRot::XYZ, 0.3, 1.1, -0.7);
    let place = Transform::from_xyz(0.1, 0.2, 0.3)
        .with_rotation(turned)
        .with_scale(Vec3::new(0.7, 1.3, 2.9));
    let kinds = [
        RigidBodyType::Dynamic,
        RigidBodyType::Static,
        RigidBodyType::KinematicPositionBased,
    ];
    let world = app.world_mut();
    let bodies = kinds.map(|kind| world.spawn((place, kind, picture())));
    let parent = world.spawn((place, picture()));
    let under = world.spawn((place, Parent(parent), RigidBodyType::Dynamic, picture()));
    run_steps(&mut app, 3);

    let first = frame(&mut app, FRAME);
    for _ in 0..30 {
        let scene = frame(&mut app, FRAME);
        for entity in bodies.into_iter().chain([under]) {
            assert_eq!(drawn(&scene, entity), drawn(&first, entity));
            assert_eq!(drawn(&scene, entity), global(&app, entity));
        }
        assert!(DrawnPlaces::of(app.world()).is_none(), "nothing is moved");
    }
}

#[test]
fn req_phys_003_a_body_that_sleeps_costs_nothing() {
    let mut app = app();
    app.world_mut().resource_mut::<PhysicsConfig>().gravity = Vec3::NEG_Y * 9.81;
    let world = app.world_mut();
    world.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(10.0, 0.5, 10.0),
    ));
    let cube = world.spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5),
        picture(),
    ));
    run_steps(&mut app, 5);
    assert!(DrawnPlaces::of(app.world()).is_some(), "the cube falls");

    run_steps(&mut app, 600);

    let physics = app.world().resource::<PhysicsWorld>();
    let handle = physics.body_handle(cube).expect("a body");
    assert!(physics.bodies()[handle].is_sleeping());
    assert_eq!(app.world().resource::<StepPoses>().entities().count(), 0);
    let first = drawn(&frame(&mut app, FRAME), cube);
    for _ in 0..20 {
        assert_eq!(drawn(&frame(&mut app, FRAME), cube), first);
        assert!(DrawnPlaces::of(app.world()).is_none());
    }
}

#[test]
fn req_phys_003_a_paused_simulation_stands_still_in_the_picture() {
    let mut app = app();
    let body = mover(&mut app, RigidBodyType::Dynamic);
    run_steps(&mut app, 3);
    let before = position(drawn(&frame(&mut app, FRAME), body)).x;
    app.world_mut().resource_mut::<PhysicsConfig>().paused = true;

    let places = drawn_x(&mut app, body, 60);

    // It ends the step it was in, and then no frame differs.
    let end = transform(&app, body).position.x;
    assert!(places[0] >= before && end - before < SPEED / 60.0 + 1e-4);
    assert!(places[..4].windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(places[4..].iter().all(|x| *x == end), "{places:?}");

    app.world_mut().resource_mut::<PhysicsConfig>().paused = false;
    run_steps(&mut app, 1);
    assert_even(&advances(&drawn_x(&mut app, body, 30)), SPEED);
}

#[test]
fn req_phys_003_a_body_under_a_body_is_drawn_between_its_own_poses() {
    let mut app = app();
    let top = mover(&mut app, RigidBodyType::Dynamic);
    let world = app.world_mut();
    let body = |y: f32, velocity: Vec3| {
        (
            Transform::from_xyz(0.0, y, 0.0),
            Parent(top),
            RigidBodyType::Dynamic,
            Velocity::linear(velocity),
            picture(),
        )
    };
    let still = world.spawn(body(5.0, Vec3::ZERO));
    let slow = world.spawn(body(10.0, Vec3::X));
    // A body that does not move by itself is drawn under its parent, like any child.
    let fixed = world.spawn((
        Transform::from_xyz(0.0, 15.0, 0.0),
        Parent(top),
        RigidBodyType::Static,
        picture(),
    ));
    run_steps(&mut app, 2);

    let scenes: Vec<_> = (0..40).map(|_| frame(&mut app, FRAME)).collect();
    let x = |entity| -> Vec<f32> {
        let places = scenes.iter().map(|scene| drawn(scene, entity));
        places.map(|place| position(place).x).collect()
    };
    assert_even(&advances(&x(top)), SPEED);
    assert_even(&advances(&x(slow)), 1.0);
    assert_even(&advances(&x(fixed)), SPEED);
    assert!(x(still).iter().all(|x| x.abs() < 1e-4), "{:?}", x(still));
}

#[test]
fn req_phys_003_a_body_under_a_mirrored_and_scaled_parent_keeps_its_shape() {
    let mut app = app();
    let world = app.world_mut();
    let parent = world.spawn(
        Transform::from_xyz(3.0, 0.0, 0.0)
            .with_rotation(Quat::from_rotation_z(0.6))
            .with_scale(Vec3::new(2.0, 1.0, 0.5)),
    );
    let mirrored = Transform::from_scale(Vec3::new(1.0, -1.0, 1.0));
    let place = Transform::from_rotation(Quat::from_rotation_z(0.4));
    let push = Velocity::linear(Vec3::X * SPEED);
    let bodies = [
        world.spawn((place, Parent(parent), RigidBodyType::Dynamic, picture())),
        world.spawn((mirrored, RigidBodyType::Dynamic, picture())),
    ];
    for body in bodies {
        app.world_mut().insert(body, push.clone());
    }
    run_steps(&mut app, 3);

    for _ in 0..20 {
        let scene = frame(&mut app, FRAME);
        for body in bodies {
            let (drawn, global) = (drawn(&scene, body), global(&app, body));
            // Only its place differs from that of the simulation.
            let at_origin = |m: Mat4| Mat3::from_mat4(m);
            assert!(at_origin(drawn).abs_diff_eq(at_origin(global), 1e-5));
            let way = position(global) - position(drawn);
            assert!(way.x >= -1e-4 && way.x < SPEED / 60.0 + 1e-3, "{way}");
        }
    }
}

#[test]
fn req_phys_003_game_logic_reads_the_pose_of_the_simulation() {
    let mut app = app();
    let body = mover(&mut app, RigidBodyType::Dynamic);
    run_steps(&mut app, 3);
    for _ in 0..10 {
        let scene = frame(&mut app, FRAME);
        let physics = app.world().resource::<PhysicsWorld>();
        let handle = physics.body_handle(body).expect("a body");
        let simulated = physics.bodies()[handle].position().translation;
        assert_eq!(transform(&app, body).position, simulated);
        assert_eq!(position(global(&app, body)), simulated);
        assert!(position(drawn(&scene, body)).x <= simulated.x);
    }
}

#[test]
fn req_phys_003_a_program_without_physics_gets_nothing() {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    let entity = app
        .world_mut()
        .spawn((Transform::from_xyz(1.0, 2.0, 3.0), picture()));
    let scene = frame(&mut app, FRAME);
    assert_eq!(position(drawn(&scene, entity)), Vec3::new(1.0, 2.0, 3.0));
    assert!(!app.world().contains_resource::<StepPoses>());
    assert!(!app.world().contains_resource::<DrawnPlaces>());
}

// REQ-RND-049, criterion 3: the place between two steps is found first.
#[test]
fn req_rnd_049_a_camera_on_a_body_is_drawn_at_the_whole_pixel_nearest_to_the_body() {
    const PIXEL: f32 = 1.0 / 8.0;
    let mut app = app();
    let body = mover(&mut app, RigidBodyType::Dynamic);
    let camera = (
        Transform::from_xyz(0.0, 0.0, 10.0),
        Camera::orthographic(10.0, 0.1, 100.0),
        vibe_renderer::PixelArtView::new(1.0 / PIXEL),
    );
    let world = app.world_mut();
    let camera = world.spawn(camera);
    world.set_parent(camera, body).expect("a parent");
    run_steps(&mut app, 2);

    let mut places = Vec::new();
    for _ in 0..30 {
        let scene = frame(&mut app, FRAME);
        let (body, drawn) = (position(drawn(&scene, body)).x, scene.camera.position.x);
        // The picture has one pixel, which is an odd number: half of it goes to the right.
        let half = 0.5 * (1.0 / PIXEL).recip();
        let pixels = (drawn - half) / PIXEL;
        assert!((pixels - pixels.round()).abs() < 1e-3, "{drawn}");
        assert!(
            (drawn - half - body).abs() < 0.51 * PIXEL,
            "{body}: {drawn}"
        );
        places.push(pixels.round());
    }
    places.dedup();
    assert!(places.len() > 5, "the camera moves: {places:?}");
}
