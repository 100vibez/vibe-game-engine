//! What the tests of places share (REQ-RND-158): a ball as a model with levels of detail, a
//! scene with a camera and a sun with shadows, and the counts and pictures of a frame.
#![allow(dead_code)]

use image::{ImageFormat, Rgba, RgbaImage};
use vibe_engine::assets::{
    AlphaMode, AssetNames, Assets, MeshInModel, MeshPart, Model, ModelMaterial, ModelNode,
    ModelTexture,
};
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Mat4, Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::mesh::PrimitiveType;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{
    DirectionalLight, Mesh, MeshData, MeshLevels, Place, Places, PlacesDrawn, QualityTier,
    RenderConfig, SunShadows,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::gpu_driver;

pub const SIZE: u32 = 128;
pub const MODEL: &str = "made/tuft.gltf";
/// The camera sees 60° from top to bottom, so a ball of 1 m has this size at 1 m.
pub const FOCAL: f32 = 1.732_050_8;
/// Each of the things is a ball of this radius.
pub const RADIUS: f32 = 0.3;
/// How finely the ball of each level of detail is divided.
pub const FINE: u32 = 16;
pub const COARSE: u32 = 8;

pub fn ball(subdivisions: u32) -> MeshData {
    MeshData::from_primitive(&PrimitiveType::Sphere { subdivisions })
}

pub fn triangles(subdivisions: u32) -> u64 {
    ball(subdivisions).indices.len() as u64 / 3
}

/// A ball of 1 m with a node for each level of detail, which change at `sizes`.
pub fn model(levels: &[u32], sizes: &[f32]) -> Model {
    let mut model = Model {
        level_sizes: sizes.to_vec(),
        ..Model::default()
    };
    for (number, subdivisions) in levels.iter().enumerate() {
        let data = ball(*subdivisions);
        let radius = Vec3::from(data.vertices[0].position).length();
        let positions = data.vertices.iter();
        let positions = positions.map(|v| (Vec3::from(v.position) / radius).to_array());
        model.meshes.push(MeshInModel {
            name: None,
            parts: vec![MeshPart {
                positions: positions.collect(),
                normals: None,
                uvs: None,
                second_uvs: None,
                indices: Some(data.indices.clone()),
                material_index: Some(0),
            }],
        });
        let name = (levels.len() > 1).then(|| format!("tuft_LOD{number}"));
        model.nodes.push(ModelNode {
            name,
            ..ModelNode::of_mesh(number, Mat4::IDENTITY.to_cols_array_2d())
        });
    }
    model.materials.push(ModelMaterial {
        base_color: [0.3, 0.6, 0.2, 1.0],
        ..Default::default()
    });
    model
}

/// A sheet with four corners that is alike from no two sides, seen from both of them, with a
/// picture of which three sevenths are clear. `alpha` says what the material does with that.
pub fn sheet(alpha: AlphaMode) -> Model {
    let mut picture = RgbaImage::new(8, 8);
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let solid = (x * 3 + y * 5) % 7 < 4;
        *pixel = Rgba([200, 230, 90, if solid { 255 } else { 0 }]);
    }
    let mut file = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut file, ImageFormat::Png)
        .expect("a PNG");
    let mut model = Model::default();
    model.textures.push(ModelTexture {
        data: file.into_inner(),
        mime_type: Some("image/png".to_owned()),
        ..ModelTexture::default()
    });
    model.meshes.push(MeshInModel {
        name: None,
        parts: vec![MeshPart {
            positions: vec![
                [-0.5, -0.4, 0.0],
                [0.7, -0.4, 0.0],
                [0.4, 0.9, 0.1],
                [-0.3, 0.3, 0.0],
            ],
            uvs: Some(vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]),
            indices: Some(vec![0, 1, 2, 0, 2, 3]),
            material_index: Some(0),
            ..MeshPart::default()
        }],
    });
    let at = Mat4::IDENTITY.to_cols_array_2d();
    model.nodes.push(ModelNode::of_mesh(0, at));
    model.materials.push(ModelMaterial {
        base_color_texture_index: Some(0),
        double_sided: true,
        alpha_mode: alpha,
        ..Default::default()
    });
    model
}

/// `count` places in rows that fill a square of 2 m from the back, each turned differently. A
/// count that is a square fills it to the front. The square has a corner at the origin, so
/// that a large tile holds all of it.
pub fn square(count: u32) -> Vec<Place> {
    let side = f64::from(count).sqrt().ceil() as u32;
    let place = |i: u32| {
        let (x, z) = ((i % side) as f32, (i / side) as f32);
        let step = 2.0 / (side - 1) as f32;
        Place {
            position: Vec3::new(x * step, 0.0, z * step),
            rotation: Quat::from_rotation_y(i as f32 * 0.7),
            scale: RADIUS,
        }
    };
    (0..count).map(place).collect()
}

pub fn config(places: PlacesDrawn, levels: MeshLevels) -> RenderConfig {
    RenderConfig {
        places,
        mesh_levels: levels,
        sun_shadows: SunShadows::of(QualityTier::High),
        ..RenderConfig::default()
    }
}

pub fn all() -> RenderConfig {
    config(PlacesDrawn::default(), MeshLevels::Finest)
}

/// A camera at the origin that looks along -Z, a sun with shadows and the model, without
/// anything that is drawn.
pub fn scene(model: Model, config: &RenderConfig) -> Option<HeadlessRenderer> {
    let mut doc = SceneDocument::new("places");
    doc.spawn("Camera").camera_perspective(60.0).build();
    let down = Vec3::new(0.2, -1.0, 0.1).normalize();
    let sun = DirectionalLight::new(down, Vec3::ONE).with_shadows(true);
    doc.spawn("Sun").component("DirectionalLight", &sun).build();
    let mut renderer = gpu_driver::open(|| HeadlessRenderer::new(doc, config.clone(), SIZE, SIZE))?;
    let world = renderer.world_mut();
    let mut names = AssetNames::default();
    let id = names.handle::<Model>(MODEL).id();
    let mut models = Assets::<Model>::default();
    models.insert_with_id(id, model);
    world.insert_resource(names);
    world.insert_resource(models);
    Some(renderer)
}

/// One entity with the model at these places, all of them in one tile.
pub fn place(renderer: &mut HeadlessRenderer, places: Places) -> Entity {
    let world = renderer.world_mut();
    world.spawn((Transform::default(), Mesh::asset(MODEL), places))
}

pub fn in_one_tile(places: Vec<Place>) -> Places {
    Places::in_tiles(places, 1000.0)
}

/// Puts the camera in front of [`square`], so that the box of its tile is `distance` metres
/// away.
pub fn look_from(renderer: &mut HeadlessRenderer, distance: f32) {
    let eye = Vec3::new(1.0, 0.0, 2.0 + RADIUS + distance);
    renderer.move_camera(eye, Quat::IDENTITY);
}

pub fn frame(renderer: &mut HeadlessRenderer) -> FrameCounts {
    renderer.run(1).expect("a frame");
    renderer.frame_counts()
}

pub fn picture(renderer: &mut HeadlessRenderer) -> RgbaImage {
    renderer.render(2).expect("a picture")
}

pub fn entities(renderer: &mut HeadlessRenderer) -> usize {
    renderer.world_mut().entity_count()
}

/// The largest difference of a channel between two pictures.
pub fn difference(a: &RgbaImage, b: &RgbaImage) -> u8 {
    let pairs = a.as_raw().iter().zip(b.as_raw());
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}
