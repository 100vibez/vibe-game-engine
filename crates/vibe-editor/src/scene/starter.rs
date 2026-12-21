//! What a new scene starts with (REQ-EDITOR-097): a sun, a sky lit by it, a camera exposed
//! for them, in the units of ADR-0040, and a floor that takes the shadows.

use glam::{Vec3, Vec4};
use vibe_renderer::{CameraExposure, DirectionalLight, Material, Skybox};
use vibe_scene::{RigidBodyType, SceneBuilderExt, SceneDocument};

/// The illuminance of the sun of a clear day on a surface that faces it, in lux.
pub const SUN_LUX: f32 = 100_000.0;

/// The colour of the sun of a clear day in the afternoon: a little warmer than white.
pub const SUN_COLOR: Vec3 = Vec3::new(1.0, 0.95, 0.88);

/// The direction in which the light of the sun travels. The sun stands about 48 degrees
/// above the horizon, as in the demo's courtyard, and to the right of the view that the
/// editor's camera starts with: that view shows a face of a box in the sun, a face in the
/// shade and the shadow on the ground.
pub const SUN_DIRECTION: Vec3 = Vec3::new(-0.536, -0.742, 0.402);

/// The place of the sun's entity: above the origin, where its marker is seen. A directional
/// light is the same wherever it is.
pub const SUN_POSITION: Vec3 = Vec3::new(0.0, 5.0, 0.0);

/// The place of the camera: a few metres from the origin, on the side the editor's camera
/// starts on, and a little higher than a person's eyes.
pub const CAMERA_POSITION: Vec3 = Vec3::new(3.5, 2.0, 4.5);

/// The point the camera looks at: just above the origin, where the first object goes.
pub const CAMERA_TARGET: Vec3 = Vec3::new(0.0, 0.5, 0.0);

/// The vertical field of view of the camera, in degrees.
pub const CAMERA_FOV_DEGREES: f32 = 60.0;

/// The length of each side of the floor, in metres: from the camera of the scene and the
/// start view of the editor, its edge lies about a tenth of a degree below the horizon, so no
/// strip of the sky's ground shows between them.
pub const FLOOR_SIZE: f32 = 2000.0;

/// The albedo of the floor, that of concrete: a neutral grey that is lit by the sun without
/// becoming white, and on which the grid and the shadows of what stands on it are seen.
pub const FLOOR_ALBEDO: f32 = 0.3;

/// The thickness of the floor, in metres: its top is at the height 0, and its collider is as
/// thick, so that what falls on it in a game does not pass through.
pub const FLOOR_THICKNESS: f32 = 0.1;

/// Adds to `document` the entities that a new scene starts with: "Sun", a directional light
/// of [`SUN_LUX`] that casts shadows, "Sky", a [`Skybox`] without a picture, which the sun
/// lights (REQ-RND-048), "Camera", the active camera, with the exposure of a sunny day, and
/// "Floor", a slab of [`FLOOR_SIZE`] and [`FLOOR_THICKNESS`] whose top is at the height 0, with
/// a matte grey of [`FLOOR_ALBEDO`] and a static collider of its size.
pub fn add_daylight(document: &mut SceneDocument) {
    document
        .spawn("Sun")
        .position_vec(SUN_POSITION)
        .component("DirectionalLight", &sun())
        .build();
    document
        .spawn("Sky")
        .component("Skybox", &Skybox::procedural())
        .build();
    document
        .spawn("Camera")
        .position_vec(CAMERA_POSITION)
        .looking_at(CAMERA_TARGET)
        .camera_perspective(CAMERA_FOV_DEGREES)
        .component(
            "CameraExposure",
            &CameraExposure::new(CameraExposure::SUNNY),
        )
        .build();
    document
        .spawn("Floor")
        .position(0.0, -FLOOR_THICKNESS / 2.0, 0.0)
        .scale(FLOOR_SIZE, FLOOR_THICKNESS, FLOOR_SIZE)
        .mesh_cube()
        .material(floor())
        .rigid_body(RigidBodyType::Static)
        .collider_box(0.5, 0.5, 0.5)
        .build();
}

