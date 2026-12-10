//! The block that every pass of the frame shares: make the node the first time, give it the
//! textures of the frame, and run it.

use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use super::FrameTargets;
use crate::graph::{RenderPassCallback, RenderPassExecutionContext, TextureHandle};
use crate::kept_passes::Slot;
use crate::pass::{Node, NodeContext, PassResources, TargetViews};

pub(super) fn node_callback<N, F>(
    pass_name: Cow<'static, str>,
    frame_resources: Arc<Mutex<PassResources>>,
    handles: FrameTargets,
    node: Slot<N>,
    init: F,
) -> RenderPassCallback
where
    N: Node + 'static,
    F: for<'a> Fn(&RenderPassExecutionContext<'a>) -> N + Send + Sync + 'static,
{
    Box::new(move |ctx| {
        let pass_name: &str = &pass_name;
        let mut resources = frame_resources
            .lock()
            .expect("graph frame resources lock poisoned");
        update_pass_resources(&mut resources, ctx, &handles, pass_name);

        let mut node_guard = node.lock().expect("graph pass lock poisoned");
        let node_ref = node_guard.get_or_insert_with(|| init(ctx));

        let mut node_ctx = NodeContext {
            device: ctx.device,
            queue: ctx.queue,
            encoder: ctx.encoder,
            frame_index: resources.frame_index,
            delta_time: resources.delta_time,
            surface_format: resources.surface_format,
        };

        node_ref.on_settings_changed(&resources.settings);

        if let Err(err) = node_ref.run(&mut node_ctx, &resources) {
            log::warn!("Render graph pass '{}' failed: {}", pass_name, err);
        }
    })
}

fn view_of(
    ctx: &RenderPassExecutionContext<'_>,
    handle: TextureHandle,
) -> Option<Arc<wgpu::TextureView>> {
    ctx.get_texture_resource(handle)
        .map(|resource| Arc::clone(&resource.view))
}

/// Gives the pass the views of the textures of this frame.
fn update_pass_resources(
    pass_resources: &mut PassResources,
    ctx: &RenderPassExecutionContext<'_>,
    handles: &FrameTargets,
    pass_name: &str,
) {
    let view = |handle: Option<TextureHandle>| handle.and_then(|handle| view_of(ctx, handle));
    let required = |handle: TextureHandle, what: &str| {
        let view = view_of(ctx, handle);
        if view.is_none() {
            log::warn!("Render graph pass '{pass_name}' missing {what} view");
        }
        view
    };
    let ldr_output = view(handles.ldr_output);
    let output = required(handles.output, "output");
    // The tone mapping draws into the picture that anti-aliasing reads, if there is one.
    let surface = match &ldr_output {
        Some(ldr) if output.is_some() && pass_name == "tonemap" => Some(Arc::clone(ldr)),
        _ => output,
    };
    pass_resources.targets = TargetViews {
        surface,
        hdr: required(handles.hdr, "HDR"),
        depth: required(handles.depth, "depth"),
        hiz_pyramid: view(handles.hiz_pyramid),
        motion_vectors: view(handles.motion_vectors),
        ldr_output,
        normals: view(handles.normals),
        roughness: view(handles.roughness),
    };
}
