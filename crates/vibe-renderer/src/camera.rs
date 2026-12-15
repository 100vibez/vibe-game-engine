use glam::camera::rh::proj::directx;
use glam::Mat4;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Camera projection type.
///
/// The width of the view follows the shape of the picture that is drawn, with both
/// projections: the same scene in a wider window shows more at the sides.
///
/// Note: FOV is stored internally in radians, but serialized as degrees
/// for human-readable scene files.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    Perspective {
        /// Vertical field of view, in radians.
        fov: f32,
        near: f32, // Near clipping plane
        far: f32,  // Far clipping plane
    },
    Orthographic {
        /// Height of the view in world units. One that is zero, negative or not a finite
        /// number is drawn as [`Projection::FALLBACK_HEIGHT`].
        height: f32,
        near: f32, // Near clipping plane
        far: f32,  // Far clipping plane
    },
}

impl Projection {
    /// The height in world units that an orthographic view is drawn with when its own cannot
    /// be used.
    pub const FALLBACK_HEIGHT: f32 = 10.0;

    /// Whether the view can be drawn with the height it has. Always true with perspective.
    #[must_use]
    pub fn has_usable_height(&self) -> bool {
        match *self {
            Self::Perspective { .. } => true,
            Self::Orthographic { height, .. } => height.is_finite() && height > 0.0,
        }
    }

    /// The `near` and `far` that a view is drawn with when its own cannot be used.
    pub const FALLBACK_PLANES: (f32, f32) = (0.1, 1000.0);

    /// Whether the view can be drawn with its `near` and `far`: two finite numbers, `near`
    /// before `far`, and with perspective both in front of the camera. Two equal values would
    /// give a projection that is not a finite number.
    #[must_use]
    pub fn has_usable_planes(&self) -> bool {
        let (near, far, perspective) = match *self {
            Self::Perspective { near, far, .. } => (near, far, true),
            Self::Orthographic { near, far, .. } => (near, far, false),
        };
        near.is_finite() && far.is_finite() && near < far && (!perspective || near > 0.0)
    }

    /// The `near` and `far` that the view is drawn with: its own, or
    /// [`Projection::FALLBACK_PLANES`] when they cannot be used.
    #[must_use]
    pub fn planes(&self) -> (f32, f32) {
        match *self {
            _ if !self.has_usable_planes() => Self::FALLBACK_PLANES,
            Self::Perspective { near, far, .. } | Self::Orthographic { near, far, .. } => {
                (near, far)
            }
        }
    }
}

// Serde helper structs that use degrees for FOV (human-readable)
mod serde_projection {
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize)]
    pub enum ProjectionHelper {
        Perspective {
            fov: f32, // In degrees for JSON
            near: f32,
            far: f32,
        },
        Orthographic {
            height: f32,
            near: f32,
            far: f32,
        },
    }
}

impl Serialize for Projection {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        use serde_projection::ProjectionHelper;

        let helper = match *self {
            Projection::Perspective { fov, near, far } => ProjectionHelper::Perspective {
                fov: fov.to_degrees(), // Convert radians -> degrees for output
                near,
                far,
            },
            Projection::Orthographic { height, near, far } => {
                ProjectionHelper::Orthographic { height, near, far }
            }
        };
        helper.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Projection {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde_projection::ProjectionHelper;

        let helper = ProjectionHelper::deserialize(deserializer)?;
        Ok(match helper {
            ProjectionHelper::Perspective { fov, near, far } => Projection::Perspective {
                fov: fov.to_radians(), // Convert degrees -> radians on load
                near,
                far,
            },
            ProjectionHelper::Orthographic { height, near, far } => {
                Projection::Orthographic { height, near, far }
            }
        })
    }
}

impl Default for Projection {
    fn default() -> Self {
        Self::Perspective {
            fov: 60.0_f32.to_radians(),
            near: 0.1,
            far: 1000.0,
        }
    }
}

