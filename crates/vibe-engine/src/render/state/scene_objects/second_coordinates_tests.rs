//! The maps of a model at the second texture coordinate of its mesh, and with a transform, as
//! the GPU draws them (REQ-ASSET-044).

use std::io::Cursor;

use glam::Mat4;
use image::{Rgba, RgbaImage};
use vibe_assets::{
    AlphaMode, AssetNames, Assets, MeshInModel, MeshPart, Model, ModelMaterial, ModelNode,
    ModelTexture, TextureSlot,
};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Camera, Mesh, RenderConfig};

use super::RenderState;
use crate::asset_loading::Stores;
use crate::render::capture::read_texture;
use crate::render::extraction::extract_scene_data;
use crate::render::test_gpu::headless;
use crate::render::TextureSettings;

const SIZE: u32 = 64;

/// The first coordinates of the square: all at the red half of the picture.
const ALL_RED: [[f32; 2]; 4] = [[0.25, 0.5]; 4];
/// Coordinates that show the whole picture on the square.
const ACROSS: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];

/// A picture that is red in its left half and green in its right half.
fn red_and_green() -> ModelTexture {
    let picture = RgbaImage::from_fn(8, 8, |x, _| match x {
        0..4 => Rgba([255, 0, 0, 255]),
        _ => Rgba([0, 255, 0, 255]),
    });
    let mut data = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut data), image::ImageFormat::Png)
        .expect("a PNG in memory");
    ModelTexture {
        data,
        mime_type: Some("image/png".into()),
        ..Default::default()
    }
}

/// A black square that faces the camera and sends out the light of the picture.
fn square(textured: ModelMaterial, first: [[f32; 2]; 4], second: [[f32; 2]; 4]) -> Model {
    let part = MeshPart {
        positions: vec![
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ],
        normals: Some(vec![[0.0, 0.0, 1.0]; 4]),
        uvs: Some(first.to_vec()),
        second_uvs: Some(second.to_vec()),
        indices: Some(vec![0, 1, 2, 0, 2, 3]),
        material_index: Some(0),
    };
    let material = ModelMaterial {
        base_color: [0.0, 0.0, 0.0, 1.0],
        metallic: 0.0,
        emissive: [1.0; 3],
        emissive_texture_index: Some(0),
        ..textured
    };
    Model {
        nodes: vec![ModelNode::of_mesh(0, Mat4::IDENTITY.to_cols_array_2d())],
        clips: Vec::new(),
        meshes: vec![MeshInModel {
            name: None,
            parts: vec![part],
        }],
        materials: vec![material],
        textures: vec![red_and_green()],
        picture_settings: Default::default(),
        level_sizes: Vec::new(),
        // Half of white at the exposure of a sunlit scene.
        emissive_luminance: 20_000.0,
    }
}

/// The colours of the square at a quarter and at three quarters of its width, as drawn.
fn drawn(model: Model) -> Option<[Rgba<u8>; 2]> {
    let context = headless(SIZE, SIZE)?;
    let target = context.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Second Coordinates Test Output"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: context.surface_format(),
        usage: context.surface_config.usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let settings = TextureSettings {
        folder: None,
        ..Default::default()
    };
    let mut state =
        RenderState::from_context(context, RenderConfig::default(), &settings).expect("state");

    let mut world = World::new();
    world.spawn((Transform::default(), Mesh::asset("square.gltf")));
    world.spawn((Transform::from_xyz(0.0, 0.0, 4.0), Camera::default()));
    compute_global_transforms(&mut world);
    extract_scene_data(&mut world, (SIZE, SIZE));
    let names = world.resource::<AssetNames>();
    let handle = names.find::<Model>("square.gltf").expect("a handle");
    let mut models = Assets::<Model>::default();
    models.insert_with_id(handle.id(), model);
    world.insert_resource(models);

    let view = target.create_view(&Default::default());
    // The threads make the mesh and then the texture; a frame takes what is finished.
    for _ in 0..6 {
        let scene = extract_scene_data(&mut world, (SIZE, SIZE));
        state.wait_for_copies();
        state
            .render_graph_frame(&view, &scene, Stores::of(&world), 1.0 / 60.0)
            .expect("the frame is drawn");
        state.next_frame();
    }
    assert!(!state.copies.waits.is_waiting(), "the model is not whole");
    let context = &state.context;
    let picture = read_texture(&context.device, &context.queue, &target).expect("a picture");
    let offset = SIZE / 12;
    Some([SIZE / 2 - offset, SIZE / 2 + offset].map(|x| *picture.get_pixel(x, SIZE / 2)))
}

fn is_red(colour: Rgba<u8>) -> bool {
    colour[0] > 60 && colour[0] > 3 * colour[1]
}

fn is_green(colour: Rgba<u8>) -> bool {
    colour[1] > 60 && colour[1] > 3 * colour[0]
}

// REQ-ASSET-044, criterion 4
#[test]
fn req_asset_044_a_map_on_the_second_coordinates_is_read_there() {
    // The occlusion map lies on the first coordinates, which show one place of the picture.
    // The emissive map lies on the second ones, which show all of it.
    // A solid and a blended surface are drawn by two shaders.
    for alpha_mode in [AlphaMode::Opaque, AlphaMode::Blend] {
        let mut material = ModelMaterial {
            occlusion_texture_index: Some(0),
            alpha_mode,
            ..Default::default()
        };
        material.placements[TextureSlot::Emissive as usize].coordinates = 1;
        let Some([left, right]) = drawn(square(material.clone(), ALL_RED, ACROSS)) else {
            return;
        };
        assert!(is_red(left) && is_green(right), "{left:?} {right:?}");

        // On the first coordinates the same map shows the one place.
        material.placements[TextureSlot::Emissive as usize].coordinates = 0;
        let [left, right] = drawn(square(material, ALL_RED, ACROSS)).expect("a GPU");
        assert!(is_red(left) && is_red(right), "{left:?} {right:?}");
    }
}

// REQ-ASSET-044, criterion 2
#[test]
fn req_asset_044_a_map_is_read_where_its_transform_puts_it() {
    let plain = ModelMaterial::default();
    let Some([left, right]) = drawn(square(plain.clone(), ACROSS, ACROSS)) else {
        return;
    };
    assert!(is_red(left) && is_green(right), "{left:?} {right:?}");

    // The right half of the picture over the whole square.
    let mut moved = plain;
    let placement = &mut moved.placements[TextureSlot::Emissive as usize];
    (placement.scale, placement.offset) = ([0.5, 1.0], [0.5, 0.0]);
    let [left, right] = drawn(square(moved, ACROSS, ACROSS)).expect("a GPU");
    assert!(is_green(left) && is_green(right), "{left:?} {right:?}");
}
