//! REQ-CORE-031. Only the rendered view and the description of its frame change.
use super::*;
use vibe_renderer::{Camera, CameraView};

fn request(serial: u64, x: f32, lens: Camera) -> CameraRequest {
    let place = Mat4::from_translation(Vec3::new(x, 0., 3.));
    CameraRequest {
        serial,
        editor: Some((place, lens.projection)),
    }
}

#[test]
fn req_core_031_each_frame_keeps_its_view_and_the_same_watched_places() {
    let (scene, handle) = yard_with_camera();
    let (mut app, mut player) = in_viewport(&scene);
    let before = frame_view(app.world_mut(), &[handle]);
    let count = app.world().entity_count();
    let first = request(1, 4., Camera::orthographic(7., 0.1, 70.));
    player.apply(app.world_mut(), ToGame::Camera(first));
    let view = frame_view(app.world_mut(), &[handle]);
    assert_eq!(app.world().entity_count(), count);
    assert!(view.editor_camera);
    assert_eq!(view.camera_serial, 1);
    assert_eq!(view.places[0].place, before.places[0].place);
    assert_eq!(view.places[0].parent, before.places[0].parent);
    let camera = view.camera.expect("editor view");
    assert!(!camera.is_perspective());
    assert!((camera.height_at_unit_depth() - 7.).abs() < 1e-5);
    assert_eq!(camera.position().x, 4.);
    let back = CameraRequest {
        serial: 2,
        editor: None,
    };
    player.apply(app.world_mut(), ToGame::Camera(back));
    let last = frame_view(app.world_mut(), &[]);
    assert_eq!(last.camera, before.camera);
    assert!(!last.editor_camera);
    assert_eq!(last.camera_serial, 2);
    assert_ne!(view.camera, last.camera);
}

#[test]
fn req_core_031_no_active_camera_needs_no_placeholder_in_gameplay() {
    let scene = yard();
    let (mut app, mut player) = in_viewport(&scene);
    let request = request(1, 4., Camera::perspective(63., 0.1, 70.));
    player.apply(app.world_mut(), ToGame::Camera(request));
    step(&mut app, &mut player);
    assert!(!app.world().contains_resource::<CameraView>());
    let view = frame_view(app.world_mut(), &[]);
    assert!(view.camera.expect("editor view").is_perspective());
    player.apply(
        app.world_mut(),
        ToGame::Camera(CameraRequest {
            serial: 2,
            editor: None,
        }),
    );
    assert!(frame_view(app.world_mut(), &[]).camera.is_none());
    let (mut fresh, _) = in_viewport(&scene);
    assert_eq!(frame_view(fresh.world_mut(), &[]).camera_serial, 0);
}

#[test]
fn req_core_031_the_camera_resource_and_listener_follow_gameplay() {
    use vibe_core::Transform;
    let scene = cube_scene();
    let (mut app, mut player) = in_viewport(&scene);
    let world = app.world_mut();
    let listener = world.spawn((
        Transform::from_xyz(1., 2., 3.),
        vibe_audio::AudioListener {},
    ));
    let request = request(1, 44., Camera::perspective(60., 0.1, 55.));
    player.apply(world, ToGame::Camera(request));
    step(&mut app, &mut player);
    let view = app.world().resource::<CameraView>();
    assert_eq!(view.position(), Vec3::Z * 3.);
    let world = app.world_mut();
    let id = world
        .resource::<EntityIdMap>()
        .get_entity(scene.entities[0].id)
        .expect("camera");
    world.insert(id, Transform::from_xyz(9., 0., 3.));
    step(&mut app, &mut player);
    step(&mut app, &mut player);
    assert_eq!(app.world().resource::<CameraView>().position().x, 9.);
    app.world_mut().remove::<Camera>(id);
    let second = app.world_mut().spawn((
        Camera::orthographic(7., 0.1, 70.),
        Transform::from_xyz(13., 0., 3.),
    ));
    step(&mut app, &mut player);
    step(&mut app, &mut player);
    let active = app.world().resource::<CameraView>();
    assert!(!active.is_perspective());
    assert_eq!(active.position().x, 13.);
    app.world_mut().remove::<Camera>(second);
    step(&mut app, &mut player);
    assert!(!app.world().contains_resource::<CameraView>());
    let view = frame_view(app.world_mut(), &[]).camera.expect("editor");
    assert_eq!(view.position().x, 44.);
    let world = app.world();
    assert!(world.get::<vibe_audio::AudioListener>(listener).is_some());
    let place = world.get::<Transform>(listener).expect("listener");
    assert_eq!(place.position, Vec3::new(1., 2., 3.));
}

fn first_picture(listener: GameListener, request: CameraRequest) -> (Vec<u8>, FrameView) {
    let mut editor = accept(&listener);
    listener.check_hello(&next(&editor)).expect("hello");
    editor.send(&ToGame::Camera(request)).expect("camera");
    editor
        .send(&ToGame::Size {
            width: 64,
            height: 48,
            scale: 1.,
        })
        .expect("size");
    let ToEditor::Frames(frames) = next(&editor) else {
        panic!("frame set")
    };
    let mut file = FileFrameReceiver::open(&frames).expect("open");
    let ToEditor::Frame { slot, view, .. } = next(&editor) else {
        panic!("frame")
    };
    (file.rgba(slot).expect("pixels").clone(), view)
}

fn picture(x: f32, request: CameraRequest) -> (Vec<u8>, FrameView) {
    let mut scene = cube_scene();
    scene.entities[0].transform.position.x = x;
    let listener = GameListener::open().expect("port");
    let variable = listener.variable().expect("address");
    let editor = std::thread::spawn(move || first_picture(listener, request));
    let app = crate::Game::new().scene_document(scene).into_app();
    let link = Link::connect(&variable).expect("game connects");
    let folder = super::super::tests::tempfile_folder();
    run_with(app, link, Box::new(FileFrameSender::new(folder.clone())));
    std::fs::remove_dir(folder).expect("frames released");
    editor.join().expect("editor received the frame")
}

