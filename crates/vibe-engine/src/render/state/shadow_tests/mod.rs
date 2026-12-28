//! Sized-lamp visibility through the regular raster graph, not a separate ray renderer.

use std::time::Duration;

use glam::Vec3;
use vibe_core::ecs::{Entity, World};
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::rays::{RayError, RayPreference, RayShadowDenoiser};
use vibe_renderer::work::CountedDevice;
use vibe_renderer::{Camera, Material, Mesh, PointLight, RenderConfig, RenderContext, RenderError};

use super::RenderState;
use crate::asset_loading::Stores;
use crate::render::extraction::extract_scene_data;
use crate::render::{test_gpu, TextureSettings};

fn context(size: (u32, u32), preference: Option<RayPreference>) -> Option<RenderContext> {
    test_gpu::keep_driver_loaded();
    let require_hardware = std::env::var_os("VIBE_REQUIRE_RAY_HARDWARE").is_some();
    let require_gpu = std::env::var_os("VIBE_REQUIRE_GPU").is_some() || require_hardware;
    match pollster::block_on(RenderContext::new_headless_with_rays(
        size.0, size.1, preference,
    )) {
        Ok(context) => Some(context),
        Err(RenderError::Ray(RayError::UnsupportedHardware(reason))) if !require_hardware => {
            eprintln!("REQ-RND-027 lamp shadows not run: {reason}");
            None
        }
        Err(RenderError::Ray(RayError::NoAdapter(reason))) if !require_gpu => {
            eprintln!("REQ-RND-027 lamp shadows not run: {reason}");
            None
        }
        Err(RenderError::RequestAdapterError(wgpu::RequestAdapterError::NotFound { .. }))
            if !require_gpu =>
        {
            None
        }
        Err(error) => panic!("sized lamp device: {error}"),
    }
}

struct Harness {
    state: RenderState,
    world: World,
    view: wgpu::TextureView,
    size: (u32, u32),
}

impl Harness {
    fn new(
        size: (u32, u32),
        preference: RayPreference,
        denoiser: RayShadowDenoiser,
    ) -> Option<Self> {
        let context = context(size, Some(preference))?;
        let config = RenderConfig {
            ray_shadows: Some(preference),
            ray_shadow_denoiser: denoiser,
            ..Default::default()
        };
        Some(Self::with_context(size, context, config))
    }

    fn with_context(size: (u32, u32), context: RenderContext, config: RenderConfig) -> Self {
        let target = context.device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Sized lamp test output"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: context.surface_format(),
            usage: context.surface_config.usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let settings = TextureSettings {
            folder: None,
            ..Default::default()
        };
        let mut state =
            RenderState::from_context(context, config, &settings).expect("shadow state");
        state.wait_for_copies();
        Self {
            state,
            world: World::new(),
            view,
            size,
        }
    }

    fn draw(&mut self) {
        compute_global_transforms(&mut self.world);
        let data = extract_scene_data(&mut self.world, self.size);
        self.state
            .render_graph_frame(&self.view, &data, Stores::of(&self.world), 1.0 / 60.0)
            .expect("shadow frame");
        self.state.next_frame();
    }

    fn hdr(&self) -> image::Rgba32FImage {
        crate::render::capture::read_hdr_texture(
            &self.state.context.device,
            &self.state.context.queue,
            &self.state.hdr_target.texture,
        )
        .expect("lit frame")
    }

    fn visibility(&self) -> Option<Vec<f32>> {
        let frame = self
            .state
            .graph_pipeline
            .frame_resources
            .lock()
            .expect("graph frame");
        let outputs = frame.outputs.borrow();
        let visibility = outputs.ray_shadows.as_ref()?;
        let words = read_buffer(&self.state, visibility);
        assert_eq!(
            &words[1..3],
            &[self.size.0, self.size.1],
            "active ray visibility"
        );
        Some(
            words[4..]
                .iter()
                .map(|&word| f32::from_bits(word))
                .collect(),
        )
    }

    fn cube(&mut self, position: Vec3, scale: Vec3) -> Entity {
        self.world.spawn((
            Transform::from_position(position).with_scale(scale),
            Mesh::cube(),
            Material::default(),
        ))
    }

    fn light(&mut self, position: Vec3, radius: f32) -> Entity {
        self.world.spawn((
            Transform::from_position(position),
            PointLight::new(Vec3::ONE, 80.0)
                .with_intensity(80.0)
                .with_radius(radius)
                .with_shadows(true),
        ))
    }

    fn warm(&mut self) {
        // Start geometry uploads without accumulating a frame of shadow history.
        compute_global_transforms(&mut self.world);
        let data = extract_scene_data(&mut self.world, self.size);
        self.state
            .prepare_resources(&data, Stores::of(&self.world), 1.0 / 60.0);
        if self.state.rays.pending() {
            self.state
                .context
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("test scene BLASes completed");
        }
        for _ in 0..8 {
            self.draw();
            assert!(
                !self.state.rays.pending(),
                "history needs the complete scene"
            );
        }
    }
}

