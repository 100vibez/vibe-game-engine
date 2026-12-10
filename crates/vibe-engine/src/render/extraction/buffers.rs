//! The buffers of the frame that are made from what was read from the world.

use std::sync::Arc;

use bytemuck::Zeroable;
use vibe_renderer::pass::LightBuffers;
use vibe_renderer::work::CountedDevice;
use vibe_renderer::{
    contact_shadows::ContactShadowUniform, CameraUniformPbr, ContactShadowSettings, ContactShadows,
    LampUniform, LightClusters, Lighting, RenderConfig, SkyboxUniform, SunShadows,
};
use wgpu::{Buffer, Device};

use super::{CameraData, TEXTURE_LOD_BIAS};

/// Creates a GPU buffer containing the camera uniform data.
///
/// The buffer contains view, projection, view_proj matrices and camera position,
/// ready to be bound to the PBR shader's camera bind group.
pub(crate) fn create_camera_buffer(
    device: &Device,
    camera_data: &CameraData,
    mixes_frames: bool,
) -> Buffer {
    let mut uniform = CameraUniformPbr::from_matrices(
        camera_data.view,
        camera_data.projection,
        camera_data.position,
    );
    // The material shaders read the bias from the unused fourth part of the position.
    uniform.camera_position[3] = if mixes_frames { TEXTURE_LOD_BIAS } else { 0.0 };

    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Camera Uniform Buffer"),
        contents: bytemuck::bytes_of(&uniform),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Sends the lights to the GPU, sorted for a camera.
pub(crate) fn create_light_buffers(
    device: &Device,
    lighting: &Lighting,
    camera: &CameraData,
) -> LightBuffers {
    let clusters = LightClusters::new(
        &lighting.lamps,
        &camera.view,
        &camera.projection,
        camera.near,
    );
    let mut uniform = lighting.uniform;
    uniform.clusters = clusters.uniform;
    let create = |label, contents, usage| {
        Arc::new(device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage,
        }))
    };
    // A buffer cannot be empty.
    let no_lamp = [LampUniform::zeroed()];
    let lamps = match lighting.lamps.as_slice() {
        [] => &no_lamp,
        lamps => lamps,
    };
    let storage = wgpu::BufferUsages::STORAGE;
    LightBuffers {
        lighting: create(
            "Lighting",
            bytemuck::bytes_of(&uniform),
            wgpu::BufferUsages::UNIFORM,
        ),
        lamps: create("Lamps", bytemuck::cast_slice(lamps), storage),
        lists: create("Lamp Lists", bytemuck::cast_slice(&clusters.lists), storage),
    }
}

/// Creates a GPU buffer containing contact shadow parameters.
pub(crate) fn create_contact_shadow_buffer(device: &Device, config: &RenderConfig) -> Buffer {
    let sun = matches!(config.sun_shadows, SunShadows::Cascades(_));
    let contact = match config.contact_shadows {
        ContactShadows::ScreenSpace(settings) if sun => ContactShadowUniform::from(&settings),
        _ => {
            let mut off = ContactShadowUniform::from(&ContactShadowSettings::default());
            off.enabled = 0;
            off
        }
    };

    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Contact Shadow Uniform Buffer"),
        contents: bytemuck::bytes_of(&contact),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Creates a GPU buffer with the data for drawing the sky.
pub(crate) fn create_skybox_buffer(device: &Device, camera: &CameraData, visible: bool) -> Buffer {
    let uniform = SkyboxUniform::new(camera.view, camera.projection, camera.position, visible);
    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Skybox Uniform Buffer"),
        contents: bytemuck::bytes_of(&uniform),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}
