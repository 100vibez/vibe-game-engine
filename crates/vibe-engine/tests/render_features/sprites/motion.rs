//! Temporal anti-aliasing and sprites that move (REQ-RND-045, criterion 6), also while the
//! camera turns around one that faces it (REQ-RND-068, criterion 5).

use super::stage::*;
use crate::common::*;
use image::Rgba32FImage;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{Material, Mesh, RenderConfig, Smoothing, Sprite, SpriteFacing};

/// How many frames a sprite moves.
const FRAMES: u32 = 20;

/// A picture of thin lines in front of a black wall that stands still. Nothing but the sprite
/// itself can tell how it moves.
fn stage(view: View) -> Option<Stage> {
    let lines = picture(33, 33, |x, y| {
        let is_line = x % 8 == 0 || y % 8 == 0;
        [255, 255, 255, if is_line { 255 } else { 0 }]
    });
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..plain()
    };
    let mut stage = Stage::with(view, &[("lines.png", lines)], &config)?;
    let wall = Transform {
        position: Vec3::new(0.0, 0.0, -20.0),
        scale: Vec3::new(900.0, 900.0, 2.0),
        ..Default::default()
    };
    let world = stage.renderer.world_mut();
    world.spawn((wall, Mesh::cube(), matte(0.0, 0.0, 0.0)));
    Some(stage)
}

fn light_of(stage: &mut Stage) -> Rgba32FImage {
    stage.renderer.render_hdr(1).expect("a frame should render")
}

/// What a test puts in the middle of the world: a sprite, or a solid quad. Returns its entity,
/// whose place `step` changes.
type Spawn<'a> = &'a dyn Fn(&mut Stage) -> Entity;

/// The light of the last frame of the motion, and of a frame after it has settled. `step` moves
/// what `spawn` makes, or the camera, to a frame, from 0 to [`FRAMES`].
fn pictures(
    view: View,
    spawn: Spawn,
    step: &impl Fn(&mut Stage, Entity, f32),
) -> Option<[Rgba32FImage; 2]> {
    let mut stage = stage(view)?;
    let entity = spawn(&mut stage);
    step(&mut stage, entity, 0.0);
    stage.renderer.run(16).expect("frames should render");
    let mut moving = None;
    for frame in 1..=FRAMES {
        step(&mut stage, entity, frame as f32);
        moving = Some(light_of(&mut stage));
    }
    stage.renderer.run(32).expect("frames should render");
    Some([moving?, light_of(&mut stage)])
}

/// The light that a moving sprite leaves where it is not, and the light that it lacks where it
/// is, as parts of the light that it has when it stands still at the end.
///
/// The light of the wall is taken from the same frames without the sprite: while the camera
/// turns, the wall itself is not as it is when it has settled (#880).
fn trail(view: View, spawn: Spawn, step: impl Fn(&mut Stage, Entity, f32)) -> Option<(f32, f32)> {
    let [moving, still] = pictures(view, spawn, &step)?;
    let nothing = |stage: &mut Stage| stage.renderer.world_mut().spawn(Transform::default());
    let [wall_moving, wall] = pictures(view, &nothing, &step)?;

    let seen = |picture: &Rgba32FImage, wall: &Rgba32FImage, x, y| {
        picture.get_pixel(x, y).0[1] - wall.get_pixel(x, y).0[1]
    };
    let (mut behind, mut lost, mut all) = (0.0, 0.0, 0.0);
    for (x, y) in (1..HEIGHT - 1).flat_map(|y| (1..WIDTH - 1).map(move |x| (x, y))) {
        let around = (0..9).map(|i| seen(&still, &wall, x + i % 3 - 1, y + i / 3 - 1));
        let (moving, still) = (seen(&moving, &wall_moving, x, y), seen(&still, &wall, x, y));
        if around.fold(0.0, f32::max) < 0.01 {
            behind += moving.abs();
        }
        lost += (still - moving).max(0.0);
        all += still;
    }
    assert!(all > 300.0, "the lines are seen: {all}");
    Some((behind / all, lost / all))
}

/// Makes a sprite that stands in the middle of the world.
fn standing(sprite: Sprite) -> impl Fn(&mut Stage) -> Entity {
    move |stage| stage.add(sprite.clone(), Transform::default())
}

#[test]
fn req_rnd_045_a_sprite_that_moves_leaves_no_trail() {
    type Place = fn(f32) -> Transform;
    let ways: [(&str, Place); 2] = [
        ("to the side", |frame| at((frame - 20.0) * 2.3, 0.0, 0.0)),
        ("turning", |frame| {
            let angle = (frame - 20.0) * 0.04;
            at(20.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(angle))
        }),
    ];
    for view in VIEWS {
        for (name, place) in ways {
            let moved = |stage: &mut Stage, entity: Entity, frame: f32| {
                let world = stage.renderer.world_mut();
                *world.get_mut::<Transform>(entity).expect("the sprite") = place(frame);
            };
            let (behind, lost) = require_gpu!(trail(view, &standing(lines()), moved));
            println!("{view:?}, {name}: {behind} behind, {lost} lost");
            assert!(behind < 0.01, "{view:?}, {name}: {behind} is behind");
            // Measured: 0.030 to 0.035; 0.049 to 0.056 when the motion is drawn only one pixel
            // around the sprite (#898), and 0.5 when the pass does not draw it.
            assert!(lost < 0.15, "{view:?}, {name}: {lost} is lost");
        }
    }
}

