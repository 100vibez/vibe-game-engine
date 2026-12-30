//! Looks of surfaces: light in bands (REQ-RND-144) and a colour for shadows (REQ-RND-147),
//! ADR-0218. What the tests share.

mod bands;
mod cost;
mod in_scenes;
mod shadow_colour;

use crate::common::{matte, sun_light, TestScene};
use crate::gpu_driver;
use image::Rgba32FImage;
use vibe_engine::advanced::math::camera::rh::proj::directx;
use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::math::{Mat4, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    BandEdge, Material, Mesh, MeshSource, PrimitiveType, RenderConfig, SurfaceLook, SurfaceLooks,
};
use vibe_engine::scene::SceneBuilderExt;

/// The size of the pictures that the criteria are written for.
pub const SIZE: (u32, u32) = (1920, 1080);
/// The camera looks at a ball of 256 pixels from here.
pub const EYE: Vec3 = Vec3::new(0.0, 0.0, 3.65);
/// The radius of the ball.
pub const RADIUS: f32 = 0.5;
const NAME: &str = "bands";

/// A material that names the look of the tests.
pub fn banded(material: Material) -> Material {
    Material {
        look: Some(NAME.to_owned()),
        ..material
    }
}

/// The look of the tests, with these edges.
pub fn look(edges: &[(f32, f32)]) -> SurfaceLook {
    let edges = edges.iter().map(|&(at, soft)| BandEdge { at, soft });
    SurfaceLook {
        edges: edges.collect(),
        ..SurfaceLook::named(NAME)
    }
}

/// Gives the scene its looks.
pub fn add_looks(scene: &mut TestScene, looks: Vec<SurfaceLook>) {
    let looks = SurfaceLooks {
        looks,
        default_look: None,
    };
    let entity = scene.doc.spawn("Looks");
    entity.component("SurfaceLooks", &looks).build();
}

/// Adds a ball with so many faces that its outline and its normals are those of a sphere.
pub fn add_ball(scene: &mut TestScene, centre: Vec3, material: Material) {
    let source = MeshSource::Primitive(PrimitiveType::Sphere { subdivisions: 128 });
    let ball = scene.doc.spawn("Ball").position_vec(centre);
    let ball = ball.uniform_scale(2.0 * RADIUS).material(material);
    ball.component("Mesh", &Mesh::from(source)).build();
}

/// A renderer of pictures of [`SIZE`], or `None` without a GPU.
pub fn renderer(scene: &TestScene, config: &RenderConfig) -> Option<HeadlessRenderer> {
    let (doc, config) = (scene.doc.clone(), scene.with_light(config));
    gpu_driver::open(|| HeadlessRenderer::new(doc, config, SIZE.0, SIZE.1))
}

/// The light of a scene before the tone curve.
pub fn light(scene: &TestScene, config: &RenderConfig) -> Option<Rgba32FImage> {
    let mut renderer = renderer(scene, config)?;
    Some(renderer.render_hdr(2).expect("a frame should render"))
}

/// The rays of the camera of a scene through the pixels of a picture of [`SIZE`].
pub struct Rays {
    eye: Vec3,
    to_world: Mat4,
}

impl Rays {
    pub fn of(scene: &TestScene) -> Self {
        let view = look_at_mat4(scene.eye, scene.target, Vec3::Y);
        let aspect = SIZE.0 as f32 / SIZE.1 as f32;
        let projection = directx::perspective(60.0_f32.to_radians(), aspect, 0.1, 1000.0);
        Self {
            eye: scene.eye,
            to_world: (projection * view).inverse(),
        }
    }

    /// The direction from the camera through the middle of a pixel.
    pub fn direction(&self, (x, y): (u32, u32)) -> Vec3 {
        let ndc_x = (x as f32 + 0.5) / SIZE.0 as f32 * 2.0 - 1.0;
        let ndc_y = 1.0 - (y as f32 + 0.5) / SIZE.1 as f32 * 2.0;
        let far = self.to_world.project_point3(Vec3::new(ndc_x, ndc_y, 0.5));
        (far - self.eye).normalize()
    }

    /// How much a ball faces the camera at a pixel: 1 in its middle, 0 at its outline. There
    /// the pixels hold a part of the background, the normal turns fast, and the mirrored sky
    /// is brighter, with a look or without.
    pub fn facing(&self, pixel: (u32, u32), centre: Vec3) -> f32 {
        let Some(normal) = self.normal(pixel, centre) else {
            return 0.0;
        };
        normal.dot((self.eye - centre - normal * RADIUS).normalize())
    }

    /// The normal of a ball where the ray through the middle of a pixel meets it.
    pub fn normal(&self, pixel: (u32, u32), centre: Vec3) -> Option<Vec3> {
        let direction = self.direction(pixel);
        let to_centre = centre - self.eye;
        let along = to_centre.dot(direction);
        let beside = to_centre.length_squared() - along * along;
        let inside = RADIUS * RADIUS - beside;
        (inside > 0.0).then(|| (self.eye + direction * (along - inside.sqrt()) - centre) / RADIUS)
    }
}

/// The brightness of a pixel of light.
pub fn value(light: &Rgba32FImage, (x, y): (u32, u32)) -> f32 {
    let p = light.get_pixel(x, y).0;
    crate::common::luma(Vec3::new(p[0], p[1], p[2]))
}

/// Every pixel of a ball with the cosine between its normal and the light.
pub fn cosines(rays: &Rays, centre: Vec3, towards_light: Vec3) -> Vec<((u32, u32), f32)> {
    let pixels = (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
    pixels
        .filter_map(|pixel| Some((pixel, rays.normal(pixel, centre)?.dot(towards_light))))
        .collect()
}

pub fn median(mut values: Vec<f32>) -> f32 {
    assert!(!values.is_empty(), "a band is not in the picture");
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}

/// A grey ball in the middle of the picture, under the sun of the tests.
pub fn ball_scene(eye: Vec3, edges: &[(f32, f32)]) -> TestScene {
    let mut scene = TestScene::new(eye, Vec3::ZERO);
    scene.sun(sun_light());
    add_ball(&mut scene, Vec3::ZERO, banded(matte(0.5, 0.5, 0.5)));
    add_looks(&mut scene, vec![look(edges)]);
    scene
}

/// The direction towards the sun of the tests.
pub fn towards_sun() -> Vec3 {
    -sun_light().direction.normalize()
}

/// The values of the bands of a ball: for each, the median of the pixels well inside it. The
/// bands end at `edges`.
pub fn band_values(light: &Rgba32FImage, ball: &[((u32, u32), f32)], edges: &[f32]) -> Vec<f32> {
    let ends: Vec<f32> = [-1.0].into_iter().chain(edges.iter().copied()).collect();
    let band = |index: usize| {
        let (low, high) = (ends[index], ends.get(index + 1).copied().unwrap_or(1.0));
        let inside = |cosine: f32| cosine > low + 0.05 && cosine < high - 0.05;
        let pixels = ball.iter().filter(|(_, cosine)| inside(*cosine));
        median(pixels.map(|(pixel, _)| value(light, *pixel)).collect())
    };
    (0..ends.len()).map(band).collect()
}

/// Which of the values a brightness is nearest to.
pub fn nearest(values: &[f32], brightness: f32) -> usize {
    let distance = |index: &usize| (values[*index] - brightness).abs();
    (0..values.len())
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .expect("there are values")
}

/// Whether a brightness is within 2 % of a value.
pub fn close(brightness: f32, value: f32) -> bool {
    (brightness - value).abs() <= 0.02 * value
}