#[test]
fn req_core_031_file_pixels_match_a_scene_camera_in_the_same_pose() {
    if crate::render::test_gpu::headless(1, 1).is_none() {
        eprintln!("No offscreen GPU for file frames");
        return;
    }
    let request = request(5, 0.7, Camera::perspective(60., 0.1, 1000.));
    let (pixels, view) = picture(0., request);
    let (expected, scene) = picture(0.7, CameraRequest::default());
    assert_eq!(view.camera_serial, 5);
    assert_eq!(view.camera, scene.camera);
    assert!(pixels
        .iter()
        .zip(&expected)
        .all(|(a, b)| a.abs_diff(*b) <= 1));
    let (player, _) = picture(0., CameraRequest::default());
    assert_ne!(pixels, player);
}

#[test]
fn req_core_031_fixed_view_keeps_its_aspect_after_resizing() {
    use crate::render::RenderConfigResource;
    use vibe_renderer::{FixedView, Smoothing};
    let (mut app, mut player) = in_viewport(&cube_scene());
    let mut config = RenderConfigResource::default();
    let fixed = FixedView::new(32, 16);
    config.0.smoothing = Smoothing::FixedView(fixed);
    app.insert_resource(config);
    let lens = Camera::orthographic(7., 0.1, 70.);
    let request = request(1, 4., lens);
    player.apply(app.world_mut(), ToGame::Camera(request));
    for size in [(64, 48), (128, 80)] {
        app.insert_resource(ScreenSize {
            width: size.0,
            height: size.1,
        });
        let view = frame_view(app.world_mut(), &[]).camera.expect("editor");
        assert_eq!(view.size(), glam::Vec2::new(32., 16.) * fixed.factor(size));
        let centre = view.point_of(Vec3::X * 4.).expect("target");
        assert_eq!(centre, glam::Vec2::new(size.0 as f32, size.1 as f32) / 2.);
    }
}

/// Sample the player, a much brighter room, then the player again. Ignore
/// queued frames from earlier requests, exactly as for pointer admission.
fn meter(listener: GameListener) -> [u8; 3] {
    let mut editor = accept(&listener);
    listener.check_hello(&next(&editor)).expect("hello");
    editor
        .send(&ToGame::Size {
            width: 64,
            height: 48,
            scale: 1.,
        })
        .expect("size");
    let ToEditor::Frames(frames) = next(&editor) else {
        panic!("frames")
    };
    let mut file = FileFrameReceiver::open(&frames).expect("open");
    let mut sample = |editor: &mut Link<ToGame, ToEditor>, serial| {
        for _ in 0..16 {
            let ToEditor::Frame {
                set, slot, view, ..
            } = next(editor)
            else {
                panic!("frame")
            };
            let green = file.rgba(slot).expect("pixels")[(24 * 64 + 32) * 4 + 1];
            editor.send(&ToGame::Taken { set, slot }).expect("taken");
            if view.camera_serial == serial {
                return green;
            }
        }
        panic!("no frame for {serial}")
    };
    let before = sample(&mut editor, 0);
    let lens = Camera::perspective(60., 0.1, 1000.);
    editor
        .send(&ToGame::Camera(request(1, 20., lens)))
        .expect("switch");
    let bright = sample(&mut editor, 1);
    editor
        .send(&ToGame::Camera(CameraRequest {
            serial: 2,
            editor: None,
        }))
        .expect("return");
    [before, bright, sample(&mut editor, 2)]
}

#[test]
fn req_core_031_adapting_exposure_never_meters_the_editor_picture() {
    use vibe_renderer::{AutoExposure, Exposure, RenderConfig};
    if crate::render::test_gpu::headless(1, 1).is_none() {
        eprintln!("No offscreen GPU for file frames");
        return;
    }
    // A single bright frame can darken the view, and it cannot recover on
    // the return frame. A test that meters either view indiscriminately fails.
    let config = RenderConfig {
        exposure: Exposure::Adapting(AutoExposure {
            speed_to_bright: 100_000.,
            speed_to_dark: 0.,
            ..Default::default()
        }),
        ..Default::default()
    };
    let listener = GameListener::open().expect("port");
    let variable = listener.variable().expect("address");
    let editor = std::thread::spawn(move || meter(listener));
    let app = crate::Game::new()
        .render_pipeline_config(config)
        .scene_document(two_walls())
        .into_app();
    let link = Link::connect(&variable).expect("connect");
    let folder = super::super::tests::tempfile_folder();
    run_with(app, link, Box::new(FileFrameSender::new(folder.clone())));
    std::fs::remove_dir(folder).expect("frames released");
    let levels = editor.join().expect("three pictures");
    let [before, bright, back] = levels;
    eprintln!("player, editor, player: {levels:?}");
    assert!(
        before > 50 && bright > before.saturating_add(40),
        "{levels:?}"
    );
    assert!(before.abs_diff(back) <= 1, "{levels:?}");
}

fn two_walls() -> SceneDocument {
    use vibe_renderer::Material;
    let mut scene = cube_scene();
    scene.entities.truncate(1);
    for (x, intensity) in [(0., 0.05), (20., 1000.)] {
        let wall = Material::emissive(glam::Vec4::W, Vec3::ONE, intensity);
        scene
            .spawn("Wall")
            .position(x, 0., 0.)
            .scale(10., 10., 1.)
            .mesh_cube()
            .material(wall)
            .build();
    }
    scene
}
