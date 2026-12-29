//! A mesh at many places in the table of objects (REQ-RND-158).

use glam::{Mat4, Vec3};
use vibe_assets::{AssetNames, Assets, MeshInModel, MeshPart, Model, ModelNode};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Mesh, Place, Places, PlacesDrawn, QualityTier, RenderConfig};

use super::RenderState;
use crate::asset_loading::Stores;
use crate::render::extraction::extract_scene_data;
use crate::render::test_gpu::headless;
use crate::render::TextureSettings;

/// A model of one triangle for each name of a node, all with the material that a file without
/// materials has.
fn model(nodes: &[&str]) -> Model {
    let mut model = Model::default();
    for (index, name) in nodes.iter().enumerate() {
        model.meshes.push(MeshInModel {
            name: None,
            parts: vec![MeshPart {
                positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                normals: None,
                uvs: None,
                second_uvs: None,
                indices: None,
                material_index: None,
            }],
        });
        model.nodes.push(ModelNode {
            name: Some((*name).to_owned()),
            ..ModelNode::of_mesh(index, Mat4::IDENTITY.to_cols_array_2d())
        });
    }
    model
}

/// What the table has of an entity with the model at 40 places in two tiles: its objects, the
/// things that rays meet, its tiles and their places, and its rows.
fn in_table(model: Model, places: PlacesDrawn) -> Option<[usize; 5]> {
    let context = headless(64, 64)?;
    let config = RenderConfig {
        places,
        ..RenderConfig::default()
    };
    let settings = TextureSettings::default();
    let mut state = RenderState::from_context(context, config, &settings).expect("state");
    state.wait_for_copies();
    let mut world = World::new();
    let mut names = AssetNames::default();
    let id = names.handle::<Model>("tuft.gltf").id();
    let mut models = Assets::<Model>::default();
    models.insert_with_id(id, model);
    world.insert_resource(names);
    world.insert_resource(models);
    let spots = (0..40).map(|i| Place::at(Vec3::new(i as f32, 0.0, 0.0)));
    let places = Places::in_tiles(spots, 20.0);
    world.spawn((Transform::default(), Mesh::asset("tuft.gltf"), places));
    compute_global_transforms(&mut world);
    let scene = extract_scene_data(&mut world, (1, 1));
    state.bring_objects_up_to_date(&scene, Stores::of(&world));

    let table = state.objects.read().expect("the table of objects");
    let (tiles, in_tiles) = table.placed();
    Some([
        table.objects().len(),
        table.trace_objects().count(),
        tiles,
        in_tiles as usize,
        table.rows(),
    ])
}

// REQ-RND-158, criteria 2 and 8
#[test]
fn req_rnd_158_places_are_not_in_the_scene_of_the_rays() {
    let Some(found) = in_table(model(&["tuft"]), PlacesDrawn::default()) else {
        return;
    };
    assert_eq!(found, [0, 0, 2, 40, 40]);
}

// REQ-RND-158, criterion 6
#[test]
fn req_rnd_158_the_table_has_the_part_of_the_places_that_the_level_keeps() {
    let low = PlacesDrawn::of(QualityTier::Low);
    let Some(found) = in_table(model(&["tuft"]), low) else {
        return;
    };
    assert_eq!(found, [0, 0, 2, 10, 10]);
    assert_eq!(
        in_table(model(&["tuft"]), PlacesDrawn::NONE),
        Some([0, 0, 0, 0, 0])
    );
}

// REQ-RND-158: levels of detail with the same material share the rows of the places.
#[test]
fn req_rnd_158_levels_with_one_material_share_their_rows() {
    let levels = model(&["tuft_LOD0", "tuft_LOD1", "tuft_LOD2"]);
    let Some(found) = in_table(levels, PlacesDrawn::default()) else {
        return;
    };
    assert_eq!(found, [0, 0, 2, 40, 40]);
}
