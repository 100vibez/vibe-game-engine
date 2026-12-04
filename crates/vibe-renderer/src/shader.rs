use wgpu::{Device, ShaderModule};

/// Embedded unlit shader source
pub const UNLIT_SHADER: &str = include_str!("shaders/unlit.wgsl");

/// Embedded textured shader source
pub const TEXTURED_SHADER: &str = include_str!("shaders/textured.wgsl");

/// Embedded PBR forward lighting shader source
pub const PBR_FORWARD_SHADER: &str = concat!(
    include_str!("shaders/pbr_forward.wgsl"),
    include_str!("shaders/probes.wgsl"),
    include_str!("shaders/probe_common.wgsl")
);

/// Embedded shadow mapping shader source
pub const SHADOW_SHADER: &str = include_str!("shaders/shadow.wgsl");

/// Embedded skybox shader source
pub const SKYBOX_SHADER: &str = include_str!("shaders/skybox.wgsl");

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
