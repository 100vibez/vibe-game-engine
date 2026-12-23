//! REQ-RND-092. An unsubmitted writer must never own the next frame's depth.
use super::*;
use crate::graph::GraphSubmission;
use crate::objects::ObjectTable;
use crate::pass::{test_context, KeptBindGroups};
use crate::work::{LampMapRedraw as Why, WorkCounter};
use std::sync::RwLock;
use vibe_core::ecs::World;

#[test]
fn req_rnd_092_unsubmitted_world_and_missed_changes_redraw() {
    let Some(context) = test_context() else {
        return;
    };
    let (device, queue) = (context.device, context.queue);
    let pass = LocalShadowPass::new(&device, &queue, 32);
    let objects = Arc::new(RwLock::new(ObjectTable::new(&device)));
    let mut resources = one_layer(&objects);
    let mut groups = KeptBindGroups::new(&device);
    let counts = WorkCounter::new();
    let mut late: Option<(wgpu::CommandBuffer, Arc<TextureView>)> = None;
    let frames = [
        (1, false, Some(Why::NewLayer)),
        (1, true, Some(Why::Unconfirmed)),
        (1, true, None),
        (2, true, Some(Why::Scene)),
        (2, true, Some(Why::FrameGap)),
    ];
    for (frame, (world, submit, why)) in frames.into_iter().enumerate() {
        advance(&objects, &queue, frame == 4);
        resources.shadow_world = world;
        let token = Arc::new(GraphSubmission::default());
        resources.shadow_submission = Some(token.clone());
        let guard = counts.frame();
        let recording = record(&pass, &device, &queue, &mut groups, &resources, frame);
        drop(guard);
        assert_reason(&counts, why, frame);
        let view = resources
            .outputs
            .borrow()
            .lamp_shadow_maps
            .clone()
            .expect("depth");
        if submit {
            token.finish(queue.submit([recording]).is_some());
            if let Some((delayed, previous)) = late.take() {
                submit_late(&queue, delayed, &previous, &view);
            }
        } else {
            late = Some((recording, view));
        }
    }
}

fn record(
    pass: &LocalShadowPass,
    device: &Device,
    queue: &wgpu::Queue,
    groups: &mut KeptBindGroups,
    resources: &PassResources,
    frame: usize,
) -> wgpu::CommandBuffer {
    let mut encoder = device.create_command_encoder(&Default::default());
    pass.run(
        &mut NodeContext {
            device,
            queue,
            encoder: &mut encoder,
            bind_groups: groups,
            frame_index: frame as u64,
            delta_time: 0.,
            surface_format: wgpu::TextureFormat::Rgba8Unorm,
        },
        resources,
    )
    .expect("record maps");
    encoder.finish()
}

fn one_layer(objects: &Arc<RwLock<ObjectTable>>) -> PassResources {
    let owner = World::new().spawn_empty();
    PassResources {
        local_shadow_matrices: vec![glam::Mat4::IDENTITY],
        objects: Some(objects.clone()),
        shadow_owners: vec![Some((owner, true, 0))],
        ..Default::default()
    }
}

fn assert_reason(counts: &WorkCounter, reason: Option<Why>, frame: usize) {
    let mut expected = [0; 8];
    if let Some(reason) = reason {
        expected[reason as usize] = 1;
    }
    assert_eq!(counts.last_frame().lamp_maps, expected, "frame {frame}");
}

fn submit_late(
    queue: &wgpu::Queue,
    delayed: wgpu::CommandBuffer,
    old: &TextureView,
    current: &TextureView,
) {
    assert_ne!(
        old.texture(),
        current.texture(),
        "a delayed writer must target a different array"
    );
    queue.submit([delayed]);
}

fn advance(objects: &RwLock<ObjectTable>, queue: &wgpu::Queue, skip: bool) {
    let mut table = objects.write().expect("table");
    table.move_objects(queue, std::iter::empty());
    if skip {
        table.move_objects(queue, std::iter::empty());
    }
}