fn read_buffer(state: &RenderState, source: &wgpu::Buffer) -> Vec<u32> {
    let (device, queue) = (&state.context.device, &state.context.queue);
    let read = device.make_buffer(&wgpu::BufferDescriptor {
        label: Some("Read ray visibility"),
        size: source.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(source, 0, &read, 0, source.size());
    let submission = queue
        .submit([encoder.finish()])
        .expect("readback submitted");
    let slice = read.slice(..);
    let (send, receive) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = send.send(result);
    });
    let timeout = Duration::from_secs(10);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(timeout),
        })
        .expect("readback done");
    receive
        .recv_timeout(timeout)
        .expect("readback mapped")
        .expect("readable buffer");
    let view = slice.get_mapped_range().expect("visibility view");
    let words = bytemuck::cast_slice::<u8, u32>(&view).to_vec();
    drop(view);
    read.unmap();
    words
}

fn stage(h: &mut Harness) -> Entity {
    h.world
        .spawn((Transform::default(), Camera::orthographic(6.0, 0.1, 100.0)));
    h.cube(Vec3::new(0.0, 0.0, -6.1), Vec3::new(12.0, 12.0, 0.2));
    h.cube(Vec3::new(0.0, 0.0, -2.5), Vec3::new(0.8, 2.0, 0.1));
    h.light(Vec3::new(1.5, 0.0, -1.0), 0.05)
}

#[test]
fn req_rnd_027_sized_lamp_visibility_follows_the_frame() {
    let Some(mut h) = Harness::new(
        (128, 128),
        RayPreference::Hardware,
        RayShadowDenoiser::default(),
    ) else {
        return;
    };
    let lamp = stage(&mut h);
    h.warm();
    let left = 64 * 128 + 16;
    let right = 64 * 128 + 112;
    let vis = h.visibility().expect("ray visibility delivered");
    assert!(
        vis[left] < 0.1 && vis[right] > 0.9,
        "left shadow: {}, {}",
        vis[left],
        vis[right]
    );
    h.world
        .get_mut::<Transform>(lamp)
        .expect("moving lamp")
        .position
        .x = -1.5;
    h.world
        .get_mut::<PointLight>(lamp)
        .expect("opening lamp")
        .radius = 0.03;
    h.draw();
    let vis = h.visibility().expect("new ray visibility");
    assert!(
        vis[left] > 0.9 && vis[right] < 0.1,
        "right shadow: {}, {}",
        vis[left],
        vis[right]
    );
}

#[test]
fn req_rnd_027_sized_lamp_software_uses_ordinary_maps() {
    let Some(mut h) = Harness::new(
        (64, 64),
        RayPreference::Software,
        RayShadowDenoiser::Adaptive,
    ) else {
        return;
    };
    stage(&mut h);
    h.draw();
    let frame = h
        .state
        .graph_pipeline
        .frame_resources
        .lock()
        .expect("graph frame");
    assert!(frame.outputs.borrow().lamp_shadow_maps.is_some());
    assert!(frame.outputs.borrow().ray_shadows.is_none());
}

mod bias;

mod lid;

mod area;
mod compare;

mod timing;

mod churn;
mod cup;

#[test]
fn req_rnd_027_sized_lamp_off_by_default_changes_no_picture() {
    let size = (96, 96);
    let Some(context) = context(size, None) else {
        return;
    };
    let config = RenderConfig {
        lamp_shadows: vibe_renderer::LampShadows::of(vibe_renderer::QualityTier::High),
        ..Default::default()
    };
    assert!(config.ray_shadows.is_none());
    let mut h = Harness::with_context(size, context, config);
    let lamp = stage(&mut h);
    h.world
        .get_mut::<PointLight>(lamp)
        .expect("ordinary lamp")
        .radius = 0.0;
    h.warm();
    let version = h
        .state
        .graph_pipeline
        .frame_resources
        .lock()
        .expect("graph frame")
        .scene_light
        .version;
    let before = h.hdr();
    h.world
        .get_mut::<PointLight>(lamp)
        .expect("sized lamp")
        .radius = 0.05;
    h.warm();
    let after = h.hdr();
    assert_eq!(before.as_raw(), after.as_raw());
    assert!(h.state.context.ray_device().is_none());
    let frame = h
        .state
        .graph_pipeline
        .frame_resources
        .lock()
        .expect("graph frame");
    assert_eq!(frame.scene_light.version, version);
    assert!(frame.ray_snapshot.is_none());
    assert!(frame.outputs.borrow().ray_shadows.is_none());
}

#[test]
fn req_rnd_027_sized_lamp_recovers_a_previously_nonfinite_occluder() {
    let Some(mut h) = Harness::new(
        (96, 96),
        RayPreference::Hardware,
        RayShadowDenoiser::default(),
    ) else {
        return;
    };
    h.world.spawn((
        Transform::from_xyz(0.0, 0.0, -2.2),
        Camera::orthographic(3.0, 0.01, 100.0),
    ));
    h.cube(Vec3::new(0.0, 0.0, -6.05), Vec3::new(6.0, 6.0, 0.1));
    h.light(Vec3::ZERO, 0.05);
    let object = h.cube(Vec3::new(f32::NAN, 0.0, -2.0), Vec3::new(1.0, 1.0, 0.1));
    h.warm();
    let center = 48 * 96 + 48;
    assert!(h.visibility().expect("masked object visibility")[center] > 0.99);
    h.world
        .get_mut::<Transform>(object)
        .expect("object recovered")
        .position
        .x = 0.0;
    h.draw();
    let recovered = h.visibility().expect("recovered object visibility");
    assert!(recovered.iter().all(|value| value.is_finite()));
    assert!(recovered[center] < 0.01);
}

mod exclusion;
