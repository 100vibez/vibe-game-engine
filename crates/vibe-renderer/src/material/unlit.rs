//! The uniform of the unlit shader.

/// Simple model uniform for unlit rendering.
///
/// This struct is designed for the unlit shader which only needs:
/// - Model transformation matrix
/// - Base color
///
/// Layout matches unlit.wgsl `ModelUniform`:
/// - model: mat4x4 (64 bytes)
/// - color: vec4 (16 bytes)
///
/// Total: 80 bytes
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UnlitModelUniform {
    /// Model transformation matrix (4x4).
    pub model: [[f32; 4]; 4],
    /// Base color (RGBA).
    pub color: [f32; 4],
}

impl UnlitModelUniform {
    /// Creates a new unlit model uniform with identity matrix and white color.
    #[must_use]
    pub fn new() -> Self {
        Self {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    /// Creates an unlit model uniform with the given color.
    #[must_use]
    pub fn with_color(color: [f32; 4]) -> Self {
        Self {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            color,
        }
    }

    /// Sets the model matrix.
    #[must_use]
    pub fn with_model(mut self, model: glam::Mat4) -> Self {
        self.model = model.to_cols_array_2d();
        self
    }
}

impl Default for UnlitModelUniform {
    fn default() -> Self {
        Self::new()
    }
}
