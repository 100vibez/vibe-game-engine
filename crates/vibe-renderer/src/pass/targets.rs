//! The textures of the frame that the graph makes, as views for the pass that runs.

use std::collections::HashMap;
use std::sync::Arc;

use wgpu::{Texture, TextureView};

use super::node::{NodeError, PassResources};
use crate::graph::{TextureHandle, TextureResource};
use crate::pipeline_builder::FrameTargets;

/// The views of the textures of the frame that one pass sees.
///
/// The graph fills them before each pass from the handles of `FrameTargets`. A texture that the
/// frame does not have is `None`.
#[derive(Debug, Clone, Default)]
pub struct TargetViews {
    /// Where the pass draws its result: the display, or the picture of the size of the display
    /// for a pass that works at that size.
    pub surface: Option<Arc<TextureView>>,
    /// The light of the scene. At the size of the display for the passes after scaling.
    pub hdr: Option<Arc<TextureView>>,
    /// Depth of the solid surfaces.
    pub depth: Option<Arc<TextureView>>,
    /// The pyramid of depth.
    pub hiz_pyramid: Option<Arc<TextureView>>,
    /// How far each pixel moved since the frame before.
    pub motion_vectors: Option<Arc<TextureView>>,
    /// The tone mapped picture that FXAA reads.
    pub ldr_output: Option<Arc<TextureView>>,
    /// Normals in the space of the view.
    pub normals: Option<Arc<TextureView>>,
    /// Roughness of the material.
    pub roughness: Option<Arc<TextureView>>,
    /// The handles of the frame that the pass was added to. With [`PassResources::texture`]
    /// they give the views of the textures that the fields above leave out.
    pub handles: Option<FrameTargets>,
    /// The textures that the pass declares, as read or written, with their names.
    pub(crate) declared: Arc<HashMap<TextureHandle, String>>,
    /// Those of them that the graph makes.
    pub(crate) graph: HashMap<TextureHandle, TextureResource>,
}

impl PassResources {
    /// The view of a texture of the frame, from its handle: the graph's own for a texture that
    /// the graph makes, and for one that a pass makes and keeps, what that pass gave with
    /// [`Self::give`].
    ///
    /// Only a texture that the pass declares, as read or written, is found. Another is not
    /// ordered before the pass, and its memory may hold another texture by then.
    pub fn texture(&self, handle: TextureHandle) -> Result<Arc<TextureView>, NodeError> {
        let name = self.declared(handle)?;
        if let Some(texture) = self.targets.graph.get(&handle) {
            return Ok(Arc::clone(&texture.view));
        }
        let outputs = self.outputs.borrow();
        let given = outputs.given.get(&handle).map(Arc::clone);
        given.ok_or_else(|| NodeError::MissingResource(format!("{name}: no pass has given it")))
    }

    /// The texture itself, for a texture that the graph makes and the pass declares. A pass
    /// that writes its levels one by one needs it.
    pub fn texture_object(&self, handle: TextureHandle) -> Result<Arc<Texture>, NodeError> {
        let name = self.declared(handle)?;
        let texture = self.targets.graph.get(&handle);
        let texture = texture.and_then(|resource| resource.texture.as_ref());
        texture.map(Arc::clone).ok_or_else(|| {
            NodeError::MissingResource(format!("{name}: the graph does not make it"))
        })
    }

    /// Gives the view of a texture that this pass makes and keeps, and declares as written, to
    /// the passes after it in this frame.
    pub fn give(&self, handle: TextureHandle, view: Arc<TextureView>) -> Result<(), NodeError> {
        self.declared(handle)?;
        self.outputs.borrow_mut().given.insert(handle, view);
        Ok(())
    }

    /// The name of a texture that the pass declares.
    fn declared(&self, handle: TextureHandle) -> Result<&str, NodeError> {
        let name = self.targets.declared.get(&handle).map(String::as_str);
        name.ok_or_else(|| {
            NodeError::MissingResource(format!("{handle:?}, which the pass does not declare"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_finds_only_the_textures_that_it_declares_and_that_were_made() {
        let [declared, other] = [0, 1].map(|index| TextureHandle::new(index, 0));
        let mut resources = PassResources::default();
        resources.targets.declared = Arc::new(HashMap::from([(declared, "occlusion".into())]));

        let error = resources
            .texture(other)
            .expect_err("not declared")
            .to_string();
        assert!(error.contains("does not declare"), "{error}");
        let error = resources
            .texture(declared)
            .expect_err("not made")
            .to_string();
        assert!(error.contains("occlusion: no pass has given it"), "{error}");
        let error = resources.texture_object(declared).expect_err("not made");
        assert!(error.to_string().contains("the graph does not make it"));
    }
}
