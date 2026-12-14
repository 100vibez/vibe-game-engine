use wgpu::{Device, ShaderModule};

/// Embedded unlit shader source
pub const UNLIT_SHADER: &str = include_str!("shaders/unlit.wgsl");

/// Embedded shadow mapping shader source
pub const SHADOW_SHADER: &str = include_str!("shaders/shadow.wgsl");

/// Creates a shader module from the provided source code.
///
/// # Arguments
///
/// * `device` - The WebGPU device to create the shader module on
/// * `source` - The WGSL shader source code
/// * `label` - A debug label for the shader module
///
/// # Returns
///
/// A compiled shader module ready for use in render pipelines
#[must_use]
pub fn create_shader_module(device: &Device, source: &str, label: &str) -> ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// How a material places its textures on a vertex: the function `map_vertex`, which the
/// shaders that read the textures of materials call (REQ-RND-043).
pub const TEXTURE_MAPPING: &str = include_str!("shaders/texture_mapping.wgsl");

/// Creates a shader module that reads the textures of materials: `source` after
/// [`TEXTURE_MAPPING`].
#[must_use]
pub fn create_material_shader(device: &Device, source: &str, label: &str) -> ShaderModule {
    create_shader_module(device, &format!("{TEXTURE_MAPPING}\n{source}"), label)
}
