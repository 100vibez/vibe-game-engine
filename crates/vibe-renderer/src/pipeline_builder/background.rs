//! The feature that stands in for the surface of solid objects when a frame draws none.

use super::frame::{FrameBuilder, KeptPass, Version};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::{DepthAttachmentDesc, RenderPassBuilder};
use crate::pass::NodeContext;
use crate::timing::TimedEncoder;

/// The frame of [`Surface::None`](crate::Surface::None) before anything is drawn: a picture of
/// one colour, and a depth at which nothing is. The features after it find both in
/// [`FrameTargets`], as they do after a surface.
pub(super) struct Background {
    /// The colour, as a picture file stores it.
    settings: [u8; 3],
    passes: KeptPass<()>,
}

version!(Background, [u8; 3]);

impl RenderFeature for Background {
    fn name(&self) -> &'static str {
        "background"
    }

    /// One pass that clears, and draws nothing.
    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let (hdr, depth) = (targets.hdr, targets.depth);
        let [r, g, b] = self.settings.map(stored_to_light);
        let light = wgpu::Color { r, g, b, a: 1.0 };
        let pass = RenderPassBuilder::new("background")
            .add_color_attachment(hdr, Some([r as f32, g as f32, b as f32, 1.0]))
            .set_depth_attachment_desc(DepthAttachmentDesc::clear(depth))
            .write_many([hdr, depth]);
        let node = self.passes.node(frame.plan(), &());
        frame.add_pass(
            pass,
            targets,
            node,
            |_| (),
            move |(), ctx, resources| {
                let (hdr, depth) = (resources.texture(hdr)?, resources.texture(depth)?);
                clear(ctx, (&hdr, light), &depth);
                Ok(())
            },
        );
    }
}

fn clear(
    ctx: &mut NodeContext<'_>,
    (picture, light): (&wgpu::TextureView, wgpu::Color),
    depth: &wgpu::TextureView,
) {
    ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Background"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: picture,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(light),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

/// The light of a value that is stored with the curve of sRGB.
pub(super) fn stored_to_light(stored: u8) -> f64 {
    let value = f64::from(stored) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::passes_of;
    use super::*;
    use crate::{
        Bloom, DebugVisualization, Exposure, FrameFeatures, GameFeature, PipelineBuildError, Point,
        Reads, RenderConfig, Smoothing, Surface, Transparent,
    };

    // REQ-RND-043, criterion 1
    #[test]
    fn req_rnd_043_a_frame_without_a_surface_has_no_pass_of_it() {
        let passes = |config: &RenderConfig| passes_of(config).expect("the frame is put together");
        assert_eq!(passes(&RenderConfig::for_2d()), ["background", "tonemap"]);

        let mut config = RenderConfig::default();
        config.surface = Surface::None;
        assert_eq!(
            passes(&config),
            ["air_volume", "background", "transparent", "tonemap"]
        );
    }

    /// A feature of a game that asks for the normals of solid surfaces.
    struct ReadsNormals;

    impl RenderFeature for ReadsNormals {
        fn name(&self) -> &'static str {
            "outline"
        }

        fn reads(&self) -> Reads {
            Reads {
                normals: true,
                ..Reads::NOTHING
            }
        }

        fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
            frame.need("outline", "normals", targets.normals);
        }
    }

    // REQ-RND-043, criterion 5
    #[test]
    fn req_rnd_043_a_feature_of_the_game_is_told_that_there_are_no_normals() {
        let mut config = RenderConfig::for_2d();
        config.added.push(crate::Added {
            point: Point::BeforeToneMapping,
            feature: GameFeature::new(ReadsNormals),
        });
        let error = passes_of(&config).expect_err("nothing makes the normals");
        assert!(
            matches!(
                error,
                PipelineBuildError::MissingInput {
                    pass: "outline",
                    input: "normals"
                }
            ),
            "{error}"
        );
        config.surface = Surface::Deferred;
        assert!(passes_of(&config).is_ok(), "a surface makes them");
    }

    // REQ-RND-043, criterion 6
    #[test]
    fn req_rnd_043_the_light_of_the_sky_is_read_only_by_what_it_lights() {
        let reads = |change: fn(&mut RenderConfig)| {
            let mut config = RenderConfig::for_2d();
            change(&mut config);
            let mut features = FrameFeatures::default();
            features.update(&config);
            features.reads_sky()
        };
        assert!(!reads(|_| ()));
        assert!(!reads(|c| {
            c.smoothing = Smoothing::Temporal;
            c.exposure = Exposure::Adapting(crate::AutoExposure::default());
            c.bloom = Bloom::Glow(crate::BloomSettings::default());
            c.debug.mode = Some(DebugVisualization::Depth);
        }));
        assert!(reads(|c| c.surface = Surface::Forward));
        assert!(reads(|c| c.surface = Surface::Deferred));
        assert!(reads(|c| c.transparent = Transparent::SortedBlended));
        assert!(reads(|c| c.indirect_light = crate::IndirectLight::Probes));

        let mut features = FrameFeatures::default();
        features.draw_sprites();
        features.update(&RenderConfig::for_2d());
        assert!(!features.reads_sky(), "a sprite is not lit");
        features.draw_world_text();
        features.update(&RenderConfig::for_2d());
        assert!(features.reads_sky(), "a text in the world is lit");
    }

    #[test]
    fn every_stored_value_is_found_again_from_its_light() {
        for stored in 0..=255_u8 {
            let light = stored_to_light(stored);
            let back = if light <= 0.003_130_8 {
                light * 12.92
            } else {
                1.055 * light.powf(1.0 / 2.4) - 0.055
            };
            assert!((back * 255.0 - f64::from(stored)).abs() < 0.01, "{stored}");
        }
    }
}
