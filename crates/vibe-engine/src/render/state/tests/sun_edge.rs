//! How the reads for the edge of a sun shadow are turned in the frames that are really drawn
//! (REQ-RND-173, criterion 6). Without a GPU these tests are skipped, unless `VIBE_REQUIRE_GPU`
//! is set.

use glam::Vec3;
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Camera, CsmUniform, DirectionalLight, Material, Mesh};

use super::*;
use crate::render::extraction::extract_scene_data;
use crate::render::{test_gpu, TextureSettings};

const SIZE: u32 = 64;

/// What the shaders got of the maps of the sun in each of 36 frames, or `None` without a GPU.
fn of_36_frames(smoothing: Smoothing) -> Option<Vec<CsmUniform>> {
    let context = test_gpu::headless(SIZE, SIZE)?;
    let config = RenderConfig {
        smoothing,
        sun_shadows: SunShadows::Cascades(QualityTier::Medium.csm_config()),
        ..Default::default()
    };
    let output = context.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Sun Edge Test Output"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: context.surface_format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = output.create_view(&Default::default());
    let mut state = RenderState::from_context(context, config, &TextureSettings::default())
        .expect("the renderer starts");
    let mut world = World::new();
    world.spawn((
        Transform::from_xyz(0.0, 1.0, 5.0),
        Camera::perspective(60.0, 0.1, 100.0),
    ));
    world.spawn((Transform::default(), Mesh::cube(), Material::default()));
    let sun = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_shadows(true);
    world.spawn((Transform::default(), sun));
    let mut draw = || {
        compute_global_transforms(&mut world);
        let scene = extract_scene_data(&mut world, state.dimensions());
        state
            .render_graph_frame(&view, &scene, Stores::of(&world), 1.0 / 60.0)
            .expect("the frame is drawn");
        state.next_frame();
        uploaded(&state)
    };
    Some((0..36).map(|_| draw()).collect())
}

/// What the last frame gave to the shaders.
fn uploaded(state: &RenderState) -> CsmUniform {
    let frame = state.graph_pipeline.frame_resources.lock();
    let frame = frame.expect("the resources of the frame");
    let outputs = frame.outputs.borrow();
    let source = outputs.cascades.as_ref().expect("the sun has maps");
    let (device, queue) = (&state.context.device, &state.context.queue);
    let copy = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Sun Edge Test Copy"),
        size: source.size(),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(source, 0, &copy, 0, source.size());
    queue.submit([encoder.finish()]);
    copy.slice(..).map_async(wgpu::MapMode::Read, |result| {
        result.expect("the copy can be read");
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the copy is made");
    let bytes = copy.slice(..).get_mapped_range().expect("the bytes");
    bytemuck::pod_read_unaligned(&bytes)
}

#[test]
fn req_rnd_173_eight_real_frames_turn_the_reads_by_eight_angles() {
    let Some(frames) = of_36_frames(Smoothing::Temporal) else {
        return;
    };
    let taps = QualityTier::Medium.csm_config().edge_taps;
    assert!(frames.iter().all(|frame| frame.cascade_count == 2));
    assert!(frames.iter().all(|frame| frame.edge_taps == taps));
    for (first, eight) in frames.windows(8).enumerate() {
        let mut turns: Vec<_> = eight.iter().map(|frame| frame.edge_turn).collect();
        assert!(turns.iter().all(|turn| (0.0..=1.0).contains(turn)));
        turns.sort_by(f32::total_cmp);
        turns.push(turns[0] + 1.0);
        let gaps = || turns.windows(2).map(|pair| pair[1] - pair[0]);
        let (least, widest) = (gaps().fold(1.0, f32::min), gaps().fold(0.0, f32::max));
        assert!(
            least > 0.01 && widest < 0.25,
            "from frame {first}: gaps of {least} to {widest} of a turn, {turns:?}"
        );
    }
}

#[test]
fn req_rnd_173_without_smoothing_over_time_the_reads_stay_and_are_twice_as_many() {
    let Some(frames) = of_36_frames(Smoothing::None) else {
        return;
    };
    let taps = QualityTier::Medium.csm_config().edge_taps;
    assert!(frames.iter().all(|frame| frame.edge_turn < 0.0));
    assert!(frames.iter().all(|frame| frame.edge_taps == 2 * taps));
}
