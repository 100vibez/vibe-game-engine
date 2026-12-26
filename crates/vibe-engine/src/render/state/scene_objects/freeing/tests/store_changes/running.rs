//! A running game takes the copies that are finished and waits for none (REQ-ASSET-009).
//! What a game changes in a store is still drawn in every frame: with the copy of before,
//! until the copy of the new data is there (REQ-ASSET-030, criterion 3).

use std::collections::BTreeSet;
use std::path::PathBuf;

use vibe_assets::{ModelMaterial, ModelTexture};

use super::*;
use crate::render::textures::Picture;

/// Does frames a millisecond apart until `done` says yes, and panics if it never does.
fn frames_until(
    state: &mut RenderState,
    world: &mut World,
    mut done: impl FnMut(&RenderState, &World) -> bool,
) {
    for _ in 0..5000 {
        update(state, world);
        if done(state, world) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the copies did not arrive");
}

/// A state that takes copies as a running game does, and has drawn the model of one
/// triangle and the cube with the picture of 4 pixels.
fn running() -> Option<(RenderState, World, [Entity; 2])> {
    let mut state = state()?;
    state.take_copies_within(Duration::ZERO);
    let mut world = World::new();
    let entities = spawn(&mut world);
    update(&mut state, &mut world);
    load(&mut world);
    frames_until(&mut state, &mut world, |state, world| {
        let has_both = indices(state, entities[0]) == 3 && texture_size(state, world).is_some();
        has_both && state.pending_copies() == 0
    });
    Some((state, world, entities))
}

// REQ-ASSET-030, criterion 7
#[test]
fn req_asset_030_a_model_that_changes_in_every_frame_is_drawn_in_every_frame() {
    let Some((mut state, mut world, [model, _])) = running() else {
        return;
    };
    let [of_model, _] = named(&world).map(|named| named.id());
    let mut shown = BTreeSet::new();
    let mut frame = 1;
    // At least 20 frames, and on until a shape of these frames was drawn.
    while frame < 21 || shown.len() < 2 {
        frame += 1;
        assert!(frame < 5000, "only the first shape is drawn: {shown:?}");
        let shaped = models(&mut world).get_mut(&Handle::new(of_model));
        *shaped.expect("the model") = triangles(frame);
        update(&mut state, &mut world);
        let drawn = indices(&state, model) / 3;
        assert!(drawn >= 1, "frame {frame}: the model is not drawn");
        let newest = shown.last().copied().unwrap_or(1);
        assert!(
            (newest..=frame).contains(&drawn),
            "frame {frame}: {drawn} triangles after {newest}"
        );
        shown.insert(drawn);
        std::thread::sleep(Duration::from_millis(1));
    }
    // The game stops: the last shape is shown, and one copy is kept.
    frames_until(&mut state, &mut world, |state, _| {
        indices(state, model) == 3 * frame && state.pending_copies() == 0
    });
    assert_eq!(state.models.len(), 1);
}

// REQ-ASSET-030, criterion 3
#[test]
fn req_asset_030_the_copy_of_before_is_drawn_until_the_copy_of_the_new_data_is_there() {
    for way in WAYS {
        let Some((mut state, mut world, [model, cube])) = running() else {
            return;
        };
        let (old, kept) = (weak_buffers(&state, model), copies(&state));
        replace(&mut world, way, 2);
        let mut newest = (3, [4, 4]);
        let (start, mut frames) = (Instant::now(), 0);
        frames_until(&mut state, &mut world, |state, world| {
            frames += 1;
            let drawn = indices(state, model);
            let size = texture_size(state, world).unwrap_or_default();
            assert!(
                matches!(drawn, 3 | 6) && drawn >= newest.0,
                "{way:?}: {drawn} indices"
            );
            assert!(
                matches!(size, [4, 4] | [8, 8]) && size >= newest.1,
                "{way:?}: {size:?}"
            );
            let table = state.objects.read().expect("the table");
            let with_picture = |o: &DrawObject| o.entity == cube && o.material.is_some();
            assert!(table.objects().iter().any(with_picture), "{way:?}");
            newest = (drawn, size);
            newest == (6, [8, 8]) && state.pending_copies() == 0
        });
        let waited = start.elapsed();
        eprintln!(
            "{way:?}: both new copies are drawn in frame {frames} after the change, {waited:?}"
        );
        // Nothing of the data of before is kept.
        let now = copies(&state);
        assert_eq!((now.0, now.1, now.3), (kept.0, kept.1, kept.3), "{way:?}");
        let released = old.iter().all(|buffer| buffer.upgrade().is_none());
        assert!(released, "{way:?}: something still holds the old mesh");
    }
}

// REQ-ASSET-030, criterion 3
#[test]
fn req_asset_030_a_copy_of_data_that_left_the_store_is_never_shown() {
    let Some(mut state) = state() else {
        return;
    };
    state.take_copies_within(Duration::ZERO);
    let mut world = World::new();
    let [model, _] = spawn(&mut world);
    update(&mut state, &mut world);
    load(&mut world);
    update(&mut state, &mut world);
    assert_eq!(state.pending_copies(), 2, "threads make the two copies");

    // The game takes both out while the threads work, and a frame is drawn without them.
    let [of_model, of_image] = named(&world).map(|named| named.id());
    assert!(models(&mut world).remove(&Handle::new(of_model)).is_some());
    assert!(images(&mut world).remove(&Handle::new(of_image)).is_some());
    update(&mut state, &mut world);
    assert_eq!(indices(&state, model), 0);

    // Other data comes under the handles: only that is ever shown.
    models(&mut world).insert_with_id(of_model, triangles(2));
    images(&mut world).insert_with_id(of_image, picture_of(8));
    frames_until(&mut state, &mut world, |state, world| {
        let (drawn, size) = (indices(state, model), texture_size(state, world));
        assert!(matches!(drawn, 0 | 6), "{drawn} indices");
        assert!(matches!(size, None | Some([8, 8])), "{size:?}");
        drawn == 6 && size.is_some() && state.pending_copies() == 0
    });
    assert!(state.copies.old_models.is_empty() && state.copies.old_textures.is_empty());
}

/// A model asks for the texture of its glass itself, so it is made again when a picture
/// file of that texture changes. The model and its glass are drawn all the time.
// REQ-ASSET-030, criterion 3
#[test]
fn req_asset_030_the_glass_of_a_model_follows_the_picture_file_that_it_is_made_from() {
    const GLASS: &str = "glass.gltf";
    const MAP: &str = "glass.png";
    let Some(mut state) = state() else {
        return;
    };
    state.take_copies_within(Duration::ZERO);
    let mut world = World::new();
    let entity = world.spawn((Transform::default(), Mesh::asset(GLASS)));
    update(&mut state, &mut world);
    let mut names = world.resource_mut::<AssetNames>();
    let of_map = names.handle::<EncodedImage>(MAP).id();
    let of_model = names.find::<Model>(GLASS).expect("a handle").id();
    let mut pane = triangle();
    pane.meshes[0].parts[0].material_index = Some(0);
    pane.materials.push(ModelMaterial {
        transmission: 0.5,
        transmission_texture_index: Some(0),
        ..Default::default()
    });
    pane.textures.push(ModelTexture {
        name: None,
        data: Vec::new(),
        mime_type: None,
        path: Some(PathBuf::from(MAP)),
        image_index: 0,
    });
    let mut files = ModelImages::default();
    files.insert(of_model, vec![Some((PathBuf::from(MAP), of_map))]);
    world.insert_resource(files);
    world.insert_resource(Assets::<EncodedImage>::default());
    world.insert_resource(Assets::<Model>::default());
    images(&mut world).insert_with_id(of_map, picture());
    models(&mut world).insert_with_id(of_model, pane);
    let glass = TextureId::Glass(Picture::File(of_map), None);
    let size = |state: &RenderState| state.textures.size(glass, TextureContent::Color);
    frames_until(&mut state, &mut world, |state, _| {
        indices(state, entity) == 3 && state.pending_copies() == 0
    });
    assert_eq!(size(&state), Some([4, 4]));

    images(&mut world).insert_with_id(of_map, picture_of(8));
    frames_until(&mut state, &mut world, |state, _| {
        assert_eq!(indices(state, entity), 3, "the model is drawn");
        let size = size(state);
        assert!(matches!(size, Some([4, 4] | [8, 8])), "{size:?}");
        size == Some([8, 8]) && state.pending_copies() == 0
    });
}

/// A picture whose first bytes say what it is, and whose data cannot be decoded.
fn damaged_picture() -> EncodedImage {
    let mut bytes = Vec::new();
    let pixel = |x: u32, y: u32| image::Rgba([(x * 37 + y * 11) as u8, (x * y) as u8, 9, 255]);
    image::RgbaImage::from_fn(64, 64, pixel)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG in memory");
    bytes.truncate(bytes.len() * 6 / 10);
    EncodedImage::new(bytes).expect("the first bytes are right")
}

/// A game puts a picture that can be decoded in the place of one that cannot, while a
/// thread works on that one. What the thread finds is no fault of the picture of now.
// REQ-ASSET-030, criterion 8
#[test]
fn req_asset_030_a_picture_is_not_reported_for_data_that_it_no_longer_has() {
    let Some(mut state) = state() else {
        return;
    };
    state.take_copies_within(Duration::ZERO);
    let mut world = World::new();
    spawn(&mut world);
    update(&mut state, &mut world);
    load(&mut world);
    let [_, of_image] = named(&world).map(|named| named.id());
    images(&mut world).insert_with_id(of_image, damaged_picture());
    update(&mut state, &mut world);
    assert_eq!(state.pending_copies(), 2, "threads make the two copies");

    images(&mut world).insert_with_id(of_image, picture_of(8));
    frames_until(&mut state, &mut world, |state, world| {
        assert!(state.copies.undecoded.is_empty(), "the picture is reported");
        texture_size(state, world) == Some([8, 8]) && state.pending_copies() == 0
    });

    // A picture that still has the data is reported, as before.
    images(&mut world).insert_with_id(of_image, damaged_picture());
    frames_until(&mut state, &mut world, |state, _| {
        !state.copies.undecoded.is_empty()
    });
}

/// A model that an entity draws with a material of its own does not wait for the pictures
/// of its file. It is drawn in every frame all the same, with the mesh of before until the
/// new one is there.
// REQ-ASSET-030, criterion 3
#[test]
fn req_asset_030_a_model_with_a_material_of_its_entity_is_drawn_in_every_frame() {
    let Some(mut state) = state() else {
        return;
    };
    state.take_copies_within(Duration::ZERO);
    let mut world = World::new();
    let (own, with_picture) = (Material::default(), spawn(&mut world));
    world.despawn(with_picture[0]);
    let model = world.spawn((Transform::default(), Mesh::asset(MODEL), own));
    update(&mut state, &mut world);
    load(&mut world);
    frames_until(&mut state, &mut world, |state, _| {
        indices(state, model) == 3 && state.pending_copies() == 0
    });

    for way in WAYS {
        let before = indices(&state, model);
        let count = before / 3 + 1;
        replace(&mut world, way, count);
        let mut newest = before;
        frames_until(&mut state, &mut world, |state, _| {
            let drawn = indices(state, model);
            assert!(
                (drawn == before || drawn == 3 * count) && drawn >= newest,
                "{way:?}: {drawn} indices after {newest}"
            );
            newest = drawn;
            drawn == 3 * count && state.pending_copies() == 0
        });
        assert_eq!(state.models.len(), 1, "{way:?}");
    }
}

/// The texture of before is read as the picture of before said, until the texture of the
/// new picture is there with its own settings.
// REQ-ASSET-030, criterion 3
#[test]
fn req_asset_030_a_texture_is_read_as_the_picture_that_it_was_made_from_says() {
    use vibe_assets::{PictureSettings, TextureFilter};

    let Some((mut state, mut world, _)) = running() else {
        return;
    };
    let [_, of_image] = named(&world).map(|named| named.id());
    let coarse = PictureSettings {
        filter: TextureFilter::Nearest,
        ..Default::default()
    };
    images(&mut world).insert_with_id(of_image, picture_of(8).with_settings(coarse));
    frames_until(&mut state, &mut world, |state, world| {
        let size = texture_size(state, world).expect("a texture in every frame");
        let is_nearest = state.textures.is_nearest(TextureId::File(of_image));
        assert_eq!(is_nearest, size == [8, 8], "{size:?}");
        size == [8, 8]
    });
}
