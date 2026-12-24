//! The feature that shows the scene through the lens of the camera.

use wgpu::TextureUsages;

use super::frame::{FrameBuilder, KeptPass, Version};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::{RenderPassBuilder, TextureDesc};
use crate::pass::{LensPass, LensTextures, HDR_FORMAT, LENS_TILE};

/// The lens, after everything that is drawn in the world and before the smoothing. It is in the
/// frame while the camera has one ([`SceneLook`](super::SceneLook)).
pub(super) struct Lens {
    settings: (),
    passes: KeptPass<LensPass>,
}

version!(Lens, ());

impl RenderFeature for Lens {
    fn name(&self) -> &'static str {
        "lens"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let textures = textures(frame);
        let pass = RenderPassBuilder::new("lens")
            .read_many([targets.hdr, targets.depth])
            .write_many(textures.all());
        let (plan, settings) = (frame.plan(), self.settings);
        let node = self.passes.node(plan, &settings);
        frame.add_pass(
            pass,
            targets,
            node,
            move |gpu| LensPass::new(gpu.device, plan.width, plan.height),
            move |pass, ctx, resources| {
                pass.draw(ctx, resources, &textures)?;
                resources.outputs.borrow_mut().lens = resources.texture(textures.picture).ok();
                Ok(())
            },
        );
        // What comes next works on the new picture, so nothing is copied back.
        targets.replace_picture(textures.picture);
        targets.after_lens = true;
    }
}

fn textures(frame: &mut FrameBuilder) -> LensTextures {
    let plan = frame.plan();
    let used = TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING;
    let smaller = |side: u32, usage| {
        let (width, height) = (plan.width.div_ceil(side), plan.height.div_ceil(side));
        TextureDesc::new_2d(width, height, HDR_FORMAT).with_usage(used | usage)
    };
    // Passes after the lens draw into its picture as they do into the one that it replaces.
    let picture = frame.picture_desc();
    let usage = picture.usage | used;
    let picture = picture.with_usage(usage);
    let mut pair = |names: [&'static str; 2], side, usage| {
        names.map(|name| frame.create_texture(name, smaller(side, usage)))
    };
    LensTextures {
        tiles: pair(
            ["lens_measured", "lens_tiles"],
            LENS_TILE,
            TextureUsages::empty(),
        ),
        layers: pair(["lens_far", "lens_near"], 2, TextureUsages::empty()),
        gathered: pair(
            ["lens_behind", "lens_before"],
            2,
            TextureUsages::RENDER_ATTACHMENT,
        ),
        picture: frame.create_texture("lens_picture", picture),
    }
}
