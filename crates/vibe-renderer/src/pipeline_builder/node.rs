//! The block that every pass of the frame shares: make the node the first time, give it the
//! textures of the frame, and run it.

use std::borrow::Cow;
use std::sync::{Arc, Mutex, OnceLock};

use super::FrameTargets;
use crate::graph::{RenderPassCallback, RenderPassExecutionContext, TextureHandle};
use crate::kept_passes::Slot;
use crate::pass::{Node, NodeContext, NodeError, PassResources, TargetViews};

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

        if validation_enabled() && node_ref.is_enabled() {
            if let Err(err) = validate_pass_inputs(pass_name, node_ref, &resources) {
                log::error!("{}", err);
                debug_assert!(false, "{err}");
                return;
            }
        }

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

fn validate_pass_inputs(
    pass_name: &str,
    node: &dyn Node,
    resources: &PassResources,
) -> Result<(), NodeError> {
    let missing: Vec<&'static str> = node
        .inputs()
        .into_iter()
        .filter(|name| !resource_present(resources, name))
        .collect();

    if missing.is_empty() {
        return Ok(());
    }

    let missing_list = missing.join(", ");
    Err(NodeError::MissingResource(format!(
        "pass '{pass_name}' missing inputs: {missing_list}"
    )))
}

fn resource_present(resources: &PassResources, name: &str) -> bool {
    resources.get_texture(name).is_some() || resources.get_buffer(name).is_some()
}

fn validation_enabled() -> bool {
    if !cfg!(debug_assertions) {
        return false;
    }

    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("VIBE_VALIDATE_PASSES").is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pass::resources;

    #[test]
    fn validate_pass_inputs_reports_missing() {
        struct TestNode;

        impl Node for TestNode {
            fn name(&self) -> &str {
                "test"
            }

            fn run(
                &self,
                _ctx: &mut NodeContext<'_>,
                _resources: &PassResources,
            ) -> Result<(), NodeError> {
                Ok(())
            }

            fn inputs(&self) -> Vec<&'static str> {
                vec![resources::SHADOW_ATLAS, resources::BLOOM_TEXTURE]
            }
        }

        let resources = PassResources::default();
        let error = validate_pass_inputs("test", &TestNode, &resources)
            .expect_err("expected missing resource error");

        assert!(matches!(error, NodeError::MissingResource(_)));
    }
}