/// The material of the floor of a new scene: matte grey with detail fixed to the surface.
fn floor() -> Material {
    Material {
        base_color: Vec4::new(FLOOR_ALBEDO, FLOOR_ALBEDO, FLOOR_ALBEDO, 1.0),
        metallic: 0.0,
        roughness: 1.0,
        texture_mapping: vibe_renderer::TextureMapping::Ground,
        ..Material::default()
    }
}

/// The sun of a new scene, which the Environment pane's Add Sun adds too (REQ-EDITOR-271).
pub fn sun() -> DirectionalLight {
    DirectionalLight::new(SUN_DIRECTION, SUN_COLOR)
        .with_intensity(SUN_LUX)
        .with_shadows(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_renderer::{Camera, Mesh, MeshSource, PrimitiveType};

    fn component<T: serde::de::DeserializeOwned>(
        doc: &SceneDocument,
        entity: &str,
        name: &str,
    ) -> T {
        let entity = doc.entities.iter().find(|e| e.name == entity);
        let data = entity.and_then(|e| e.components.get(name));
        data.expect("the component").to_value().expect("readable")
    }

    // REQ-EDITOR-097, criteria 1 to 3
    #[test]
    fn req_editor_097_a_new_scene_has_a_sun_a_sky_an_exposed_camera_and_a_floor() {
        let mut doc = SceneDocument::new("New");
        add_daylight(&mut doc);
        let names: Vec<&str> = doc.entities.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Sun", "Sky", "Camera", "Floor"]);
        let sun: DirectionalLight = component(&doc, "Sun", "DirectionalLight");
        assert_eq!(sun.intensity, SUN_LUX);
        assert!(sun.cast_shadows);
        let sky: Skybox = component(&doc, "Sky", "Skybox");
        assert_eq!(sky.picture, None);
        let camera: Camera = component(&doc, "Camera", "Camera");
        assert!(camera.is_active);
        let exposure: CameraExposure = component(&doc, "Camera", "CameraExposure");
        assert_eq!(exposure.ev100, 15.0);
        let floor = doc.entities.iter().find(|e| e.name == "Floor");
        let floor = floor.expect("a floor");
        let half = FLOOR_THICKNESS / 2.0;
        assert_eq!(floor.transform.position, Vec3::new(0.0, -half, 0.0));
        let size = Vec3::new(FLOOR_SIZE, FLOOR_THICKNESS, FLOOR_SIZE);
        assert_eq!(floor.transform.scale, size);
        let mesh: Mesh = component(&doc, "Floor", "Mesh");
        let cube = matches!(mesh.source, MeshSource::Primitive(PrimitiveType::Cube));
        assert!(cube, "{:?}", mesh.source);
        let material: Material = component(&doc, "Floor", "Material");
        assert_eq!(material.base_color, Vec4::new(0.3, 0.3, 0.3, 1.0));
        assert_eq!((material.metallic, material.roughness), (0.0, 1.0));
        assert_eq!(material.base_color_texture, None);
        assert_eq!(
            material.texture_mapping,
            vibe_renderer::TextureMapping::Ground
        );
    }

    // REQ-EDITOR-097, criterion 6
    #[test]
    fn req_editor_097_the_floor_has_a_static_collider_of_its_size() {
        let mut doc = SceneDocument::new("New");
        add_daylight(&mut doc);
        let floor = doc.entities.iter().find(|e| e.name == "Floor");
        let floor = floor.expect("a floor");
        let body = floor.components.get("RigidBody").map(|data| data.0.clone());
        assert_eq!(body, Some(serde_json::json!("Static")));
        let collider = floor.components.get("Collider").expect("a collider");
        let shape = serde_json::json!({ "Box": { "half_extents": [0.5, 0.5, 0.5] } });
        assert_eq!(collider.get("shape"), Some(&shape), "the box of the slab");
    }
}