/// The exposure of a camera, as a photographer sets it: in EV100, the exposure value at the
/// sensitivity ISO 100. Put on the entity of a camera, it sets how bright the light of the
/// scene is shown when that camera is active. Without it, the light is shown as it is.
///
/// Sunlit places have about EV100 15, places in the shade of a sunny day about 12, a bright
/// room about 7, a street at night about 0. Each step of 1 halves the brightness of the
/// picture.
///
/// The light that reaches the sensor of a camera is `exposure()` times the luminance of the
/// scene, as Lagarde and de Rousiers derive it from the saturation-based speed of ISO 12232
/// (SIGGRAPH 2014 course, section 5.1): a luminance of 1.2 · 2^EV100 cd/m² reaches 1.
///
/// ```
/// use vibe_renderer::CameraExposure;
///
/// let sunny = CameraExposure::default();
/// assert_eq!(sunny.ev100, 15.0);
/// let indoors = CameraExposure::new(7.0);
/// assert!(indoors.exposure() > sunny.exposure());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraExposure {
    /// The exposure value at ISO 100.
    pub ev100: f32,
}
vibe_core::component!(CameraExposure);

impl CameraExposure {
    /// The exposure of a sunlit scene.
    pub const SUNNY: f32 = 15.0;

    /// An exposure of `ev100`.
    #[must_use]
    pub fn new(ev100: f32) -> Self {
        Self { ev100 }
    }

    /// The factor that turns a luminance in cd/m² into the light that the picture holds:
    /// 1 / (1.2 · 2^EV100).
    #[must_use]
    pub fn exposure(self) -> f32 {
        1.0 / (1.2 * self.ev100.exp2())
    }
}

impl Default for CameraExposure {
    fn default() -> Self {
        Self::new(Self::SUNNY)
    }
}

/// Camera component
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camera {
    pub projection: Projection,
    pub is_active: bool,
}
vibe_core::component!(Camera);

impl Camera {
    /// A camera with perspective, whose vertical field of view is `fov_degrees`. The width of
    /// its view follows the picture.
    #[must_use]
    pub fn perspective(fov_degrees: f32, near: f32, far: f32) -> Self {
        Self {
            projection: Projection::Perspective {
                fov: fov_degrees.to_radians(),
                near,
                far,
            },
            is_active: true,
        }
    }

    /// A camera without perspective, whose view is `height` world units high.
    #[must_use]
    pub fn orthographic(height: f32, near: f32, far: f32) -> Self {
        Self {
            projection: Projection::Orthographic { height, near, far },
            is_active: true,
        }
    }

    /// The projection for a picture with this aspect ratio (width divided by height), with the
    /// planes of [`Projection::planes`].
    ///
    /// Right-handed, with depth from 0 to 1 as wgpu expects (`glam::camera::rh::proj::directx`).
    #[must_use]
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        let (near, far) = self.projection.planes();
        match self.projection {
            Projection::Perspective { fov, .. } => directx::perspective(fov, aspect, near, far),
            Projection::Orthographic { height, .. } => {
                let height = if self.projection.has_usable_height() {
                    height
                } else {
                    Projection::FALLBACK_HEIGHT
                };
                let (right, top) = (height * aspect / 2.0, height / 2.0);
                directx::orthographic(-right, right, -top, top, near, far)
            }
        }
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            projection: Projection::default(),
            is_active: true,
        }
    }
}

/// Camera uniform data for GPU
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],
}

impl CameraUniform {
    #[must_use]
    pub fn new() -> Self {
        Self {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
        }
    }

    pub fn update(&mut self, view: Mat4, projection: Mat4) {
        self.view_proj = (projection * view).to_cols_array_2d();
    }
}

impl Default for CameraUniform {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// Where a camera shows a point that it has in front of it, from -1 to 1.
    fn shown(camera: &Camera, aspect: f32, point: Vec3) -> Vec3 {
        camera.projection_matrix(aspect).project_point3(point)
    }

