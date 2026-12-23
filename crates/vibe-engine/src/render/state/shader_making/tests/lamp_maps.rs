//! The shadow maps of a still lamp are kept from frame to frame (REQ-RND-092), and the objects
//! of a new scene come in frames that run no passes (ADR-0172).

use vibe_core::ecs::Entity;
use vibe_renderer::Material;

use super::*;

/// A stage with shared maps for its lamps and a picture that is not too bright.
fn stage() -> Option<Stage> {
    let mut stage = Stage::new()?;
    let config = RenderConfig {
        lamp_shadows: LampShadows::SharedMaps { resolution: 512 },
        output: OutputSettings {
            exposure: -1.0,
            ..Default::default()
        },
        ..Default::default()
    };
    stage.state.update_pipeline_config(config);
    stage.state.rebuild_pipeline();
    Some(stage)
}

/// Puts a wall before the camera and a cube at `caster` between it and the lamp.
fn put_wall(world: &mut World, caster: Vec3) -> [Entity; 2] {
    let mut wall = Transform::from_xyz(0.0, 0.0, -2.0);
    wall.scale = Vec3::new(9.0, 9.0, 0.2);
    [wall, Transform::from_position(caster)]
        .map(|place| world.spawn((place, Mesh::cube(), Material::default())))
}

fn put_lamp(world: &mut World) -> Entity {
    let light = PointLight::new(Vec3::ONE, 20.0).with_intensity(300.0);
    world.spawn((Transform::from_xyz(0.0, 0.0, 6.0), light.with_shadows(true)))
}

/// How many pixels of the two pictures differ.
fn differing(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    a.pixels().zip(b.pixels()).filter(|(a, b)| a != b).count()
}

/// The first seen picture of a scene that takes the place of another, with the same lamp or a
/// new one, and the stage it is of.
fn picture_after_a_change(mut game: Stage, same_lamp: bool) -> (image::RgbaImage, Stage) {
    let old = put_wall(&mut game.world, Vec3::new(-2.0, 1.0, 1.0));
    let lamp = put_lamp(&mut game.world);
    game.prepare();
    (0..4).for_each(|_| game.draw(PictureUse::Shown));
    assert_eq!(game.state.frame_counts().lamp_maps, [0; 8], "maps are kept");
    game.draw(PictureUse::Kept);

    old.map(|entity| game.world.despawn(entity));
    put_wall(&mut game.world, Vec3::new(2.0, -1.0, 1.0));
    if !same_lamp {
        game.world.despawn(lamp);
        put_lamp(&mut game.world);
    }
    // Needs a shader that the scene before did not.
    game.world.insert_resource(FogSettings {
        enabled: true,
        density: 0.0001,
        ..Default::default()
    });
    game.draw(PictureUse::Covered);
    assert!(game.state.waits_for_shaders(), "the passes miss this frame");
    game.prepare();
    game.draw(PictureUse::Shown);
    (game.picture(), game)
}

#[test]
fn req_scene_045_kept_lamp_maps_are_right_in_the_first_picture_of_a_scene() {
    for same_lamp in [true, false] {
        let Some(game) = stage() else {
            return;
        };
        let (first, mut game) = picture_after_a_change(game, same_lamp);

        // The same world in a renderer that never drew another one.
        let mut fresh = stage().expect("there was one");
        std::mem::swap(&mut fresh.world, &mut game.world);
        fresh.prepare();
        fresh.draw(PictureUse::Shown);
        let expected = fresh.picture();
        let wrong = differing(&first, &expected);
        assert_eq!(wrong, 0, "pixels differ, same lamp: {same_lamp}");

        let mut lights = fresh.world.query::<&mut PointLight>();
        for mut light in lights.iter_mut(&mut fresh.world) {
            light.cast_shadows = false;
        }
        fresh.draw(PictureUse::Shown);
        let shadow = differing(&expected, &fresh.picture());
        assert!(shadow > 50, "the shadow is seen: {shadow} pixels");
    }
}
