//! Draws a scene with the engine.

use image::Rgba32FImage;
use vibe_engine::math::{Mat4, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, Material, PointLight, RenderPipelineConfig,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::scenes::{Scene, Shape};

/// Pixels of the engine for each pixel of the result, in both directions. The
/// engine looks at one point in each pixel, and the path tracer at many.
const SUPERSAMPLING: u32 = 4;

/// Point lights of the engine end at a distance. This one is far enough away to
/// have no effect.
const POINT_LIGHT_RANGE: f32 = 10_000.0;

/// Draws a scene in linear light, before tone mapping.
pub fn draw(scene: &Scene) -> Result<Rgba32FImage, String> {
    let mut config = RenderPipelineConfig::default();
    config.debug.uniform_sky = Some(scene.sky);
    config.features.shadows = scene.occlusion;
    config.features.ssao = scene.occlusion;

    let [width, height] = scene.size.map(|side| side * SUPERSAMPLING);
    let mut renderer = HeadlessRenderer::new(document(scene), config, width, height)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Ok(average(&renderer.render_hdr(1)?, SUPERSAMPLING))
}

/// The pixel in which a place is seen.
pub fn pixel(scene: &Scene, place: [f32; 3]) -> (u32, u32) {
    let [width, height] = scene.size;
    let view = Mat4::look_at_rh(
        Vec3::from(scene.camera.eye),
        Vec3::from(scene.camera.target),
        Vec3::Y,
    );
    let projection = Mat4::perspective_rh(
        scene.camera.fov_degrees.to_radians(),
        width as f32 / height as f32,
        0.1,
        1000.0,
    );
    let point = (projection * view).project_point3(Vec3::from(place));
    (
        ((point.x * 0.5 + 0.5) * width as f32) as u32,
        ((0.5 - point.y * 0.5) * height as f32) as u32,
    )
}

fn document(scene: &Scene) -> SceneDocument {
    let mut doc = SceneDocument::new(scene.name);
    let _ = doc
        .spawn("Camera")
        .position_vec(Vec3::from(scene.camera.eye))
        .looking_at(Vec3::from(scene.camera.target))
        .camera_perspective(scene.camera.fov_degrees)
        .build();

    // Without any light, the engine adds one of its own.
    let (direction, intensity) = scene.sun.as_ref().map_or((Vec3::NEG_Y, 0.0), |sun| {
        (sun.direction.into(), sun.irradiance)
    });
    let sun = DirectionalLight::new(direction.normalize(), Vec3::ONE)
        .with_intensity(intensity)
        .with_shadows(scene.occlusion);
    let _ = doc.spawn("Sun").component("DirectionalLight", &sun).build();
    for point in &scene.points {
        let light = PointLight::new(Vec3::ONE, POINT_LIGHT_RANGE).with_intensity(point.intensity);
        let _ = doc
            .spawn("Point")
            .position_vec(Vec3::from(point.position))
            .component("PointLight", &light)
            .build();
    }

    for object in &scene.objects {
        let [x, y, z] = object.scale;
        let mut entity = doc
            .spawn("Object")
            .position_vec(Vec3::from(object.position))
            .scale(x, y, z);
        entity = match &object.shape {
            Shape::Mesh { primitive, .. } => entity.component(
                "Mesh",
                &vibe_engine::renderer::Mesh::primitive(primitive.clone()),
            ),
            Shape::Model(path) => entity.mesh_asset(path.as_str()),
        };
        if let Some(surface) = &object.material {
            let [r, g, b] = surface.base_color;
            entity = entity.material(Material {
                metallic: surface.metallic,
                roughness: surface.roughness,
                ..Material::from_rgb(r, g, b)
            });
        }
        let _ = entity.build();
    }
    doc
}

/// Averages blocks of pixels.
fn average(image: &Rgba32FImage, block: u32) -> Rgba32FImage {
    Rgba32FImage::from_fn(image.width() / block, image.height() / block, |x, y| {
        let mut sum = [0.0; 4];
        for i in 0..block * block {
            let pixel = image.get_pixel(x * block + i % block, y * block + i / block);
            for (sum, value) in sum.iter_mut().zip(pixel.0) {
                *sum += value;
            }
        }
        image::Rgba(sum.map(|value| value / (block * block) as f32))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_of_pixels_are_averaged() {
        let image = Rgba32FImage::from_fn(4, 2, |x, y| {
            image::Rgba([if x < 2 { 0.0 } else { (x + y) as f32 }, 2.0, 0.0, 1.0])
        });
        let small = average(&image, 2);
        assert_eq!(small.dimensions(), (2, 1));
        assert_eq!(small.get_pixel(0, 0).0, [0.0, 2.0, 0.0, 1.0]);
        assert_eq!(small.get_pixel(1, 0).0, [3.0, 2.0, 0.0, 1.0]);
    }

    #[test]
    fn the_target_of_the_camera_is_in_the_middle() {
        for scene in crate::scenes::all(None) {
            let [width, height] = scene.size;
            let place = scene.camera.target;
            assert_eq!(pixel(&scene, place), (width / 2, height / 2));
        }
    }
}
