//! The picture of a scene that stays while the next scene is prepared behind it (ADR-0166,
//! amendment of 2026-12-22).
//!
//! The last frames of the scene before are drawn into a texture and copied from there. While the
//! next scene is prepared it is drawn as always, so that its copies are made and its light is
//! measured, and the kept picture covers it before the menus are drawn and the frame is shown.

use std::sync::{Arc, OnceLock};

use vibe_core::ecs::World;
use vibe_renderer::graph::GraphExecuteError;
use vibe_renderer::work::CountedDevice;
use vibe_renderer::{BlitPipeline, RenderContext, Unmade};

use super::super::extraction::ExtractedSceneData;
use super::RenderState;
use crate::asset_loading::Stores;
use crate::open_worlds::{HeldScene, Missing, PictureWanted};

/// What the player sees of the scene that a frame draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PictureUse {
    /// The scene.
    #[default]
    Shown,
    /// The scene, and its picture is kept for the frames after this one.
    Kept,
    /// The kept picture in its place.
    Covered,
}

impl PictureUse {
    /// What the next frame of `world` is for. The wish for a picture is taken.
    pub fn next(world: &mut World) -> Self {
        let wanted = world.remove_resource::<PictureWanted>().is_some();
        if world.contains_resource::<HeldScene>() {
            // A second change while one is held: the player still sees the first picture.
            Self::Covered
        } else if wanted {
            Self::Kept
        } else {
            Self::Shown
        }
    }
}

/// The kept picture. Its texture takes memory only during a change.
#[derive(Default)]
pub(super) struct KeptPicture {
    usage: PictureUse,
    picture: Option<wgpu::TextureView>,
    /// The size of the picture.
    size: (u32, u32),
    /// Copies the picture onto the window. Made once: the format of the window stays.
    copying: Arc<OnceLock<BlitPipeline>>,
}

impl KeptPicture {
    /// Whether the player sees another picture than the scene that is drawn.
    pub fn covers(&self) -> bool {
        self.usage == PictureUse::Covered
    }

    /// The pipeline of the copy, if it is not made yet. A thread makes it with the shaders of
    /// the first scene, so that the first change does not wait for it.
    pub fn unmade(&self, format: wgpu::TextureFormat) -> Option<Unmade> {
        if self.copying.get().is_some() {
            return None;
        }
        let copying = Arc::clone(&self.copying);
        Some(Unmade::new("kept picture", move |gpu| {
            copying.get_or_init(|| BlitPipeline::for_copies(gpu.device, format));
        }))
    }

    /// Copies the picture onto `output`, at the size that it has. Without one the output is
    /// black: the window took no picture since the last unit of the change was put.
    fn show(&self, context: &RenderContext, output: &wgpu::TextureView) {
        let (device, queue) = (&context.device, &context.queue);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Kept Picture"),
        });
        if let Some(picture) = &self.picture {
            let format = context.surface_format();
            let make = || BlitPipeline::for_copies(device, format);
            let copying = self.copying.get_or_init(make);
            copying.draw_over((device, queue), &mut encoder, picture, output);
        } else {
            clear(&mut encoder, output);
        }
        queue.submit([encoder.finish()]);
    }
}

impl RenderState {
    /// Says what the next frame is for.
    pub(crate) fn use_picture(&mut self, usage: PictureUse) {
        self.kept_picture.usage = usage;
        self.features.draw_unseen(usage == PictureUse::Covered);
        if usage == PictureUse::Shown {
            self.kept_picture.picture = None;
        }
    }

    /// The texture of the kept picture.
    #[cfg(test)]
    pub(super) fn kept_texture(&self) -> Option<wgpu::TextureView> {
        self.kept_picture.picture.clone()
    }

    /// Draws a frame of the game.
    pub(crate) fn render_graph_frame(
        &mut self,
        output_view: &wgpu::TextureView,
        scene_data: &ExtractedSceneData,
        stores: Stores<'_>,
        delta_time: f32,
    ) -> Result<(), GraphExecuteError> {
        self.run_graph(output_view, (scene_data, stores), delta_time, false)
            .map(|_| ())
    }

    /// What the passes of a frame draw into: `output`, or the picture that is kept.
    pub(super) fn scene_target(&mut self, output: &wgpu::TextureView) -> wgpu::TextureView {
        if self.kept_picture.usage != PictureUse::Kept {
            return output.clone();
        }
        let (width, height) = self.dimensions();
        if let Some(view) = &self.kept_picture.picture {
            if self.kept_picture.size == (width, height) {
                return view.clone();
            }
        }
        self.kept_picture.size = (width, height);
        let (device, format) = (&self.context.device, self.context.surface_format());
        let picture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Kept Picture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = picture.create_view(&wgpu::TextureViewDescriptor::default());
        self.kept_picture.picture = Some(view.clone());
        view
    }

    /// Puts the kept picture onto the output, unless the passes drew there what is shown.
    pub(super) fn show_kept_picture(&self, output: &wgpu::TextureView) {
        if self.kept_picture.usage != PictureUse::Shown {
            self.kept_picture.show(&self.context, output);
        }
    }

    /// What the scene of the last frame still needs before it looks as it will.
    pub(crate) fn missing(&self, world: &World) -> Missing {
        Missing {
            copies: self.missing_copies(world),
            shaders: self.making.lacks().to_vec(),
            rounds: self.features.probe_rounds(),
        }
    }
}

fn clear(encoder: &mut wgpu::CommandEncoder, output: &wgpu::TextureView) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("No Kept Picture"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: output,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
}

#[cfg(test)]
mod tests;
