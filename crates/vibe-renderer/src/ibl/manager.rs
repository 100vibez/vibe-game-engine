//! IBL Manager implementation.
//!
//! Coordinates the generation and lifecycle of IBL textures.

use std::sync::Arc;

use wgpu::util::DeviceExt;
use wgpu::{BindGroup, BindGroupLayout, Device, Queue, Sampler, Texture, TextureView};

use crate::brdf_lut::BrdfLut;
use crate::irradiance::{f32_to_f16, IrradianceMap};
use crate::pbr::{create_ibl_bind_group, create_ibl_bind_group_layout};
use crate::prefilter::PrefilterMap;
use crate::skybox::CubeMapTexture;

/// Manages IBL (Image-Based Lighting) resources for PBR rendering.
///
/// The `IblManager` generates and holds all textures required for IBL:
/// - BRDF LUT (256x256, generated once)
/// - Irradiance map (32x32 per face, from procedural sky)
/// - Prefilter map (128x128 base with 5 mip levels, from procedural sky)
///
/// These textures are combined into a bind group that can be used directly
/// with the PBR shader at bind group index 5.
///
/// # Generation
///
/// All textures are generated using GPU compute shaders for performance.
/// Generation typically takes 100-500ms on first creation but is a one-time
/// cost that provides proper IBL for metallic materials.
///
/// # Example
///
/// ```ignore
/// let ibl_manager = IblManager::new(&device, &queue);
///
/// // In your render loop:
/// render_pass.set_bind_group(5, ibl_manager.bind_group(), &[]);
/// ```
pub struct IblManager {
    /// Pre-computed BRDF lookup table.
    brdf_lut: BrdfLut,
    /// Irradiance map for diffuse IBL.
    irradiance_map: IrradianceMap,
    /// Pre-filtered environment map for specular IBL.
    prefilter_map: PrefilterMap,
    /// Cached IBL bind group for rendering (wrapped in Arc for sharing).
    bind_group: Arc<BindGroup>,
    /// Bind group layout (stored for potential regeneration).
    bind_group_layout: BindGroupLayout,
}

impl IblManager {
    /// Creates a new `IblManager` with procedural sky IBL.
    ///
    /// This generates all IBL textures from a procedural sky:
    /// - BRDF LUT: 256x256 pre-computed lookup table
    /// - Irradiance map: 32x32 per face diffuse convolution
    /// - Prefilter map: 128x128 base with 5 mip levels for roughness
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue for compute shader execution
    ///
    /// # Performance
    ///
    /// Generation uses GPU compute shaders and typically takes 100-500ms.
    /// This should be done once during initialization.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue) -> Self {
        log::info!("Generating IBL textures from procedural sky...");

        // Generate BRDF LUT (always the same, doesn't depend on environment)
        log::debug!("Generating BRDF LUT (256x256)...");
        let brdf_lut = BrdfLut::generate(device, queue);

        // Generate irradiance map from procedural sky
        log::debug!("Generating irradiance map (32x32 per face)...");
        let irradiance_map = IrradianceMap::default_procedural(device, queue);

        // Generate prefilter map from procedural sky
        // Note: PrefilterMap::generate() ignores the source cubemap parameter
        // and uses procedural sky directly via GPU compute
        log::debug!("Generating prefilter map (128x128 base, 5 mips)...");
        let dummy_cubemap = CubeMapTexture::new(device, 1);
        let prefilter_map = PrefilterMap::generate(device, queue, &dummy_cubemap);

        log::info!("IBL textures generated successfully");
        Self::from_maps(device, brdf_lut, irradiance_map, prefilter_map)
    }

    /// Creates the light of a sky with the same brightness in all directions.
    ///
    /// It has a known effect on every surface, so it is used for checking the
    /// light model. With a brightness of 0, the sky gives no light.
    #[must_use]
    pub fn uniform(device: &Device, queue: &Queue, brightness: f32) -> Self {
        // All directions are equal, so one pixel for each face is enough, and no
        // filtering for rough surfaces is needed.
        let (texture, view, sampler) = create_uniform_cube(device, queue, brightness);
        let irradiance_map = IrradianceMap {
            texture,
            view,
            sampler,
            size: 1,
        };
        let (texture, view, sampler) = create_uniform_cube(device, queue, brightness);
        let prefilter_map = PrefilterMap {
            texture,
            view,
            sampler,
            mip_levels: 1,
            base_size: 1,
        };
        let brdf_lut = BrdfLut::generate(device, queue);
        Self::from_maps(device, brdf_lut, irradiance_map, prefilter_map)
    }

    fn from_maps(
        device: &Device,
        brdf_lut: BrdfLut,
        irradiance_map: IrradianceMap,
        prefilter_map: PrefilterMap,
    ) -> Self {
        let bind_group_layout = create_ibl_bind_group_layout(device);
        let bind_group = Arc::new(create_ibl_bind_group(
            device,
            &bind_group_layout,
            &brdf_lut,
            &irradiance_map,
            &prefilter_map,
        ));

        Self {
            brdf_lut,
            irradiance_map,
            prefilter_map,
            bind_group,
            bind_group_layout,
        }
    }

    /// Returns the IBL bind group for use in rendering.
    ///
    /// This bind group should be set at index 5 when using the PBR shader.
    #[must_use]
    pub fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }

    /// Returns a cloned Arc to the IBL bind group.
    ///
    /// This is useful when you need to store the bind group in PassResources
    /// or share it across multiple render passes.
    #[must_use]
    pub fn bind_group_arc(&self) -> Arc<BindGroup> {
        Arc::clone(&self.bind_group)
    }

    /// Returns the bind group layout.
    #[must_use]
    pub fn bind_group_layout(&self) -> &BindGroupLayout {
        &self.bind_group_layout
    }

    /// Returns a reference to the BRDF LUT.
    #[must_use]
    pub fn brdf_lut(&self) -> &BrdfLut {
        &self.brdf_lut
    }

    /// Returns a reference to the irradiance map.
    #[must_use]
    pub fn irradiance_map(&self) -> &IrradianceMap {
        &self.irradiance_map
    }

    /// Returns a reference to the prefilter map.
    #[must_use]
    pub fn prefilter_map(&self) -> &PrefilterMap {
        &self.prefilter_map
    }
}

/// Creates a cube map with one pixel for each face.
fn create_uniform_cube(
    device: &Device,
    queue: &Queue,
    brightness: f32,
) -> (Texture, TextureView, Sampler) {
    let pixel = [brightness, brightness, brightness, 1.0].map(f32_to_f16);
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("Uniform Sky"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(&[pixel; 6]),
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    (texture, view, sampler)
}

impl std::fmt::Debug for IblManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IblManager")
            .field("brdf_lut_size", &self.brdf_lut.size)
            .field("irradiance_map_size", &self.irradiance_map.size)
            .field("prefilter_base_size", &self.prefilter_map.base_size)
            .field("prefilter_mip_levels", &self.prefilter_map.mip_levels)
            .finish()
    }
}
