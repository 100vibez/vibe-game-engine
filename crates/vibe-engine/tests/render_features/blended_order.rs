//! Blended objects are drawn in the order of their depth along the view (REQ-RND-040).

use vibe_engine::core::{Name, Transform};
use vibe_engine::ecs::{Entity, World};
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Camera, Mesh, RenderConfig, TextInWorld, TextLook};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::*;

const RED: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const GREEN: Vec3 = Vec3::new(0.0, 1.0, 0.0);
/// Where the cameras are, which look to -Z.
const EYE: Vec3 = Vec3::new(0.0, 0.0, 10.0);

/// A camera without perspective whose view is 12 units high and fits the pictures of the
/// tests. The only place of these tests that depends on how such a camera is described.
fn orthographic() -> Camera {
    Camera::orthographic(12.0, WIDTH as f32 / HEIGHT as f32, 0.1, 100.0)
}

fn perspective() -> Camera {
    Camera::perspective(70.0, WIDTH as f32 / HEIGHT as f32, 0.1, 100.0)
}

/// A world with only a camera.
fn stage(camera: &Camera) -> Option<(TestScene, HeadlessRenderer)> {
    let mut scene = TestScene {
        doc: SceneDocument::new("blended order"),
        eye: EYE,
        target: Vec3::ZERO,
    };
    let eye = scene.doc.spawn("Camera").position_vec(EYE);
    eye.camera(camera.clone()).build();
    let renderer = scene.renderer(&RenderConfig::default())?;
    Some((scene, renderer))
}

/// A thin pane that faces the camera, 4 units wide and high, and lets a fifth of the light
/// behind it through.
fn pane(world: &mut World, position: Vec3, color: Vec3) -> Entity {
    let mut material = glowing(color, 1.0);
    material.base_color.w = 0.8;
    let place = Transform {
        position,
        scale: Vec3::new(4.0, 4.0, 0.01),
        ..Default::default()
    };
    world.spawn((place, Mesh::cube(), material))
}

/// The colour of the pane or the text that is in front, in a new frame. The one in front
/// shows all of itself, and covers a part of the other, which is not larger.
fn in_front((scene, renderer): &mut (TestScene, HeadlessRenderer), name: &str) -> Vec3 {
    let picture = scene.shoot_with(renderer, &format!("req_rnd_040_{name}"), 1);
    let (mut red, mut green) = (0, 0);
    for pixel in picture.image.pixels() {
        let [r, g, b, _] = pixel.0.map(i32::from);
        red += i32::from(r > 100 && r > g + 60 && r > b + 60);
        green += i32::from(g > 100 && g > r + 60 && g > b + 60);
    }
    assert!(red > 100 && green > 100, "{name}: {red} red, {green} green");
    if red > green {
        RED
    } else {
        GREEN
    }
}

// REQ-RND-040, criteria 1 and 2
#[test]
fn req_rnd_040_the_nearer_pane_is_in_front_also_at_the_side() {
    for (projection, camera) in [("flat", orthographic()), ("deep", perspective())] {
        for side in [-1.0, 1.0] {
            for (near, far) in [(RED, GREEN), (GREEN, RED)] {
                let mut stage = require_gpu!(stage(&camera));
                let world = stage.1.world_mut();
                // The near one is at a greater distance from the camera than the far one.
                pane(world, Vec3::new(8.0 * side, 0.0, 1.0), near);
                pane(world, Vec3::new(6.0 * side, 0.0, 0.0), far);
                let name = format!("{projection}_{side}_{}", near.x);
                assert_eq!(in_front(&mut stage, &name), near, "{name}");
            }
        }
    }
}

// REQ-RND-040, criteria 3 and 4
#[test]
fn req_rnd_040_panes_at_the_same_depth_keep_their_order() {
    for (projection, camera) in [("flat", orthographic()), ("deep", perspective())] {
        let mut stage = require_gpu!(stage(&camera));
        let world = stage.1.world_mut();
        let far = Vec3::new(0.0, 0.0, -20.0);
        let before = pane(world, far, Vec3::ZERO);
        let first = pane(world, Vec3::new(1.0, 0.0, 0.0), GREEN);
        let between = pane(world, far, Vec3::ZERO);
        pane(world, Vec3::new(-1.0, 0.0, 0.0), RED);

        // What can happen between two frames, none of which says anything about the panes.
        type Step<'a> = (&'a str, Box<dyn Fn(&mut World) + 'a>);
        let steps: [Step<'_>; 6] = [
            ("at first", Box::new(|_| ())),
            ("the next frame", Box::new(|_| ())),
            ("one less", Box::new(|world| assert!(world.despawn(before)))),
            (
                "a component",
                Box::new(|world| assert!(world.insert(first, Name::new("First")))),
            ),
            (
                "one more",
                Box::new(|world| _ = pane(world, far, Vec3::ZERO)),
            ),
            (
                "one between less",
                Box::new(|world| assert!(world.despawn(between))),
            ),
        ];
        for (index, (what, step)) in steps.iter().enumerate() {
            step(stage.1.world_mut());
            let name = format!("same_{projection}_{index}");
            assert_eq!(in_front(&mut stage, &name), RED, "{projection}: {what}");
        }
    }
}

// REQ-RND-040, criterion 5
#[test]
fn req_rnd_040_texts_in_the_world_have_the_same_order() {
    let text = |color: Vec3| {
        let color = vibe_engine::prelude::Color::rgb(color.x, color.y, color.z);
        let look = TextLook::new(4.0).with_color(color);
        TextInWorld::new("HH").with_look(look).shining(1.0)
    };
    let at = |x: f32, z: f32| Transform::from_position(Vec3::new(x, 0.0, z));
    let mut stage = require_gpu!(stage(&orthographic()));
    let world = stage.1.world_mut();
    let near = world.spawn((text(RED), at(7.5, 1.0)));
    let far = world.spawn((text(GREEN), at(6.0, 0.0)));
    assert_eq!(in_front(&mut stage, "texts"), RED);

    let world = stage.1.world_mut();
    assert!(world.insert(near, at(6.2, 0.0)));
    assert!(world.insert(far, at(6.0, 0.0)));
    assert_eq!(in_front(&mut stage, "texts_same_0"), GREEN);
    assert!(stage.1.world_mut().insert(near, Name::new("First")));
    assert_eq!(in_front(&mut stage, "texts_same_1"), GREEN);
}
