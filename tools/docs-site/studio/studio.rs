//! Capture the manual illustrations with the public renderer.
mod scene;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Bloom, BloomSettings, CameraExposure, Material, Occlusion, QualityTier, Reflections,
    RenderConfig, Skybox, Smoothing, SunShadows,
};

fn main() -> Result<(), String> {
    let name = std::env::args().nth(1).expect("a study name");
    let config = RenderConfig {
        sun_shadows: if name == "unlit" {
            SunShadows::None
        } else {
            SunShadows::of(QualityTier::High)
        },
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        reflections: Reflections::ScreenSpace(QualityTier::High.ssr_settings()),
        bloom: if name == "off" {
            Bloom::None
        } else {
            Bloom::Glow(BloomSettings::default())
        },
        smoothing: Smoothing::Temporal,
        ..Default::default()
    };
    let scene = if ["unlit", "sun", "ev13", "ev15"].contains(&name.as_str()) {
        gallery(&name)
    } else if name.starts_with("brass") || name == "study" {
        study(&name)
    } else {
        scene::ridge("ridge.gltf")
    };
    let (w, h) = match name.as_str() {
        "unlit" | "sun" | "ev13" | "ev15" => (960, 540),
        "relay" | "off" => (1920, 1080),
        "study" => (1120, 630),
        "brass0" | "brass1" | "brass2" | "brass3" => (800, 450),
        _ => return Err(format!("Unknown study {name}")),
    };
    let mut renderer = HeadlessRenderer::new(scene, config, w, h)?;
    let frame = renderer.render(12)?;
    frame
        .save(format!("{name}.png"))
        .map_err(|error| error.to_string())
}

fn study(name: &str) -> SceneDocument {
    let mut scene = SceneDocument::new("Studio");
    scene
        .spawn_camera()
        .camera_perspective(36.0)
        .position(0.0, 2.25, 4.4)
        .looking_at(Vec3::new(0.0, 1.0, 0.0))
        .component("CameraExposure", &CameraExposure::new(4.0))
        .build();
    let sun = DirectionalLight::new(Vec3::new(-0.15, -0.75, 0.6), Vec3::new(0.68, 0.89, 1.0))
        .with_intensity(112.0)
        .with_shadows(true);
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();
    scene
        .spawn("Sky")
        .component("Skybox", &Skybox::procedural())
        .build();
    studio_lights(&mut scene);
    let gold = Vec4::new(1.0, 0.5, 0.23, 1.0);
    let roughness = match name {
        "brass0" => 0.06,
        "brass2" => 0.52,
        "brass3" => 0.86,
        _ => 0.24,
    };
    let ball = Material {
        base_color: gold,
        metallic: 1.0,
        roughness,
        ..Default::default()
    };
    scene
        .spawn_sphere()
        .position(0.0, 1.0, 0.0)
        .scale(2.0, 2.0, 2.0)
        .material(ball)
        .build();
    if name == "study" {
        surrounding_spheres(&mut scene);
    }
    scene
}

fn studio_lights(scene: &mut SceneDocument) {
    let floor = Material {
        base_color: Vec4::new(0.022, 0.038, 0.071, 1.0),
        metallic: 0.54,
        roughness: 0.31,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .scale(200.0, 1.0, 200.0)
        .material(floor.clone())
        .build();
    scene
        .spawn_cube()
        .scale(40.0, 12.0, 0.2)
        .position(0.0, 4.0, -5.5)
        .material(floor)
        .build();
    for (x, y, z, c) in [
        (-3.0, 3.8, 1.8, Vec3::new(1.0, 0.42, 0.15)),
        (3.0, 2.8, -1.7, Vec3::new(0.3, 0.74, 1.0)),
    ] {
        let light = PointLight::new(c, 12.0).with_intensity(520.0);
        scene
            .spawn("Softbox")
            .position(x, y, z)
            .component("PointLight", &light)
            .build();
    }
}

fn surrounding_spheres(scene: &mut SceneDocument) {
    for (x, z, r, color, metallic) in [
        (-1.6, 0.33, 0.71, Vec4::new(0.48, 0.69, 0.87, 1.0), 0.94),
        (1.78, -0.69, 1.08, Vec4::new(0.05, 0.14, 0.18, 1.0), 0.54),
        (1.1, 1.15, 0.49, Vec4::new(0.75, 0.77, 0.85, 1.0), 0.0),
    ] {
        let surface = Material {
            base_color: color,
            metallic,
            roughness: 0.32,
            ..Default::default()
        };
        scene
            .spawn_sphere()
            .position(x, r, z)
            .scale(r * 2.0, r * 2.0, r * 2.0)
            .material(surface)
            .build();
    }
}

fn gallery(name: &str) -> SceneDocument {
    let mut scene = SceneDocument::new("Solarium");
    let ev = name
        .strip_prefix("ev")
        .and_then(|n| n.parse().ok())
        .unwrap_or(14.0);
    scene
        .spawn_camera()
        .camera_perspective(46.0)
        .position(3.0, 2.4, 6.0)
        .looking_at(Vec3::new(0.0, 1.3, -1.0))
        .component("CameraExposure", &CameraExposure::new(ev))
        .build();
    let sun = DirectionalLight::new(Vec3::new(-1.0, -0.84, -0.45), Vec3::new(1.0, 0.84, 0.63))
        .with_intensity(92000.0)
        .with_shadows(true);
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();
    scene
        .spawn("Sky")
        .component("Skybox", &Skybox::procedural())
        .build();
    let stone = Material {
        base_color: Vec4::new(0.73, 0.6, 0.48, 1.0),
        roughness: 0.54,
        ..Default::default()
    };
    colonnade(&mut scene, &stone);
    let metal = Material {
        base_color: Vec4::new(0.07, 0.37, 0.52, 1.0),
        metallic: 0.86,
        roughness: 0.22,
        ..Default::default()
    };
    scene
        .spawn("Plinth")
        .mesh_cylinder(1.32, 0.45)
        .position(0.0, 0.225, 0.0)
        .material(stone)
        .build();
    scene
        .spawn_sphere()
        .position(0.0, 1.5, 0.0)
        .scale(2.1, 2.1, 2.1)
        .material(metal)
        .build();
    scene
}

fn colonnade(scene: &mut SceneDocument, stone: &Material) {
    let wall = Material {
        base_color: Vec4::new(0.7, 0.135, 0.066, 1.0),
        roughness: 0.79,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .scale(100.0, 1.0, 100.0)
        .material(stone.clone())
        .build();
    scene
        .spawn_cube()
        .position(-5.4, 3.0, 0.0)
        .scale(0.4, 6.0, 16.0)
        .material(wall.clone())
        .build();
    scene
        .spawn_cube()
        .position(0.0, 2.4, -5.7)
        .scale(14.0, 4.8, 0.5)
        .material(wall)
        .build();
    for i in 0..10 {
        let z = i as f32 * 1.55 - 5.0;
        scene
            .spawn_cube()
            .position(4.3, 3.0, z)
            .scale(0.42, 6.0, 0.65)
            .material(stone.clone())
            .build();
        scene
            .spawn_cube()
            .position(0.0, 5.7, z)
            .scale(9.0, 0.6, 0.65)
            .material(stone.clone())
            .build();
        let ht = (10 - i) as f32 * 0.25;
        scene
            .spawn_cube()
            .position(-4.0, ht * 0.5, z * 0.55 - 2.0)
            .scale(2.5, ht, 0.88)
            .material(stone.clone())
            .build();
    }
}
