//! How a pass gets into the frame, and into the list of what may still have to be made.

use super::{FrameBuilder, FrameTargets, KeptNode};
use crate::graph::RenderPassBuilder;
use crate::pass::{NodeContext, NodeError, PassResources};
use crate::pipeline_builder::making::{PassGpu, Unmade};
use crate::pipeline_builder::node::render_callback;

impl FrameBuilder {
    /// Adds a pass, with what its node needs beyond what `init` makes ([`Node::unmade`]).
    pub(super) fn add_render<N, F, R>(
        &mut self,
        pass: RenderPassBuilder,
        targets: &FrameTargets,
        node: KeptNode<N>,
        init: F,
        (run, more): (R, fn(&N, &PassResources) -> Option<Unmade>),
    ) where
        N: Send + 'static,
        F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
        R: Fn(&N, &mut NodeContext<'_>, &PassResources) -> Result<(), NodeError>
            + Send
            + Sync
            + 'static,
    {
        let pass = pass.build();
        let outputs = pass.output_textures();
        let handles = pass.read_textures.iter().chain(&outputs);
        let init = self.makers.add(&pass.name, &node, init, more);
        let parts = self.parts(pass.name.clone(), handles, targets.clone(), node, run);
        self.graph
            .add_render_pass(pass, render_callback(parts, init));
    }
}
