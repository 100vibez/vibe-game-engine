//! Sprites that turn to the camera in a 3D scene (REQ-RND-068).

use super::stage::*;
use crate::common::*;
use crate::texture_settings::File;
use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{DirectionalLight, Mesh, Sprite, SpriteFacing};

const ART: [&str; 2] = ["art.png", "art.png.vmeta"];
/// How many units of the world a pixel of the picture covers.
const PIXEL: f32 = 8.0;

/// Another colour for each pixel of a picture of 4 × 2 pixels.
fn color(x: u32, y: u32) -> [u8; 3] {
    [
        (20 + x * 70) as u8,
        (5 + y * 120) as u8,
        (250 - x * 60) as u8,
    ]
}

fn art() -> [File; 2] {
    let pixel = |x, y| {
        let [r, g, b] = color(x, y);
        [r, g, b, 255]
    };
    pixel_art(ART, picture(4, 2, pixel))
}

fn sprite(facing: SpriteFacing) -> Sprite {
    Sprite::new(ART[0])
        .with_pixels_per_unit(1.0 / PIXEL)
        .with_facing(facing)
}

/// A turn of the entity that a sprite that faces the camera does not follow.
fn askew() -> Transform {
    Transform::default().with_rotation(Quat::from_rotation_y(2.0) * Quat::from_rotation_x(0.4))
}

/// The rotation of a camera at `eye` that looks at the middle of the world.
fn looking(eye: Vec3) -> Quat {
    Quat::from_mat4(&look_at_mat4(eye, Vec3::ZERO, Vec3::Y).inverse())
}

/// Puts the camera at `eye`, at the distance of the view from the middle of the world, and
/// looks at the middle.
fn look_from(stage: &mut Stage, view: View, eye: Vec3) {
    let eye = eye.normalize() * view.distance();
    stage.renderer.move_camera(eye, looking(eye));
    stage.scene.eye = eye;
}

/// Checks that the screen has each pixel of the picture at the place that `place` gives for its
/// middle, which is counted in pixels of the picture from its top left corner.
#[track_caller]
fn shows_art(screen: &Screen, what: &str, place: impl Fn(f32, f32) -> [f32; 2]) {
    for (x, y) in (0..2).flat_map(|y| (0..4).map(move |x| (x, y))) {
        let place = place(x as f32 + 0.5, y as f32 + 0.5);
        screen.shows(place, color(x, y), &format!("{what}, pixel {x} {y}"));
    }
}

/// Places of the camera around the middle of the world, also behind and above it.
const SIDES: [[f32; 3]; 4] = [
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 0.0],
    [-0.3, 0.0, -1.0],
    [-2.0, 3.0, -2.0],
];

// REQ-RND-068, criteria 1 and 3
#[test]
fn req_rnd_068_a_sprite_that_faces_the_camera_is_seen_from_every_side_as_from_the_front() {
    let middle = |x: f32, y: f32| [(x - 2.0) * PIXEL, (1.0 - y) * PIXEL];
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &art()));
        let facing = sprite(SpriteFacing::Camera);
        let corner = Sprite {
            mirror_x: true,
            ..facing.clone().with_anchor([0.0, 0.0])
        };
        let large = askew().with_scale(Vec3::new(2.0, 1.0, 1.0));
        for side in SIDES {
            look_from(&mut stage, view, Vec3::from(side));
            let what = format!("{view:?} from {side:?}");
            let screen = stage.alone(facing.clone(), askew());
            shows_art(&screen, &what, middle);
            // It turns around its anchor, mirrored, and keeps the scale of its entity.
            let screen = stage.alone(corner.clone(), large);
            shows_art(&screen, &format!("{what}, mirrored"), |x, y| {
                [-x * 2.0 * PIXEL, -y * PIXEL]
            });
        }
    }
}

