//! What a new scene starts with (REQ-EDITOR-097): a sun, a sky lit by it and a camera exposed
//! for them, in the units of ADR-0040.

use glam::Vec3;
use vibe_renderer::{CameraExposure, DirectionalLight, Skybox};
use vibe_scene::{SceneBuilderExt, SceneDocument};

/// The illuminance of the sun of a clear day on a surface that faces it, in lux.
pub const SUN_LUX: f32 = 100_000.0;

/// The colour of the sun of a clear day in the afternoon: a little warmer than white.
pub const SUN_COLOR: Vec3 = Vec3::new(1.0, 0.95, 0.88);

/// The direction in which the light of the sun travels. The sun stands about 48 degrees
/// above the horizon, as in the demo's courtyard, and to the right of the view that the
/// editor's camera starts with: that view shows a face of a box in the sun, a face in the
/// shade and the shadow on the ground.
pub const SUN_DIRECTION: Vec3 = Vec3::new(-0.536, -0.742, 0.402);

/// The place of the camera: a few metres from the origin, on the side the editor's camera
/// starts on, and a little higher than a person's eyes.
pub const CAMERA_POSITION: Vec3 = Vec3::new(3.5, 2.0, 4.5);

/// The point the camera looks at: just above the origin, where the first object goes.
pub const CAMERA_TARGET: Vec3 = Vec3::new(0.0, 0.5, 0.0);

/// The vertical field of view of the camera, in degrees.
pub const CAMERA_FOV_DEGREES: f32 = 60.0;

/// Adds to `document` the entities that a new scene starts with: "Sun", a directional light
/// of [`SUN_LUX`] that casts shadows, "Sky", a [`Skybox`] without a picture, which the sun
/// lights (REQ-RND-048), and "Camera", the active camera, with the exposure of a sunny day.
pub fn add_daylight(document: &mut SceneDocument) {
    document
        .spawn("Sun")
        .position(0.0, 5.0, 0.0)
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
}

/// The sun of a new scene.
fn sun() -> DirectionalLight {
    DirectionalLight::new(SUN_DIRECTION, SUN_COLOR)
        .with_intensity(SUN_LUX)
        .with_shadows(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_renderer::Camera;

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
    fn req_editor_097_a_new_scene_has_a_sun_a_sky_and_an_exposed_camera() {
        let mut doc = SceneDocument::new("New");
        add_daylight(&mut doc);
        let names: Vec<&str> = doc.entities.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Sun", "Sky", "Camera"]);
        let sun: DirectionalLight = component(&doc, "Sun", "DirectionalLight");
        assert_eq!(sun.intensity, SUN_LUX);
        assert!(sun.cast_shadows);
        let sky: Skybox = component(&doc, "Sky", "Skybox");
        assert_eq!(sky.picture, None);
        let camera: Camera = component(&doc, "Camera", "Camera");
        assert!(camera.is_active);
        let exposure: CameraExposure = component(&doc, "Camera", "CameraExposure");
        assert_eq!(exposure.ev100, 15.0);
    }
}
