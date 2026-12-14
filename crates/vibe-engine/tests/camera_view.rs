//! The view of the last picture, which the systems of a game find the mouse with
//! (REQ-RND-042). No GPU: the size of the picture is written by hand.

use vibe_engine::core::{StartOfFrame, WindowReport};
use vibe_engine::input::InputPlugin;
use vibe_engine::prelude::*;
use vibe_engine::render::{CameraViewPlugin, ScreenSize};
use vibe_engine::resource;

const SIZE: ScreenSize = ScreenSize {
    width: 800,
    height: 600,
};
/// Frames that are run.
const FRAMES: usize = 3;

/// The middle of the view in the plane of X and Y, as the game found it in each frame in the
/// phases `Input` and `Update`.
#[derive(Default)]
struct Found {
    input: Vec<Option<Vec3>>,
    update: Vec<Option<Vec3>>,
}
resource!(Found);

fn middle(view: &OptionalRes<CameraView>) -> Option<Vec3> {
    let view = view.get()?;
    view.ray(view.size() / 2.0)
        .meets_plane(Vec3::ZERO, Vec3::Z)
        .map(Vec3::round)
}

fn find_in_input(view: OptionalRes<CameraView>, mut found: ResMut<Found>) {
    found.input.push(middle(&view));
}

/// Finds the middle and moves the camera after it, so that the order of the two in a frame
/// does not decide the result.
fn find_and_move(
    view: OptionalRes<CameraView>,
    mut found: ResMut<Found>,
    mut cameras: Query<&mut Transform, With<Moves>>,
) {
    for mut place in cameras.iter_mut() {
        place.position.x += 10.0;
    }
    found.update.push(middle(&view));
}

/// What the game moves by 10 to the right in every frame.
#[derive(Clone, Copy)]
struct Moves;
vibe_engine::component!(Moves);

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(InputPlugin);
    app.add_plugin(CameraViewPlugin);
    app.insert_resource(Found::default());
    app.add_system_in(Phase::Input, find_in_input.after(StartOfFrame));
    app.add_system(find_and_move);
    app
}

fn run(app: &mut App) -> &Found {
    for _ in 0..FRAMES {
        app.update();
    }
    app.world().resource::<Found>()
}

fn flat() -> Camera {
    Camera::orthographic(6.0, 0.1, 100.0)
}

// REQ-RND-042, criterion 6
#[test]
fn req_rnd_042_a_frame_finds_points_in_the_picture_that_the_player_sees() {
    let mut app = app();
    app.insert_resource(SIZE);
    let eye = Transform::from_xyz(0.0, 0.0, 10.0);
    app.world_mut().spawn((eye, flat(), Moves));

    // The camera of frame n is drawn at 10 (n + 1), and frame n + 1 finds it there.
    let expected = [10.0, 20.0].map(|x| Some(Vec3::new(x, 0.0, 0.0)));
    let found = run(&mut app);
    assert_eq!(found.input[1..], expected);
    assert_eq!(found.update[1..], expected);
}

// REQ-RND-042, criterion 6
#[test]
fn req_rnd_042_a_camera_under_a_parent_is_found_in_the_world() {
    let mut app = app();
    app.insert_resource(SIZE);
    let world = app.world_mut();
    let parent = world.spawn((Transform::from_xyz(5.0, 7.0, 0.0), Moves));
    let camera = world.spawn((Transform::from_xyz(0.0, 0.0, 10.0), flat()));
    world.set_parent(camera, parent).expect("a parent");

    let found = run(&mut app);
    assert_eq!(found.update[2], Some(Vec3::new(25.0, 7.0, 0.0)));
}

// REQ-RND-042, criterion 7
#[test]
fn req_rnd_042_without_a_picture_or_an_active_camera_there_is_no_view() {
    let mut app = app();
    let eye = Transform::from_xyz(0.0, 0.0, 10.0);
    let camera = app.world_mut().spawn((eye, flat()));
    assert_eq!(run(&mut app).update, [None; FRAMES], "no picture yet");

    app.insert_resource(SIZE);
    assert!(run(&mut app).update[FRAMES..].iter().all(Option::is_some));

    let mut switched = app.world_mut().get_mut::<Camera>(camera).expect("a camera");
    switched.is_active = false;
    assert_eq!(run(&mut app).update[2 * FRAMES..], [None; FRAMES]);
}

// REQ-RND-042, criterion 6: from the window to the world, as a game does it.
#[test]
fn req_rnd_042_the_mouse_is_found_in_the_world() {
    let mut app = app();
    app.insert_resource(SIZE);
    let eye = Transform::from_xyz(1.0, 2.0, 10.0);
    app.world_mut().spawn((eye, flat()));
    app.update();
    let report = WindowReport::PointerMoved {
        x: SIZE.width as f32,
        y: 0.0,
    };
    app.world_mut().send_event(report);
    app.update();

    let mouse = app.world().resource::<Mouse>().position();
    let ray = app.world().resource::<CameraView>().ray(mouse);
    let met = ray.meets_plane(Vec3::ZERO, Vec3::Z);
    let expected = Vec3::new(1.0 + 4.0, 2.0 + 3.0, 0.0);
    assert!(met.is_some_and(|met| met.distance(expected) < 1e-4));
}
