//! What is in front of what (REQ-RND-045, criteria 1 and 2).

use super::stage::*;
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3, Vec4};
use vibe_engine::renderer::{DirectionalLight, Mesh, Sprite, TextInWorld, TextLook};

/// A rectangle of `size` units in one colour.
fn plate(color: [u8; 3], size: f32) -> Sprite {
    let [r, g, b] = color.map(light);
    Sprite::default()
        .with_color([r, g, b, 1.0])
        .with_pixels_per_unit(1.0 / size)
}

#[test]
fn req_rnd_045_the_nearer_sprite_is_in_front_and_then_the_later_entity() {
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &[]));
        // The near one at the side is at a greater distance from the camera than the far one.
        stage.add(plate(RED, 40.0), at(100.0, 0.0, 1.0));
        stage.add(plate(GREEN, 40.0), at(90.0, 0.0, 0.0));
        // At the same depth, in the order of the entities.
        stage.add(plate(GREEN, 40.0), at(-100.0, 0.0, 0.0));
        stage.add(plate(RED, 40.0), at(-90.0, 0.0, 0.0));
        for _ in 0..3 {
            let screen = stage.shoot();
            screen.shows([95.0, 0.5], RED, "the nearer one");
            screen.shows([-95.0, 0.5], RED, "the later one");
            screen.shows([75.0, 0.5], GREEN, "the far one, beside");
        }

        // From behind, the far one is in front.
        let behind = Quat::from_rotation_y(std::f32::consts::PI);
        stage.renderer.move_camera(-view.eye(), behind);
        stage.shoot().shows([-95.0, 0.5], GREEN, "from behind");
    }
}

#[test]
fn req_rnd_045_solid_objects_hide_sprites_and_sprites_hide_no_solid_object() {
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &[]));
        let cube = |z: f32| Transform {
            position: Vec3::new(0.0, 0.0, z),
            scale: Vec3::new(20.0, 20.0, 2.0),
            ..Default::default()
        };
        let solid = glowing(Vec3::new(0.0, 1.0, 0.0), 1.0);
        let world = stage.renderer.world_mut();
        let cube = world.spawn((cube(10.0), Mesh::cube(), solid));
        // A sun without light: a scene without any light gets one of π lux from the engine
        // (ADR-0040), which the black cube would reflect. So the cube shows its glow alone.
        let dark = DirectionalLight::default().with_intensity(0.0);
        world.spawn((Transform::default(), dark));
        stage.add(plate(RED, 40.0), Transform::default());
        let screen = stage.shoot();
        let cube_color = screen.at(0.5, 0.5);
        assert!(is_near(cube_color, GREEN, 12), "the cube: {cube_color:?}");
        screen.shows([17.0, 0.5], RED, "the sprite beside it");

        let world = stage.renderer.world_mut();
        let mut place = world.get_mut::<Transform>(cube).expect("the cube");
        place.position.z = -10.0;
        stage.shoot().shows([0.5, 0.5], RED, "the sprite in front");
    }
}

/// Two sprites that cross show the order of their entities everywhere: neither hides a part of
/// the other through the depth.
#[test]
fn req_rnd_045_a_sprite_writes_no_depth() {
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &[]));
        let turned = |angle| Transform::default().with_rotation(Quat::from_rotation_y(angle));
        stage.add(plate(GREEN, 60.0), turned(0.5));
        stage.add(plate(RED, 60.0), turned(-0.5));
        let screen = stage.shoot();
        screen.shows([-15.0, 0.5], RED, "left");
        screen.shows([15.0, 0.5], RED, "right");
    }
}

#[test]
fn req_rnd_045_sprites_are_over_transparent_objects_and_behind_texts() {
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &[]));
        let mut glass = glowing(Vec3::new(0.0, 1.0, 0.0), 1.0);
        glass.base_color = Vec4::new(0.0, 0.0, 0.0, 0.8);
        let pane = Transform {
            position: Vec3::new(0.0, 0.0, 10.0),
            scale: Vec3::new(60.0, 60.0, 1.0),
            ..Default::default()
        };
        let world = stage.renderer.world_mut();
        world.spawn((pane, Mesh::cube(), glass));
        let text = TextInWorld::new("\u{2588}")
            .with_look(TextLook::new(30.0).with_color([0.0, 0.0, 1.0, 1.0]))
            .shining(1.0);
        world.spawn((text, at(0.0, 0.0, -1.0)));
        stage.add(plate(RED, 50.0), Transform::default());
        let screen = stage.shoot();
        screen.shows([20.0, 20.0], RED, "over the glass");
        let blue = screen.0.pixels().filter(|pixel| pixel.0[2] > 200).count();
        assert!(blue > 50, "{view:?}: {blue} pixels of the text");
    }
}
