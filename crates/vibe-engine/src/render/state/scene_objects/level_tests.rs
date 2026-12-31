//! The levels of detail of a model in the table of objects (REQ-RND-155).

use std::ops::Range;

use glam::camera::rh::proj::directx;
use glam::{Mat4, Vec3};
use vibe_assets::{AssetNames, Assets, MeshInModel, MeshPart, Model, ModelNode};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::objects::Viewer;
use vibe_renderer::{Material, Mesh, MeshLevels, QualityTier, RenderConfig};

use super::RenderState;
use crate::asset_loading::Stores;
use crate::render::extraction::extract_scene_data;
use crate::render::test_gpu::headless;
use crate::render::TextureSettings;

/// A model of triangles: one for each name of a node, each `size` times as large as the first.
/// A node of size 0 has no mesh.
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
        if *size == 0.0 {
            model.nodes[index].mesh = None;
        }
    }
    model
}

/// A renderer with the model once in its table of objects.
fn state_with(model: Model, material: Option<Material>) -> Option<RenderState> {
    let context = headless(64, 64)?;
    let config = RenderConfig::default();
    let settings = TextureSettings::default();
    let mut state = RenderState::from_context(context, config, &settings).expect("state");
    state.wait_for_copies();
    let mut world = World::new();
    let mut names = AssetNames::default();
    let id = names.handle::<Model>("levels.gltf").id();
    let mut models = Assets::<Model>::default();
    models.insert_with_id(id, model);
    world.insert_resource(names);
    world.insert_resource(models);
    let entity = world.spawn((Transform::default(), Mesh::asset("levels.gltf")));
    if let Some(material) = material {
        world.insert(entity, material);
    }
    compute_global_transforms(&mut world);
    let scene = extract_scene_data(&mut world, (1, 1));
    state.bring_objects_up_to_date(&scene, Stores::of(&world));
    Some(state)
}

/// The levels of each object of the table for a model, whether they are the finest, and how many
/// things the rays of indirect light meet.
fn in_table(
    model: Model,
    material: Option<Material>,
) -> Option<(Vec<(Range<usize>, bool)>, usize)> {
    let state = state_with(model, material)?;
    let table = state.objects.read().expect("the table of objects");
    let levels = table.objects().iter().map(|object| {
        let part = object.in_levels.as_ref().expect("levels");
        assert_eq!(part.thing, 0);
        (part.levels.clone(), object.is_finest())
    });
    let mut levels: Vec<_> = levels.collect();
    levels.sort_by_key(|(levels, _)| (levels.start, levels.end));
    Some((levels, table.trace_objects().count()))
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
        let Some((levels, traced)) = in_table(model(&nodes), material) else {
            return;
        };
        let expected = [(0..1, true), (0..3, true), (1..2, false), (2..3, false)];
        assert_eq!(levels, expected);
        assert_eq!(traced, 2);
    }
}

// REQ-RND-155, criterion 9
#[test]
fn req_rnd_155_light_sees_the_finest_level_that_has_a_mesh() {
    let nodes = [("a_LOD0", 0.0), ("a_LOD1", 1.0), ("a_LOD2", 2.0)];
    let Some((levels, traced)) = in_table(model(&nodes), None) else {
        return;
    };
    assert_eq!(levels, [(1..2, true), (2..3, false)]);
    assert_eq!(traced, 1);
}

// REQ-RND-178, criterion 1
#[test]
fn req_rnd_178_each_view_looks_at_the_objects_of_its_own_level() {
    // Nodes in the same levels are one object: `a` and `b` in level 0, `a` in 1, `b` from 1 on,
    // `a` in 2, and `c` and `d`, which have no coarser one, in all. That makes five.
    let nodes = [
        ("a_LOD0", 1.0),
        ("b_LOD0", 1.0),
        ("c_LOD0", 1.0),
        ("d_LOD0", 1.0),
        ("a_LOD1", 1.0),
        ("b_LOD1", 1.0),
        ("a_LOD2", 1.0),
    ];
    let Some(state) = state_with(model(&nodes), None) else {
        return;
    };
    let (device, queue) = (&state.context.device, &state.context.queue);
    let mut table = state.objects.write().expect("the table of objects");
    // The levels change at a half and at a quarter of the height of the picture.
    let projection = directx::perspective(1.0, 1.0, 0.1, 1000.0);
    let by_size = MeshLevels::of(QualityTier::High).at_once();
    for (distance, objects) in [(1.0, 2), (3.5, 3), (50.0, 3)] {
        let eye = Vec3::new(0.0, 0.0, distance);
        let view = Mat4::from_translation(-eye);
        let camera = (&view, &projection, eye);
        table.begin_frame(device, 8);
        table.choose_levels(queue, camera, (by_size, None), 0.0);
        let viewers = [
            Viewer::Camera,
            Viewer::Shown,
            Viewer::Place {
                eye,
                focal: projection.y_axis.y,
            },
        ];
        for viewer in viewers {
            table.begin_frame(device, 8);
            let list = table.list_for(queue, None, viewer, |_| true);
            assert_eq!(list.instances(), objects, "{viewer:?} at {distance}");
            assert_eq!(
                table.objects_walked(),
                u64::from(objects),
                "{viewer:?} at {distance}"
            );
        }
        table.begin_frame(device, 8);
        let list = table.list_casters(queue, Viewer::Shown, |_| true);
        assert_eq!(
            (list.instances(), table.objects_walked()),
            (objects, u64::from(objects))
        );
        // Solid, with holes, and seen through.
        table.begin_frame(device, 8);
        let lists = table.camera_lists(queue, (&view, &projection), eye, None, None);
        assert_eq!(lists.opaque.instances(), objects);
        assert_eq!(table.objects_walked(), 3 * u64::from(objects));
    }
}
