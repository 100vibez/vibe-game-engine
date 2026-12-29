//! Places of a mesh whose material has holes, or is blended, and the places on a map of the sun
//! that is kept (REQ-RND-158, criteria 1 and 7).
//!
//! The scenes are drawn offscreen with meshes that are made here. Without a GPU adapter the
//! tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

mod gpu_driver;

mod places_scene;

use image::RgbaImage;
use places_scene::{
    all, difference, frame, in_one_tile, look_from, model, picture, place, scene, sheet, square,
    triangles, FINE, MODEL, RADIUS,
};
use vibe_engine::assets::AlphaMode;
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{Mesh, Place, Places};

/// The pictures of sheets with a material at 25 places: as entities, and as places of one.
fn pictures(alpha: AlphaMode) -> Option<(RgbaImage, RgbaImage)> {
    let spots = square(25);
    let mut as_entities = scene(sheet(alpha), &all())?;
    for spot in &spots {
        let at = Transform {
            position: spot.position,
            rotation: spot.rotation,
            scale: Vec3::splat(spot.scale),
        };
        as_entities.world_mut().spawn((at, Mesh::asset(MODEL)));
    }
    let mut as_places = scene(sheet(alpha), &all())?;
    place(&mut as_places, Places::new(spots));
    look_from(&mut as_entities, 3.0);
    look_from(&mut as_places, 3.0);
    Some((picture(&mut as_entities), picture(&mut as_places)))
}

/// The picture of the scene without anything in it.
fn nothing() -> RgbaImage {
    let mut renderer = scene(sheet(AlphaMode::Opaque), &all()).expect("a GPU");
    look_from(&mut renderer, 3.0);
    picture(&mut renderer)
}

/// How many pixels of two pictures are not alike.
fn unlike(a: &RgbaImage, b: &RgbaImage) -> usize {
    let pairs = a.pixels().zip(b.pixels());
    let unlike = pairs.filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8));
    unlike.count()
}

// REQ-RND-158, criterion 1
#[test]
fn req_rnd_158_places_show_the_holes_that_entities_show() {
    let cut = AlphaMode::Mask { cutoff: 0.5 };
    let Some((entities, places)) = pictures(cut) else {
        return;
    };
    assert_eq!(difference(&entities, &places), 0);
    // The holes are there: the sheets without them cover more of the picture.
    let (solid, _) = pictures(AlphaMode::Opaque).expect("a GPU");
    let nothing = nothing();
    let (with_holes, without) = (unlike(&places, &nothing), unlike(&solid, &nothing));
    assert!(with_holes > 300, "{with_holes} pixels show the sheets");
    assert!(
        with_holes * 5 < without * 4,
        "{with_holes} pixels with holes, {without} without"
    );
}

// REQ-RND-158, criterion 1
#[test]
fn req_rnd_158_a_mesh_that_is_blended_is_not_drawn_at_places() {
    let Some((entities, places)) = pictures(AlphaMode::Blend) else {
        return;
    };
    let nothing = nothing();
    // Entities with it are drawn, so the picture of the places is empty for no other reason.
    let shown = unlike(&entities, &nothing);
    assert!(shown > 300, "{shown} pixels show the blended sheets");
    assert_eq!(difference(&places, &nothing), 0);
}

fn in_maps(frame: &FrameCounts) -> u64 {
    frame.sun_maps.iter().map(|map| map.triangles).sum()
}

// REQ-RND-158, criterion 7
#[test]
fn req_rnd_158_a_map_of_the_sun_that_is_kept_has_the_places_of_where_it_was_made() {
    // One place, of which nothing is drawn from 10 m on. The box of its tile is as far from
    // the camera as `look_from` says.
    let at = |distance: f32| {
        let mut renderer = scene(model(&[FINE], &[]), &all())?;
        let spot = Place {
            scale: RADIUS,
            ..Place::at(Vec3::new(1.0, 0.0, 2.0))
        };
        place(&mut renderer, in_one_tile(vec![spot]).thinned(5.0, 10.0));
        look_from(&mut renderer, distance);
        let frame = frame(&mut renderer);
        Some((renderer, frame))
    };
    let Some((mut renderer, first)) = at(10.1) else {
        return;
    };
    assert_eq!((first.camera.triangles, in_maps(&first)), (0, 0));
    // The camera comes 0.2 m nearer and draws it. The maps were made where the camera was,
    // and are kept: the thing has no shadow yet.
    look_from(&mut renderer, 9.9);
    let second = frame(&mut renderer);
    assert_eq!(second.camera.triangles, triangles(FINE));
    assert_eq!(in_maps(&second), 0);
    // Maps that are made there have it.
    let (_, fresh) = at(9.9).expect("a GPU");
    assert!(in_maps(&fresh) > 0, "{fresh:?}");
    // And so have the kept ones, when the camera has left the place where they were made.
    look_from(&mut renderer, 9.9 - 40.0 * RADIUS);
    let third = frame(&mut renderer);
    assert!(in_maps(&third) > 0, "{third:?}");
}
