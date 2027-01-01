//! The component that describes the sky, and the data for drawing it.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

use crate::place_of_depth::way_from_picture;

/// The sky of a scene. It is the background, and it lights all objects.
///
/// Without a picture, the sky is a blue gradient.
///
/// ```
/// use vibe_renderer::Skybox;
///
/// let evening = Skybox::from_picture("assets/skies/evening.hdr")
///     .with_rotation(90.0)
///     .with_intensity(0.5);
/// # assert_eq!(evening.intensity, 0.5);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skybox {
    /// Path of an HDR picture that shows all directions (equirectangular, twice as wide as
    /// high). Its middle is in the direction of -Z.
    pub picture: Option<String>,
    /// Angle in degrees by which the picture is turned to the left, around the vertical axis.
    pub rotation: f32,
    /// Brightness factor for the sky and its light, applied after any calibration
    /// by [`illuminance`](Self::illuminance). Defaults to 1. For an uncalibrated
    /// picture, this is the luminance in cd/m² of a pixel with value 1.
    pub intensity: f32,
    /// Target illuminance in lux on a horizontal surface from an HDR picture
    /// without its sun. If this and the measured illuminance are positive, the
    /// renderer clips the sun and scales the picture to the target before applying
    /// [`intensity`](Self::intensity). Zero (the default) skips calibration.
    /// The built-in sky ignores this field. See
    /// [Light Units and Exposure](https://docs-next.vibe-engine.com/rendering/light-units).
    pub illuminance: f32,
}
vibe_core::component!(Skybox);

impl Default for Skybox {
    fn default() -> Self {
        Self {
            picture: None,
            rotation: 0.0,
            intensity: 1.0,
            illuminance: 0.0,
        }
    }
}

impl Skybox {
    /// The built-in sky, a blue gradient.
    #[must_use]
    pub fn procedural() -> Self {
        Self::default()
    }

    /// A sky from an HDR picture.
    #[must_use]
    pub fn from_picture(path: impl Into<String>) -> Self {
        Self {
            picture: Some(path.into()),
            ..Self::default()
        }
    }

    /// Sets the factor for the brightness.
    #[must_use]
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    /// Sets the target [illuminance](Self::illuminance) of an HDR picture in lux.
    #[must_use]
    pub fn with_illuminance(mut self, lux: f32) -> Self {
        self.illuminance = lux;
        self
    }

    /// Sets the angle in degrees by which the picture is turned to the left.
    #[must_use]
    pub fn with_rotation(mut self, degrees: f32) -> Self {
        self.rotation = degrees;
        self
    }
}

/// What the shader needs to draw the background.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SkyboxUniform {
    way_from_picture: [[f32; 4]; 4],
    camera_position: [f32; 4],
    params: [f32; 4],
    /// Direction towards the sun, and the illuminance that it gives; 0 without a sun disc.
    sun: [f32; 4],
}

impl SkyboxUniform {
    /// Creates the data for a camera. The background is black if the sky is not visible.
    #[must_use]
    pub fn new(view: Mat4, projection: Mat4, camera: Vec3, visible: bool) -> Self {
        Self {
            way_from_picture: way_from_picture(view, projection).to_cols_array_2d(),
            camera_position: camera.extend(1.0).to_array(),
            params: [f32::from(visible), 0.0, 0.0, 0.0],
            sun: [0.0; 4],
        }
    }

    /// Shows the disc of a sun in the direction `towards`, which gives the illuminance
    /// `illuminance` on a surface that faces it. The disc has the size of the sun seen from
    /// the earth, so its radiance is the illuminance divided by its solid angle.
    ///
    /// A sun belongs to the sky without a picture: with one, the background shows that sky
    /// from its table seen from the ground ([`crate::SkyMaps::sky_table`]), not from its cube
    /// map.
    #[must_use]
    pub fn with_sun(mut self, towards: Vec3, illuminance: f32) -> Self {
        let towards = towards.normalize_or_zero();
        self.sun = towards.extend(illuminance.max(0.0)).to_array();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_from_before_pictures_can_be_read() {
        let old = r#"{"texture": null, "intensity": 0.5}"#;
        let sky: Skybox = serde_json::from_str(old).expect("the old fields are read");
        assert_eq!(sky, Skybox::procedural().with_intensity(0.5));
    }
}