    // REQ-RND-039, criteria 1 and 2
    #[test]
    fn req_rnd_039_the_height_is_kept_and_the_width_follows_the_picture() {
        let camera = Camera::orthographic(8.0, 1.0, 101.0);
        for aspect in [0.5, 1.0, 16.0 / 9.0, 4.0] {
            let corner = shown(&camera, aspect, Vec3::new(4.0 * aspect, 4.0, -51.0));
            let expected = Vec3::new(1.0, 1.0, 0.5);
            assert!(corner.abs_diff_eq(expected, 1e-5), "{aspect}: {corner}");
            let opposite = shown(&camera, aspect, Vec3::new(-4.0 * aspect, -4.0, -1.0));
            let expected = Vec3::new(-1.0, -1.0, 0.0);
            assert!(opposite.abs_diff_eq(expected, 1e-5), "{aspect}: {opposite}");
        }
    }

    // REQ-RND-039, criterion 4
    #[test]
    fn req_rnd_039_a_height_that_cannot_be_used_is_drawn_as_the_fallback() {
        let fallback = Camera::orthographic(Projection::FALLBACK_HEIGHT, 0.1, 100.0);
        assert!(fallback.projection.has_usable_height());
        for height in [0.0, -0.0, -5.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let camera = Camera::orthographic(height, 0.1, 100.0);
            assert!(!camera.projection.has_usable_height(), "{height}");
            let drawn = camera.projection_matrix(2.0);
            assert_eq!(drawn, fallback.projection_matrix(2.0), "{height}");
        }
    }

    // REQ-RND-001, criterion 5
    #[test]
    fn req_rnd_001_planes_that_cannot_be_used_are_drawn_as_the_fallback() {
        let (near, far) = Projection::FALLBACK_PLANES;
        let lenses: [fn(f32, f32) -> Camera; 2] = [
            |near, far| Camera::perspective(60.0, near, far),
            |near, far| Camera::orthographic(8.0, near, far),
        ];
        for lens in lenses {
            let fallback = lens(near, far).projection_matrix(1.5);
            let unusable = [
                (1.0, 1.0),
                (5.0, 2.0),
                (f32::NAN, 10.0),
                (0.1, f32::INFINITY),
            ];
            for (near, far) in unusable {
                let camera = lens(near, far);
                assert!(!camera.projection.has_usable_planes(), "{camera:?}");
                let drawn = camera.projection_matrix(1.5);
                assert_eq!(drawn, fallback, "{camera:?}");
                assert!(drawn.is_finite(), "{camera:?}");
            }
        }
        let behind = |near| Camera::perspective(60.0, near, 10.0).projection;
        assert!(!behind(0.0).has_usable_planes());
        assert!(!behind(-1.0).has_usable_planes());
        let flat_behind = Camera::orthographic(8.0, -1.0, 10.0).projection;
        assert!(flat_behind.has_usable_planes());
    }

    // REQ-RND-039, criterion 5
    #[test]
    fn req_rnd_039_a_scene_file_has_the_height_and_no_borders() {
        let camera = Camera::orthographic(12.0, 0.5, 100.0);
        let written = serde_json::to_value(camera.projection).expect("a projection is written");
        let expected = serde_json::json!({
            "Orthographic": { "height": 12.0, "near": 0.5, "far": 100.0 }
        });
        assert_eq!(written, expected);
        let read: Projection = serde_json::from_value(written).expect("it is read back");
        let Projection::Orthographic { height, near, far } = read else {
            panic!("{read:?}");
        };
        assert_eq!((height, near, far), (12.0, 0.5, 100.0));
    }

    // REQ-RND-039, criterion 7
    #[test]
    fn req_rnd_039_a_perspective_camera_has_no_aspect_ratio() {
        let camera = Camera::perspective(60.0, 0.5, 100.0);
        let written = serde_json::to_value(camera.projection).expect("a projection is written");
        let fields = written["Perspective"]
            .as_object()
            .expect("the fields of perspective");
        let mut names: Vec<&str> = fields.keys().map(String::as_str).collect();
        names.sort_unstable();
        assert_eq!(names, ["far", "fov", "near"]);
    }
}
