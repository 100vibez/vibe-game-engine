//! The scenes, and the path of the camera through each.

use sponza_viewer::{PATH, PATH_FOV_DEGREES};
use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::math::{Quat, Vec3, Vec4};
use vibe_engine::renderer::{DirectionalLight, Material, PointLight};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::materials;

pub(crate) mod lamp_budget;

/// Places and directions that the camera passes, one after the other.
pub type Path = Vec<(Vec3, Vec3)>;

pub struct Scene {
    pub name: &'static str,
    pub document: SceneDocument,
    pub path: Path,
}

/// Position and direction of the camera at a part of its way, from 0 to 1.
pub fn camera_at(path: &Path, part: f32) -> (Vec3, Quat) {
    let place = part * (path.len() - 1) as f32;
    let index = (place as usize).min(path.len() - 2);
    let between = place - index as f32;
    let (from, to) = (path[index], path[index + 1]);
    let eye = from.0.lerp(to.0, between);
    let target = from.1.lerp(to.1, between);
    let view = look_at_mat4(eye, target, Vec3::Y);
    (eye, Quat::from_mat4(&view.inverse()))
}

/// A short, straight piece of a path, between two of its parts.
pub fn camera_at_points(path: &Path, from: f32, to: f32) -> Path {
    [from, to]
        .iter()
        .map(|part| {
            let place = part * (path.len() - 1) as f32;
            let index = (place as usize).min(path.len() - 2);
            let between = place - index as f32;
            let (start, end) = (path[index], path[index + 1]);
            (start.0.lerp(end.0, between), start.1.lerp(end.1, between))
        })
        .collect()
}

/// All scenes. Sponza needs the path of its glTF file.
pub fn all(sponza: Option<String>) -> Result<Vec<Scene>, String> {
    let mut scenes = vec![objects(2_500), objects(10_000), lights(64), lights(1_024)];
    scenes.push(materials::scene("materials-64", 64)?);
    scenes.push(materials::scene("materials-1024", 1_024)?);
    if let Some(model) = sponza {
        scenes.insert(0, sponza_courtyard(&model));
    }
    Ok(scenes)
}

/// The smallest size of each generated scene, for the check of the counts.
pub fn smallest() -> Result<Vec<Scene>, String> {
    Ok(vec![
        objects(2_500),
        lights(64),
        materials::scene("materials-64", 64)?,
    ])
}

pub fn new(name: &'static str, fov: f32, path: Path) -> Scene {
    let mut document = SceneDocument::new(name);
    let _ = document.spawn("Camera").camera_perspective(fov).build();
    let sun = DirectionalLight::new(Vec3::new(-0.25, -1.0, -0.2).normalize(), Vec3::ONE)
        .with_intensity(4.0)
        .with_shadows(true);
    let _ = document
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();
    Scene {
        name,
        document,
        path,
    }
}

/// Intel Sponza: a walk along the courtyard, into the arcade, and up into the gallery. Its
/// light and its path are those of the viewer (`examples/sponza-viewer`).
fn sponza_courtyard(model: &str) -> Scene {
    let mut document = SceneDocument::new("sponza");
    let camera = document.spawn("Camera");
    let camera = camera.component("CameraExposure", &sponza_viewer::camera_exposure());
    let _ = camera.camera_perspective(PATH_FOV_DEGREES).build();
    sponza_viewer::spawn(&mut document, model);
    Scene {
        name: "sponza",
        document,
        path: PATH.to_vec(),
    }
}

/// A field of cubes and spheres, each with its own material. Most are out of view.
fn objects(count: u32) -> Scene {
    let name = if count == 10_000 {
        "objects-10000"
    } else {
        "objects-2500"
    };
    field(name, count, |i| {
        let tone = |step: f32| (i as f32 * step).fract() * 0.8 + 0.1;
        Material {
            base_color: Vec4::new(tone(0.618), tone(0.324), tone(0.754), 1.0),
            metallic: f32::from(i % 5 == 0),
            roughness: tone(0.137),
            ..Default::default()
        }
    })
}

/// A field of `count` cubes and spheres on a floor, with the material that `material` gives
/// for the number of each.
pub fn field(name: &'static str, count: u32, material: impl Fn(u32) -> Material) -> Scene {
    let side = f64::from(count).sqrt() as u32;
    let size = side as f32 * 2.0;
    let path = vec![
        (Vec3::new(0.0, 6.0, size * 0.5), Vec3::ZERO),
        (Vec3::new(0.0, 3.0, 0.0), Vec3::new(size * 0.5, 0.0, 0.0)),
        (Vec3::new(size * 0.4, 12.0, 0.0), Vec3::ZERO),
    ];
    let mut scene = new(name, 60.0, path);
    let floor = Material::from_rgb(0.4, 0.4, 0.4);
    let plane = scene.document.spawn_plane().scale(size, 1.0, size);
    let _ = plane.position(0.0, -0.5, 0.0).material(floor).build();
    for i in 0..side * side {
        let (x, z) = ((i % side) as f32, (i / side) as f32);
        let place = Vec3::new(x * 2.0 - size * 0.5, 0.0, z * 2.0 - size * 0.5);
        let object = if i % 2 == 0 {
            scene.document.spawn_cube()
        } else {
            scene.document.spawn_sphere()
        };
        let _ = object.position_vec(place).material(material(i)).build();
    }
    scene
}

/// The same field with point lights. The more there are, the less far each reaches, so that a
/// place is lit by about as many.
fn lights(count: u32) -> Scene {
    let mut scene = objects(2_500);
    scene.name = if count == 64 {
        "lights-64"
    } else {
        "lights-1024"
    };
    let side = f64::from(count).sqrt() as u32;
    let step = 96.0 / side as f32;
    for i in 0..side * side {
        let (x, z) = ((i % side) as f32, (i / side) as f32);
        let light = PointLight::new(Vec3::new(1.0, 0.8, 0.6), step).with_intensity(20.0);
        let start = (step - 96.0) * 0.5;
        let place = Vec3::new(x * step + start, 3.0, z * step + start);
        let _ = scene
            .document
            .spawn("Lamp")
            .position_vec(place)
            .component("PointLight", &light)
            .build();
    }
    scene
}
