//! The textures of a material on the GPU.

use std::sync::Arc;

use wgpu::TextureView;

use super::TextureFlags;

/// GPU-side texture references for a material.
///
/// This struct holds the actual GPU texture views that can be bound to
/// the shader for texture sampling. Textures are wrapped in `Arc` to allow
/// sharing between multiple materials.
///
/// When a texture is `None`, the shader should use the corresponding
/// material uniform value instead (e.g., `base_color` from `ModelUniformPbr`).
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::material::MaterialTextures;
///
/// // Create with some textures
/// let textures = MaterialTextures {
///     base_color: Some(Arc::new(base_color_view)),
///     metallic_roughness: None,  // Will use uniform values
///     normal: Some(Arc::new(normal_view)),
///     emissive: None,
///     occlusion: None,
/// };
///
/// // Get flags for shader
/// let flags = textures.texture_flags();
/// ```
#[derive(Clone, Default)]
pub struct MaterialTextures {
    /// Base color / albedo texture (RGBA, sRGB).
    pub base_color: Option<Arc<TextureView>>,

    /// Metallic-roughness texture (G = roughness, B = metallic, per glTF convention).
    pub metallic_roughness: Option<Arc<TextureView>>,

    /// Normal map texture (RGB tangent-space normals, linear).
    pub normal: Option<Arc<TextureView>>,

    /// Emissive texture (RGB, sRGB).
    pub emissive: Option<Arc<TextureView>>,

    /// Ambient occlusion texture (R channel, linear).
    pub occlusion: Option<Arc<TextureView>>,
}

impl MaterialTextures {
    /// Creates a new empty `MaterialTextures` with no textures bound.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the texture flags indicating which textures are present.
    ///
    /// This value should be passed to the shader via `ModelUniformPbr::texture_flags`.
    #[must_use]
    pub fn texture_flags(&self) -> u32 {
        let mut flags = TextureFlags::NONE;

        if self.base_color.is_some() {
            flags |= TextureFlags::HAS_BASE_COLOR;
        }
        if self.metallic_roughness.is_some() {
            flags |= TextureFlags::HAS_METALLIC_ROUGHNESS;
        }
        if self.normal.is_some() {
            flags |= TextureFlags::HAS_NORMAL;
        }
        if self.emissive.is_some() {
            flags |= TextureFlags::HAS_EMISSIVE;
        }
        if self.occlusion.is_some() {
            flags |= TextureFlags::HAS_OCCLUSION;
        }

        flags
    }

    /// Sets the base color texture.
    #[must_use]
    pub fn with_base_color(mut self, view: Arc<TextureView>) -> Self {
        self.base_color = Some(view);
        self
    }

    /// Sets the metallic-roughness texture.
    #[must_use]
    pub fn with_metallic_roughness(mut self, view: Arc<TextureView>) -> Self {
        self.metallic_roughness = Some(view);
        self
    }

    /// Sets the normal map texture.
    #[must_use]
    pub fn with_normal(mut self, view: Arc<TextureView>) -> Self {
        self.normal = Some(view);
        self
    }

    /// Sets the emissive texture.
    #[must_use]
    pub fn with_emissive(mut self, view: Arc<TextureView>) -> Self {
        self.emissive = Some(view);
        self
    }

    /// Sets the occlusion texture.
    #[must_use]
    pub fn with_occlusion(mut self, view: Arc<TextureView>) -> Self {
        self.occlusion = Some(view);
        self
    }
}
