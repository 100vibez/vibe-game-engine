//! What a mesh at places shows beside its shape (REQ-RND-158, criterion 1): the light through
//! a thin leaf, the glow from beside the picture, and whether it is seen and casts a shadow.
//! Each is that of an entity with the mesh at the same place, with nothing else in the scene
//! that could ask the renderer for it.
//!
//! The scenes are drawn offscreen with meshes that are made here. Without a GPU adapter the
//! tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

mod gpu_driver;

mod places_scene;

use image::RgbaImage;
use places_scene::{all, difference, in_one_tile, picture, scene, sheet, FINE, MODEL};
use vibe_engine::assets::{AlphaMode, Model};
use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{
    Bloom, BloomSettings, LightThrough, Material, Mesh, MeshShadow, Place, RenderConfig, Surface,
    Tonemapping,
};

/// The picture of a mesh that stands at `at`: as an entity, or as a place of an entity at the
/// origin. `floor` is whether there is a floor under it.
fn shown(
    (model, config): (&Model, &RenderConfig),
    mesh: &Mesh,
    (at, as_place, floor): (Place, bool, bool),
) -> Option<RgbaImage> {
    let mut renderer = scene(model.clone(), config)?;
    let world = renderer.world_mut();
    if floor {
        let floor = Transform::from_position(Vec3::new(0.0, -1.5, -6.0));
        let floor = floor.with_scale(Vec3::new(30.0, 0.2, 30.0));
        world.spawn((floor, Mesh::cube(), Material::default()));
    }
    if as_place {
        let places = in_one_tile(vec![at]);
        world.spawn((Transform::default(), mesh.clone(), places));
    } else {
        let transform = Transform {
            position: at.position,
            rotation: at.rotation,
            scale: Vec3::splat(at.scale),
        };
        world.spawn((transform, mesh.clone()));
    }
    Some(picture(&mut renderer))
}

// REQ-RND-158, criterion 1, with REQ-RND-154
#[test]
fn req_rnd_158_a_leaf_at_a_place_alone_passes_the_light_behind_it() {
    let mut leaf = sheet(AlphaMode::Opaque);
    leaf.materials[0].diffuse_transmission = 0.6;
    // A material of a model is of metal unless it says so, and metal passes no light.
    leaf.materials[0].metallic = 0.0;
    let mesh = Mesh::asset(MODEL);
    // The side that the camera sees looks down, and the sun shines on the other.
    let at = Place {
        rotation: Quat::from_rotation_x(0.9),
        ..Place::at(Vec3::new(0.0, 0.0, -3.0))
    };
    for surface in [Surface::Deferred, Surface::Forward] {
        let of = |light_through, as_place| {
            let config = RenderConfig {
                surface,
                light_through,
                ..all()
            };
            shown((&leaf, &config), &mesh, (at, as_place, false))
        };
        let Some(dark) = of(LightThrough::None, false) else {
            return;
        };
        for through in [
            LightThrough::None,
            LightThrough::Directional,
            LightThrough::All,
        ] {
            let entity = of(through, false).expect("a GPU");
            let place = of(through, true).expect("a GPU");
            let passes = difference(&entity, &dark);
            println!("{surface:?} {through:?}: the light through adds {passes}");
            assert_eq!(passes > 20, through != LightThrough::None, "{passes}");
            let apart = difference(&entity, &place);
            assert_eq!(apart, 0, "{surface:?} {through:?}");
        }
    }
}

// REQ-RND-158, criterion 1
#[test]
fn req_rnd_158_the_glow_of_a_place_beside_the_picture_is_that_of_an_entity() {
    let mut config = RenderConfig {
        bloom: Bloom::Glow(BloomSettings {
            strength: 100.0,
            ..BloomSettings::default()
        }),
        tonemapping: Tonemapping::Reinhard,
        ..all()
    };
    config.debug.uniform_sky = Some(0.0);
    let dark = places_scene::model(&[FINE], &[]);
    let mut bright = dark.clone();
    bright.materials[0].emissive = [40.0; 3];
    let mesh = Mesh::asset(MODEL);
    // Its middle is outside of the picture. The second one is outside as a whole.
    for x in [5.4, 6.2] {
        let at = Place::at(Vec3::new(x, 0.0, -8.0));
        let of = |ball, as_place| shown((ball, &config), &mesh, (at, as_place, false));
        let Some(entity) = of(&bright, false) else {
            return;
        };
        let place = of(&bright, true).expect("a GPU");
        let without = of(&dark, false).expect("a GPU");
        let glow = difference(&entity, &without);
        println!("at {x}: the glow adds {glow}");
        assert!(glow > 20, "the glow is seen: {glow}");
        assert_eq!(difference(&entity, &place), 0, "at {x}");
    }
}

// REQ-RND-158, criterion 1, with REQ-RND-157
#[test]
fn req_rnd_158_places_are_seen_and_cast_a_shadow_as_their_mesh_says() {
    let ball = places_scene::model(&[FINE], &[]);
    let at = Place::at(Vec3::new(0.0, 0.5, -6.0));
    let of = |shadow, as_place| {
        let mesh = Mesh {
            shadow,
            ..Mesh::asset(MODEL)
        };
        shown((&ball, &all()), &mesh, (at, as_place, true))
    };
    let Some(casts) = of(MeshShadow::Casts, false) else {
        return;
    };
    for shadow in [MeshShadow::Casts, MeshShadow::None, MeshShadow::Only] {
        let entity = of(shadow, false).expect("a GPU");
        let differs = difference(&entity, &casts);
        assert_eq!(differs > 20, shadow != MeshShadow::Casts, "{differs}");
        let place = of(shadow, true).expect("a GPU");
        assert_eq!(difference(&entity, &place), 0, "{shadow:?}");
    }
}
