//! The block that every pass of the frame shares: make the node the first time, give it the
//! textures of the frame, and run it.

use std::borrow::Cow;
use std::sync::{Arc, Mutex, OnceLock};

use super::PipelineResources;
use crate::graph::{RenderPassCallback, RenderPassExecutionContext, TextureHandle};
use crate::kept_passes::Slot;
use crate::pass::{resources, Node, NodeContext, NodeError, PassResources};

pub(super) fn node_callback<N, F>(
    pass_name: Cow<'static, str>,
    frame_resources: Arc<Mutex<PassResources>>,
    handles: PipelineResources,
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

/// Gives the pass the views of the textures of this frame, under the names the passes use.
fn update_pass_resources(
    pass_resources: &mut PassResources,
    ctx: &RenderPassExecutionContext<'_>,
    handles: &PipelineResources,
    pass_name: &str,
) {
    let ldr_view = handles.ldr_output.and_then(|handle| view_of(ctx, handle));
    if let Some(view) = ldr_view.as_ref() {
        pass_resources.add_texture(resources::LDR_OUTPUT, Arc::clone(view));
    }

    if let Some(output) = view_of(ctx, handles.output) {
        // The tone mapping draws into the picture that anti-aliasing reads, if there is one.
        let surface = match ldr_view {
            Some(ldr) if pass_name == "tonemap" => ldr,
            _ => output,
        };
        pass_resources.set_surface_view(surface);
    } else {
        log::warn!("Render graph pass '{}' missing output view", pass_name);
    }

    if let Some(view) = view_of(ctx, handles.hdr) {
        pass_resources.set_hdr_view(Arc::clone(&view));
        pass_resources.add_texture(resources::HDR_COLOR, view);
    } else {
        log::warn!("Render graph pass '{}' missing HDR view", pass_name);
    }

    if let Some(view) = view_of(ctx, handles.depth) {
        pass_resources.set_depth_view(Arc::clone(&view));
        pass_resources.add_texture(resources::DEPTH, view);
    } else {
        log::warn!("Render graph pass '{}' missing depth view", pass_name);
    }

    let optional = [
        (resources::HIZ_PYRAMID, handles.hiz_pyramid),
        (resources::MOTION_VECTORS, handles.motion_vectors),
        (resources::NORMALS, handles.normals),
        (resources::ROUGHNESS, handles.roughness),
    ];
    for (name, handle) in optional {
        if let Some(view) = handle.and_then(|handle| view_of(ctx, handle)) {
            pass_resources.add_texture(name, view);
        }
    }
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
                vec![resources::DEPTH, resources::CAMERA]
            }
        }

        let resources = PassResources::default();
        let error = validate_pass_inputs("test", &TestNode, &resources)
            .expect_err("expected missing resource error");

        assert!(matches!(error, NodeError::MissingResource(_)));
    }
}
