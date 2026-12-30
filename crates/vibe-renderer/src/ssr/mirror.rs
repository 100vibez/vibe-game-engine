//! What a pixel mirrors for the reflections on the screen: its surface, or the clear coat over
//! it (REQ-RND-152, ADR-0223).

use std::borrow::Cow;

use wgpu::{BindGroupLayout, Device, ShaderStages};

use crate::work::CountedDevice;

/// Which layer of a surface the reflections on the screen serve, and where its reflectance is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Mirror {
    /// The surface. The G-buffer holds its reflectance: a frame without a clear coat.
    #[default]
    Surface,
    /// The surface. The G-buffer holds how much it reflects under its coat, all told.
    Share,
    /// The surface, whose reflectance follows from its base colour and metallic. The G-buffer
    /// holds the coat in its place.
    UnderCoat,
    /// The coat where a pixel has one, and the surface elsewhere. The G-buffer is the same.
    Coat,
}

impl Mirror {
    /// Whether the G-buffer holds the clear coat of each pixel.
    #[must_use]
    pub fn reads_coat(self) -> bool {
        matches!(self, Self::UnderCoat | Self::Coat)
    }

    fn on_screen(self) -> Cow<'static, str> {
        match self {
            Self::Surface | Self::Share => "".into(),
            Self::UnderCoat => "const COAT_ON_SCREEN: bool = false;\n".into(),
            Self::Coat => "const COAT_ON_SCREEN: bool = true;\n".into(),
        }
    }

    fn normal_and_roughness(self) -> Cow<'static, str> {
        if self.reads_coat() {
            shader_file!("ssr_mirror_coat.wgsl")
        } else {
            shader_file!("ssr_mirror_f0.wgsl")
        }
    }

    /// The shader that follows the rays.
    pub(super) fn trace_source(self) -> String {
        [
            shader_file!("ssr_raymarch.wgsl"),
            self.on_screen(),
            self.normal_and_roughness(),
        ]
        .concat()
    }

    /// The shader that draws what each ray brought back (REQ-RND-153): the light at its hit
    /// is read as wide as the cone of what mirrors at the pixel that sent it.
    pub(super) fn gather_source(self) -> String {
        [
            shader_file!("ssr_cone.wgsl"),
            shader_file!("ssr_gather.wgsl"),
            self.on_screen(),
            self.normal_and_roughness(),
        ]
        .concat()
    }

    /// The shader that puts what the rays hit into the picture.
    pub(super) fn resolve_source(self) -> String {
        let share = match self {
            Self::Surface => shader_file!("ssr_resolve_f0.wgsl"),
            Self::Share => shader_file!("ssr_resolve_share.wgsl"),
            Self::UnderCoat | Self::Coat => shader_file!("ssr_resolve_coat.wgsl"),
        };
        [
            shader_file!("ssr_cone.wgsl"),
            shader_file!("ssr_resolve.wgsl"),
            shader_file!("environment_brdf.wgsl"),
            self.on_screen(),
            self.normal_and_roughness(),
            share,
            shader_file!("reflection_probes.wgsl"),
        ]
        .concat()
    }

    /// The pictures of the G-buffer that the resolve reads (group 3): roughness (0), normals
    /// (1), their sampler (2), the marks of level water (3), and the base colour (4) in a frame with a
    /// clear coat.
    pub(super) fn resolve_layout(self, device: &Device) -> BindGroupLayout {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let mut entries = vec![
            entry(0, picture),
            entry(1, picture),
            entry(2, sampler),
            entry(3, picture),
        ];
        if self.reads_coat() {
            entries.push(entry(4, picture));
        }
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Resolve GBuffer Layout"),
            entries: &entries,
        })
    }
}

/// The marks of level water in a frame without any: one black pixel. A read beside it is black.
pub(crate) fn no_water(device: &Device) -> wgpu::TextureView {
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("SSR No Water"),
        size: wgpu::Extent3d::default(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: crate::water::MARKS_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// The pictures that the search reads (group 1): depth (0), normals (1), roughness (2), their
/// sampler (3), and the marks of level water (4).
pub(super) fn trace_layout(device: &Device) -> BindGroupLayout {
    let picture = |sample_type| wgpu::BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let values = picture(wgpu::TextureSampleType::Float { filterable: true });
    let types = [
        picture(wgpu::TextureSampleType::Depth),
        values,
        values,
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        values,
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::COMPUTE,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("SSR GBuffer Layout"),
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    fn check(source: &str) {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .unwrap_or_else(|error| panic!("{error:?}"));
    }

    // Without a GPU, as the pipelines put the shaders together.
    #[test]
    fn the_shaders_of_every_mirror_are_valid() {
        for mirror in [
            Mirror::Surface,
            Mirror::Share,
            Mirror::UnderCoat,
            Mirror::Coat,
        ] {
            check(&mirror.trace_source());
            check(&mirror.gather_source());
            check(&mirror.resolve_source());
        }
    }
}
