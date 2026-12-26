//! Every frame has a token for its recording, which the graph settles, and a frame that the
//! queue refused is an error of the frame (REQ-RND-107). Without a GPU the test is skipped,
//! unless `VIBE_REQUIRE_GPU` is set.

use std::sync::Arc;

use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::graph::GraphSubmission;
use vibe_renderer::{Camera, Material, Mesh, RenderConfig};

use super::*;
use crate::render::extraction::extract_scene_data;
use crate::render::{test_gpu, TextureSettings};

const SIZE: u32 = 64;

/// A world of a camera and a cube, without a lamp, and the texture it is drawn into.
struct Stage {
    state: RenderState,
    world: World,
    output: wgpu::Texture,
}

impl Stage {
    fn new() -> Option<Self> {
        let context = test_gpu::headless(SIZE, SIZE)?;
        let output = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Refused Frame Test Output"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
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
        let settings = TextureSettings::default();
        let state = RenderState::from_context(context, RenderConfig::default(), &settings);
        let mut world = World::new();
        let camera = Camera::orthographic(10.0, 0.1, 100.0);
        world.spawn((Transform::from_xyz(0.0, 0.0, 10.0), camera));
        world.spawn((Transform::default(), Mesh::cube(), Material::default()));
        Some(Self {
            state: state.expect("state"),
            world,
            output,
        })
    }

    /// Draws a frame, and gives what the graph answered and the token of the recording.
    fn draw(&mut self) -> (Result<(), GraphExecuteError>, Arc<GraphSubmission>) {
        compute_global_transforms(&mut self.world);
        let scene = extract_scene_data(&mut self.world, self.state.dimensions());
        let view = self.output.create_view(&Default::default());
        let stores = Stores::of(&self.world);
        let drawn = self
            .state
            .render_graph_frame(&view, &scene, stores, 1.0 / 60.0);
        self.state.next_frame();
        let shared = &self.state.graph_pipeline.frame_resources;
        let frame = shared.lock().expect("graph frame resources lock");
        let token = frame.submission.clone().expect("the frame has a token");
        (drawn, token)
    }
}

// REQ-RND-107, criteria 1 and 4
#[test]
fn req_rnd_107_every_frame_has_a_token_and_a_refused_frame_is_an_error() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    // The token that the passes read is the one that the graph settles.
    let (first, taken) = stage.draw();
    assert!(first.is_ok(), "{first:?}");
    assert!(taken.accepted(), "the queue took the first frame");
    let (second, again) = stage.draw();
    assert!(second.is_ok(), "{second:?}");
    assert!(again.accepted(), "the queue took the second frame");
    assert!(!Arc::ptr_eq(&taken, &again), "a token for each frame");

    stage.state.context.device.destroy();
    let (refused, token) = stage.draw();
    assert!(
        matches!(refused, Err(GraphExecuteError::SubmissionRefused)),
        "{refused:?}"
    );
    assert!(!Arc::ptr_eq(&again, &token), "also a frame that is refused");
    assert!(token.refused() && !token.accepted(), "its token is refused");
}
