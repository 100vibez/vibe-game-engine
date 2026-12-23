//! A narrow annulus tilts the oil's normal on each side of a crest.
use vibe_engine::assets::{AssetNames, Assets, MeshInModel, MeshPart, Model, ModelNode};
use vibe_engine::prelude::*;

pub(super) const NAME: &str = "generated/shadow-wave";
pub(in crate::gameplay) fn install(world: &mut World) {
    let handle = world.resource_scope::<AssetHolds, _>(|world, mut holds| {
        holds.hold::<Model>(&mut world.resource_mut::<AssetNames>(), NAME)
    });
    let model = Model {
        nodes: vec![ModelNode {
            mesh_index: 0,
            transform: Mat4::IDENTITY.to_cols_array_2d(),
        }],
        meshes: vec![MeshInModel {
            name: None,
            parts: vec![crest()],
        }],
        materials: Vec::new(),
        textures: Vec::new(),
        picture_settings: Default::default(),
        emissive_luminance: 1.0,
    };
    world
        .resource_mut::<Assets<Model>>()
        .insert_with_id(handle.id(), model);
}

fn crest() -> MeshPart {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    // At full reach the two slopes together occupy 18 mm.
    let profile = [
        (0.970, 0.0),
        (0.978, -0.085),
        (0.985, 0.0),
        (0.993, 0.085),
        (1.0, 0.0),
    ];
    let sides = 96;
    for i in 0..sides {
        let angle = i as f32 * std::f32::consts::TAU / sides as f32;
        let (s, c) = angle.sin_cos();
        let warp = 0.994 + 0.006 * (angle * 3.0).sin();
        for (r, tilt) in profile {
            positions.push([r * c * warp, 0.0, r * s * warp]);
            normals.push(Vec3::new(tilt * c, 1.0, tilt * s).normalize().to_array());
        }
        let a = i * 5;
        let b = ((i + 1) % sides) * 5;
        for j in 0..4 {
            indices.extend([a + j, b + j, a + j + 1, a + j + 1, b + j, b + j + 1]);
        }
    }
    MeshPart {
        positions,
        normals: Some(normals),
        uvs: None,
        indices: Some(indices),
        material_index: None,
    }
}
