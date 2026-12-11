use glam::camera::rh::proj::directx;
use glam::Mat4;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Camera projection type.
///
/// Note: FOV is stored internally in radians, but serialized as degrees
/// for human-readable scene files.
#[derive(Clone, Copy, Debug)]
pub enum Projection {
    Perspective {
        fov: f32,    // Field of view in radians (internally)
        aspect: f32, // Aspect ratio (width/height)
        near: f32,   // Near clipping plane
        far: f32,    // Far clipping plane
    },
    Orthographic {
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        near: f32,
        far: f32,
    },
}

// Serde helper structs that use degrees for FOV (human-readable)
mod serde_projection {
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize)]
    pub enum ProjectionHelper {
        Perspective {
            fov: f32, // In degrees for JSON
            aspect: f32,
            near: f32,
            far: f32,
        },
        Orthographic {
            left: f32,
            right: f32,
            bottom: f32,
            top: f32,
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
            Projection::Perspective {
                fov,
                aspect,
                near,
                far,
            } => ProjectionHelper::Perspective {
                fov: fov.to_degrees(), // Convert radians -> degrees for output
                aspect,
                near,
                far,
            },
            Projection::Orthographic {
                left,
                right,
                bottom,
                top,
                near,
                far,
            } => ProjectionHelper::Orthographic {
                left,
                right,
                bottom,
                top,
                near,
                far,
            },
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
            ProjectionHelper::Perspective {
                fov,
                aspect,
                near,
                far,
            } => Projection::Perspective {
                fov: fov.to_radians(), // Convert degrees -> radians on load
                aspect,
                near,
                far,
            },
            ProjectionHelper::Orthographic {
                left,
                right,
                bottom,
                top,
                near,
                far,
            } => Projection::Orthographic {
                left,
                right,
                bottom,
                top,
                near,
                far,
            },
        })
    }
}

impl Default for Projection {
    fn default() -> Self {
        Self::Perspective {
            fov: 60.0_f32.to_radians(),
            aspect: 16.0 / 9.0,
            near: 0.1,
            far: 1000.0,
        }
    }
}

/// Camera component
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Camera {
    pub projection: Projection,
    pub is_active: bool,
}
vibe_core::component!(Camera);

impl Camera {
    #[must_use]
    pub fn perspective(fov_degrees: f32, aspect: f32, near: f32, far: f32) -> Self {
        // Convert fov to radians
        let fov = fov_degrees.to_radians();
        // Return Camera with Perspective projection
        Self {
            projection: Projection::Perspective {
                fov,
                aspect,
                near,
                far,
            },
            is_active: true,
        }
    }

    #[must_use]
    pub fn orthographic(size: f32, aspect: f32, near: f32, far: f32) -> Self {
        // Create orthographic projection
        let half_width = size * aspect * 0.5;
        let half_height = size * 0.5;

        Self {
            projection: Projection::Orthographic {
                left: -half_width,
                right: half_width,
                bottom: -half_height,
                top: half_height,
                near,
                far,
            },
            is_active: true,
        }
    }

    #[must_use]
    pub fn projection_matrix(&self) -> Mat4 {
        // Return projection matrix based on projection type
        // Right-handed, with depth from 0 to 1 as wgpu expects (`glam::camera::rh::proj::directx`)
        match self.projection {
            Projection::Perspective {
                fov,
                aspect,
                near,
                far,
            } => directx::perspective(fov, aspect, near, far),
            Projection::Orthographic {
                left,
                right,
                bottom,
                top,
                near,
                far,
            } => directx::orthographic(left, right, bottom, top, near, far),
        }
    }

    pub fn update_aspect(&mut self, aspect: f32) {
        // Update aspect ratio for perspective projection
        match &mut self.projection {
            Projection::Perspective {
                aspect: current_aspect,
                ..
            } => {
                *current_aspect = aspect;
            }
            Projection::Orthographic { left, right, .. } => {
                // For orthographic, maintain the height and adjust width
                let height = *right - *left;
                let half_width = (height / 2.0) * aspect;
                *left = -half_width;
                *right = half_width;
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
