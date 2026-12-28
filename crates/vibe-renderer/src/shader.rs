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
    crate::shader_files::note_module(label, source);
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// How a material places its textures on a vertex: the function `map_vertex`, which the
/// shaders that read the textures of materials call (REQ-RND-046).
pub const TEXTURE_MAPPING: &str = include_str!("shaders/texture_mapping.wgsl");

/// How the curvature of a surface widens its roughness: the functions `curvature_spread` and
/// `widened_roughness` (ADR-0098).
pub const CURVATURE: &str = include_str!("shaders/curvature.wgsl");

/// How the maps of a material are read in the picture: the functions `place_reads`, `read_map`
/// and `read_normal`, for a material that hides the repeats of its maps (REQ-RND-085) or another.
pub(crate) fn material_reads(hides_repeats: bool) -> std::borrow::Cow<'static, str> {
    if hides_repeats {
        shader_file!("material_reads_varied.wgsl")
    } else {
        shader_file!("material_reads.wgsl")
    }
}

/// The shader of the G-buffer. Its second picture holds the light that surfaces reflect straight
/// back or, in a frame with clear coats whose surfaces are lit afterwards, the coats (ADR-0223).
pub(crate) fn gbuffer(deferred: bool, coats: bool) -> String {
    let reflectance = match (deferred, coats) {
        (_, false) => shader_file!("gbuffer_f0.wgsl"),
        (true, true) => shader_file!("gbuffer_coat.wgsl"),
        (false, true) => shader_file!("gbuffer_f0_under_coat.wgsl"),
    };
    let mut surface = shader_file!("gbuffer.wgsl").into_owned();
    if coats && !deferred {
        // The other frames keep the vertices as they are, to the last bit of their places.
        let (field, value) = ("row: u32,\n}", "    out.row = row;\n");
        let place = "row: u32,\n    @location(6) world_position: vec3<f32>,\n}";
        surface = surface.replace(field, place);
        let given = format!("{value}    out.world_position = world_position.xyz;\n");
        surface = surface.replace(value, &given);
    }
    [
        surface.into(),
        shader_file!("environment_brdf.wgsl"),
        shader_file!("coat_row.wgsl"),
        reflectance,
    ]
    .concat()
}

/// Creates a shader module that reads the textures of materials: `source` after
/// [`TEXTURE_MAPPING`] and [`CURVATURE`].
#[must_use]
pub fn create_material_shader(device: &Device, source: &str, label: &str) -> ShaderModule {
    create_shader_module(device, &material_shader_source(source), label)
}

/// The whole text of a shader that [`create_material_shader`] makes from `source`.
pub(crate) fn material_shader_source(source: &str) -> String {
    let mapping = shader_file!("texture_mapping.wgsl");
    let curvature = shader_file!("curvature.wgsl");
    format!("{mapping}\n{curvature}\n{source}")
}
