//! The block that every pass of the frame shares: make the node the first time, give it the
//! textures of the frame, and run it.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use wgpu::{CommandEncoder, Device, Queue};

use super::frame::KeptNode;
use super::making::PassGpu;
use super::FrameTargets;
use crate::graph::{ComputePassCallback, RenderPassCallback, TextureHandle, TextureResource};
use crate::pass::{KeptBindGroups, NodeContext, NodeError, PassResources, TargetViews};
use crate::shader_files;

/// The textures that a pass declares, as read or written, with their names.
pub(crate) type Declared = HashMap<TextureHandle, String>;

/// What a pass runs with, in every frame.
pub(super) struct PassParts<N, R> {
    pub name: Cow<'static, str>,
    pub shared: Arc<Mutex<PassResources>>,
    /// The handles of the frame that the pass was added to.
    pub handles: FrameTargets,
    pub declared: Arc<Declared>,
    pub node: KeptNode<N>,
    /// What the node asks for with `NodeContext::bind_groups`. They are made in the first run,
    /// and go when the frame is put together again.
    pub bind_groups: Mutex<Option<KeptBindGroups>>,
    pub run: R,
}

/// The device, the encoder and the textures of the graph while a pass runs.
struct Running<'a> {
    device: &'a Device,
    queue: &'a Queue,
    encoder: &'a mut CommandEncoder,
    textures: &'a HashMap<TextureHandle, TextureResource>,
}

impl<N, R> PassParts<N, R>
where
    R: Fn(&N, &mut NodeContext<'_>, &PassResources) -> Result<(), NodeError>,
{
    /// Makes the node, if this is the first time the pass runs, or again when a shader file
    /// that it read changed in a program that reads them from the sources (REQ-RND-074).
    fn make(&self, device: &Device, init: impl Fn() -> N)
    where
        N: Send + 'static,
    {
        let mut node = self.node.lock().expect("graph pass lock poisoned");
        if node.is_none() {
            *node = Some(shader_files::made_node(
                device, &self.name, &self.node, init,
            ));
        } else if let Some(made) = shader_files::remade_node(device, &self.name, &self.node, init) {
            *node = Some(made);
        }
    }

    fn execute(&self, running: Running<'_>) {
        let name: &str = &self.name;
        let mut resources = self
            .shared
            .lock()
            .expect("graph frame resources lock poisoned");
        update_pass_resources(&mut resources, &running, self, name);
        let node = self.node.lock().expect("graph pass lock poisoned");
        let Some(node) = node.as_ref() else {
            return;
        };
        let mut bind_groups = self.bind_groups.lock().expect("bind groups lock poisoned");
        let bind_groups = bind_groups.get_or_insert_with(|| KeptBindGroups::new(running.device));
        let mut node_ctx = NodeContext {
            device: running.device,
            queue: running.queue,
            encoder: running.encoder,
            bind_groups,
            frame_index: resources.frame_index,
            delta_time: resources.delta_time,
            surface_format: resources.surface_format,
        };
        if let Err(err) = (self.run)(node, &mut node_ctx, &resources) {
            log::warn!("Render graph pass '{}' failed: {}", name, err);
        }
        node_ctx.bind_groups.end_run();
    }
}

pub(super) fn render_callback<N, F, R>(parts: PassParts<N, R>, init: Arc<F>) -> RenderPassCallback
where
    N: Send + 'static,
    F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
    R: Fn(&N, &mut NodeContext<'_>, &PassResources) -> Result<(), NodeError>
        + Send
        + Sync
        + 'static,
{
    Box::new(move |ctx| {
        let gpu = PassGpu {
            device: ctx.device,
            queue: ctx.queue,
        };
        parts.make(ctx.device, || init(gpu));
        parts.execute(Running {
            device: ctx.device,
            queue: ctx.queue,
            encoder: ctx.encoder,
            textures: ctx.textures,
        });
    })
}

pub(super) fn compute_callback<N, F, R>(parts: PassParts<N, R>, init: Arc<F>) -> ComputePassCallback
where
    N: Send + 'static,
    F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
    R: Fn(&N, &mut NodeContext<'_>, &PassResources) -> Result<(), NodeError>
        + Send
        + Sync
        + 'static,
{
    Box::new(move |ctx| {
        let gpu = PassGpu {
            device: ctx.device,
            queue: ctx.queue,
        };
        parts.make(ctx.device, || init(gpu));
        parts.execute(Running {
            device: ctx.device,
            queue: ctx.queue,
            encoder: ctx.encoder,
            textures: ctx.textures,
        });
    })
}

/// Gives the pass the views of the textures of this frame.
fn update_pass_resources<N, R>(
    pass_resources: &mut PassResources,
    running: &Running<'_>,
    parts: &PassParts<N, R>,
    pass_name: &str,
) {
    let view_of = |handle: TextureHandle| {
        running
            .textures
            .get(&handle)
            .map(|resource| Arc::clone(&resource.view))
    };
    let view = |handle: Option<TextureHandle>| handle.and_then(view_of);
    let required = |handle: TextureHandle, what: &str| {
        let view = view_of(handle);
        if view.is_none() {
            log::warn!("Render graph pass '{pass_name}' missing {what} view");
        }
        view
    };
    let handles = &parts.handles;
    let ldr_output = view(handles.ldr_output);
    let output = required(handles.output, "output");
    // The tone mapping draws into the picture that anti-aliasing reads, if there is one.
    let surface = match &ldr_output {
        Some(ldr) if output.is_some() && pass_name == "tonemap" => Some(Arc::clone(ldr)),
        _ => output,
    };
    let graph = parts
        .declared
        .keys()
        .filter_map(|&handle| Some((handle, running.textures.get(&handle)?.clone())))
        .collect();
    pass_resources.targets = TargetViews {
        surface,
        hdr: required(handles.hdr, "HDR"),
        depth: required(handles.depth, "depth"),
        hiz_pyramid: view(handles.hiz_pyramid),
        motion_vectors: view(handles.motion_vectors),
        ldr_output,
        normals: view(handles.normals),
        roughness: view(handles.roughness),
        handles: Some(handles.clone()),
        declared: Arc::clone(&parts.declared),
        graph,
    };
}