// REQ-RND-068, criterion 2
#[test]
fn req_rnd_068_an_upright_sprite_turns_around_y_and_stays_upright() {
    let view = View::Deep;
    let mut stage = require_gpu!(Stage::new(view, &art()));
    let standing = sprite(SpriteFacing::CameraUpright).with_anchor([0.5, 1.0]);
    let entity = stage.add(standing, askew());
    // From every side at its height, it is seen from the front.
    for side in [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [-0.3, 0.0, -1.0]] {
        look_from(&mut stage, view, Vec3::from(side));
        let screen = stage.shoot();
        shows_art(&screen, &format!("from {side:?}"), |x, y| {
            [(x - 2.0) * PIXEL, (2.0 - y) * PIXEL]
        });
    }
    // From above, it stands up in the world, turned to the camera around Y, and looks shorter.
    for side in [[0.6, 1.2, 0.8], [-1.0, 2.0, 0.3]] {
        let eye = Vec3::from(side);
        look_from(&mut stage, view, eye);
        let shot = stage
            .scene
            .shoot_with(&mut stage.renderer, "upright_from_above", 1);
        let level = Vec3::Y.cross(eye).normalize();
        for (x, y) in (0..2).flat_map(|y| (0..4).map(move |x| (x, y))) {
            let place = level * (x as f32 - 1.5) * PIXEL + Vec3::Y * (1.5 - y as f32) * PIXEL;
            let (column, row) = shot.pixel(place);
            let [r, g, b, _] = shot.image.get_pixel(column, row).0;
            let what = format!("from {side:?}, pixel {x} {y} at {column} {row}");
            assert!(
                is_near([r, g, b], color(x, y), 1),
                "{what}: {:?}",
                [r, g, b]
            );
        }
    }
    assert!(stage.renderer.world_mut().despawn(entity));
}

/// A rectangle of `size` units in one colour that faces the camera.
fn plate(color: [u8; 3], size: f32) -> Sprite {
    let [r, g, b] = color.map(light);
    Sprite::default()
        .with_color([r, g, b, 1.0])
        .with_pixels_per_unit(1.0 / size)
        .with_facing(SpriteFacing::Camera)
}

// REQ-RND-068, criterion 4
#[test]
fn req_rnd_068_a_sprite_that_faces_the_camera_keeps_its_depth() {
    let view = View::Deep;
    let mut stage = require_gpu!(Stage::new(view, &[]));
    look_from(&mut stage, view, Vec3::X);
    let world = stage.renderer.world_mut();
    // A glowing cube between the camera and the sprites, and a sun without light, so that the
    // cube shows its glow alone.
    let cube = Transform::from_position(Vec3::new(60.0, 0.0, 0.0)).with_scale(Vec3::splat(20.0));
    world.spawn((cube, Mesh::cube(), glowing(Vec3::new(0.0, 1.0, 0.0), 1.0)));
    let dark = DirectionalLight::default().with_intensity(0.0);
    world.spawn((Transform::default(), dark));
    // The red sprite is nearer than the blue one, which is larger.
    stage.add(plate(RED, 40.0), askew());
    stage.add(plate(BLUE, 100.0), at(-40.0, 0.0, 0.0));
    let screen = stage.shoot();
    let cube_color = screen.at(0.5, 0.5);
    assert!(is_near(cube_color, GREEN, 12), "the cube: {cube_color:?}");
    screen.shows([17.0, 0.5], RED, "the nearer sprite");
    screen.shows([-17.0, 10.5], RED, "the nearer sprite");
    screen.shows([32.0, 0.5], BLUE, "the farther sprite");
}

// REQ-RND-068, criterion 5
#[test]
fn req_rnd_068_a_sprite_that_faces_the_camera_sends_nothing_while_the_camera_moves() {
    let view = View::Deep;
    let sent = |facing: SpriteFacing| {
        let mut stage = Stage::new(view, &art())?;
        stage.add(sprite(facing), askew());
        stage.renderer.run(3).expect("frames should render");
        let mut bytes = Vec::new();
        for frame in 1..6 {
            let turn = Quat::from_rotation_y(frame as f32 * 0.2);
            look_from(&mut stage, view, turn * Vec3::new(0.0, 0.5, 1.0));
            stage.renderer.run(1).expect("a frame should render");
            bytes.push(stage.renderer.frame_counts().uploaded_bytes);
        }
        Some(bytes)
    };
    let fixed = require_gpu!(sent(SpriteFacing::Entity));
    for facing in [SpriteFacing::Camera, SpriteFacing::CameraUpright] {
        // The views of the frame are sent, and no row: as for a sprite that does not turn.
        let turned = require_gpu!(sent(facing));
        assert_eq!(turned, fixed, "{facing:?}");
    }
}
