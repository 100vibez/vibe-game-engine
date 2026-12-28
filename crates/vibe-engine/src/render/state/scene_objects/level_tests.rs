//! The levels of detail of a model in the table of objects (REQ-RND-155).

use glam::Mat4;
use vibe_assets::{AssetNames, Assets, MeshInModel, MeshPart, Model, ModelNode};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Material, Mesh, RenderConfig};

use super::RenderState;
use crate::asset_loading::Stores;
use crate::render::extraction::extract_scene_data;
use crate::render::test_gpu::headless;
use crate::render::TextureSettings;

/// A model of triangles: one for each name of a node, each `size` times as large as the first.
fn model(nodes: &[(&str, f32)]) -> Model {
    let mut model = Model::default();
    for (index, (name, size)) in nodes.iter().enumerate() {
        model.meshes.push(MeshInModel {
            name: None,
            parts: vec![MeshPart {
                positions: vec![[0.0; 3], [*size, 0.0, 0.0], [0.0, *size, 0.0]],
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

// REQ-RND-155, criteria 1 and 9
#[test]
fn req_rnd_155_the_table_has_every_level_and_light_sees_the_finest() {
    let nodes = [
        ("a_LOD0", 1.0),
        ("a_LOD1", 2.0),
        ("a_LOD2", 3.0),
        ("b", 0.5),
    ];
    // With the materials of the file, and with one of the scene.
    for material in [None, Some(Material::default())] {
        let Some(context) = headless(64, 64) else {
            return;
        };
        let config = RenderConfig::default();
        let settings = TextureSettings::default();
        let mut state = RenderState::from_context(context, config, &settings).expect("state");
        state.wait_for_copies();
        let mut world = World::new();
        let mut names = AssetNames::default();
        let id = names.handle::<Model>("levels.gltf").id();
        let mut models = Assets::<Model>::default();
        models.insert_with_id(id, model(&nodes));
        world.insert_resource(names);
        world.insert_resource(models);
        let entity = world.spawn((Transform::default(), Mesh::asset("levels.gltf")));
        if let Some(material) = material {
            world.insert(entity, material);
        }
        compute_global_transforms(&mut world);
        let scene = extract_scene_data(&mut world, (1, 1));
        state.bring_objects_up_to_date(&scene, Stores::of(&world));

        let table = state.objects.read().expect("the table of objects");
        let levels = table.objects().iter().map(|object| {
            let part = object.in_levels.as_ref().expect("levels");
            assert_eq!(part.thing, 0);
            part.levels.clone()
        });
        let mut levels: Vec<_> = levels.collect();
        levels.sort_by_key(|levels| (levels.start, levels.end));
        assert_eq!(levels, [0..1, 0..3, 1..2, 2..3]);
        // The rays of indirect light meet the finest level and what every level has.
        assert_eq!(table.trace_objects().count(), 2);
    }
}