/// How many pixels of the picture of the lines make a unit of the world.
const PIXELS_PER_UNIT: f32 = 0.7;

fn lines() -> Sprite {
    Sprite::new("lines.png").with_pixels_per_unit(PIXELS_PER_UNIT)
}

/// A solid quad with holes that shows the lines, as large as their sprite. It lies in the plane
/// XZ, and [`FACING_Z`] turns it to +Z, where the camera is.
fn solid_lines(stage: &mut Stage) -> Entity {
    let material = Material {
        emissive: Vec3::ONE,
        emissive_intensity: 1.0,
        ..matte(0.0, 0.0, 0.0)
    }
    .with_base_color_texture("lines.png")
    .with_emissive_texture("lines.png")
    .with_alpha_cutoff(0.5);
    let side = 33.0 / PIXELS_PER_UNIT;
    let place = Transform::default().with_scale(Vec3::new(side, 1.0, side));
    let world = stage.renderer.world_mut();
    world.spawn((place, Mesh::plane(), material))
}

const FACING_Z: Quat = Quat::from_xyzw(
    std::f32::consts::FRAC_1_SQRT_2,
    0.0,
    0.0,
    std::f32::consts::FRAC_1_SQRT_2,
);

/// Moves the camera around the sprite, which stays in the middle of the screen. With
/// `turned_by_game`, the game turns it to the camera itself, from that rotation.
fn around(view: View, turned_by_game: Option<Quat>) -> impl Fn(&mut Stage, Entity, f32) {
    move |stage, entity, frame| {
        let turn = Quat::from_rotation_y((frame - FRAMES as f32) * 0.03);
        stage.renderer.move_camera(turn * view.eye(), turn);
        if let Some(start) = turned_by_game {
            let world = stage.renderer.world_mut();
            let place = world.get_mut::<Transform>(entity);
            place.expect("the sprite").rotation = turn * start;
        }
    }
}

// REQ-RND-045, criterion 6
#[test]
fn req_rnd_045_a_sprite_leaves_no_more_trail_than_a_solid_surface_while_the_camera_turns() {
    for view in VIEWS {
        let by_game = Some(Quat::IDENTITY);
        let sprite = require_gpu!(trail(view, &standing(lines()), around(view, by_game)));
        let solid = require_gpu!(trail(view, &solid_lines, around(view, Some(FACING_Z))));
        println!("{view:?}: sprite {sprite:?}, solid quad {solid:?} (behind, lost)");
        // Measured: 0.00005 behind without perspective and 0.00007 with it, 0.00012 and
        // 0.00016 for the quad; 0.017 to 0.021 for both when the wall is taken from a settled
        // frame, since the light of the wall lags while the camera turns (#880).
        let (behind, solid_behind) = (sprite.0, solid.0);
        assert!(behind < 0.001, "{view:?}: {behind} is behind");
        assert!(
            behind < solid_behind + 0.0002,
            "{view:?}: {behind} is behind the sprite, {solid_behind} behind the quad"
        );
        // Measured: 0.0035 for the sprite, 0.008 for the quad; 0.042 to 0.045 for the sprite
        // when its motion is drawn only one pixel around it, since temporal anti-aliasing then
        // takes the motion of the wall for pixels at the edges of its lines (#898).
        let (lost, solid_lost) = (sprite.1, solid.1);
        assert!(
            lost < 0.01 && lost < solid_lost + 0.002,
            "{view:?}: the sprite lacks {lost} of its light, the quad {solid_lost}"
        );
    }
}

// REQ-RND-068, criterion 5
#[test]
fn req_rnd_068_a_sprite_that_faces_the_camera_leaves_no_trail() {
    for view in VIEWS {
        let turned = around(view, Some(Quat::IDENTITY));
        let by_game = require_gpu!(trail(view, &standing(lines()), turned));
        for facing in [SpriteFacing::Camera, SpriteFacing::CameraUpright] {
            let facing_lines = standing(lines().with_facing(facing));
            let (behind, lost) = require_gpu!(trail(view, &facing_lines, around(view, None)));
            println!("{view:?}, {facing:?}: {behind} behind, {lost} lost; by the game {by_game:?}");
            // Measured: 0.00005 to 0.00007 behind, also by the game; 0.0035 lost (0.042 to
            // 0.045 before #898), and 0.075 in #879 when the place before is turned with the
            // axes of this frame.
            assert!(behind < 0.001, "{view:?}, {facing:?}: {behind} is behind");
            assert!(
                (behind - by_game.0).abs() < 0.002,
                "{view:?}, {facing:?}: {behind}"
            );
            assert!(
                (lost - by_game.1).abs() < 0.01,
                "{view:?}, {facing:?}: {lost} is lost"
            );
        }
    }
}
