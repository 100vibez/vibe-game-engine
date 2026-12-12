//! What the tests of the pictures (`tests/render_features/text_on_screen.rs`) cannot see of the
//! texts of a scene. Without a GPU the tests that draw are skipped, unless
//! `VIBE_REQUIRE_GPU` is set.

use std::sync::Arc;

use vibe_assets::{Assets, Handle};
use vibe_core::ecs::World;
use vibe_renderer::{RenderContext, ScreenPlace, TextLook};
use vibe_text::BUILTIN_FONT;

use super::*;
use crate::render::capture::read_texture;
use crate::render::extraction::collect_texts;
use crate::render::test_gpu::headless;
use crate::render::DisplayScale;

const SIZE: u32 = 128;

/// What draws the texts of a world on targets of one format.
struct Target {
    context: RenderContext,
    format: wgpu::TextureFormat,
    text: FrameText,
    world: World,
}

impl Target {
    fn new(format: wgpu::TextureFormat) -> Option<Self> {
        let context = headless(SIZE, SIZE)?;
        let text = FrameText::new(&context.device, format);
        let mut world = World::new();
        world.insert_resource(Assets::<FontFile>::default());
        Some(Self {
            context,
            format,
            text,
            world,
        })
    }

    /// Draws the texts of the world over black, which is what a new texture has.
    fn draw(&mut self) -> image::RgbaImage {
        let (device, queue) = (&self.context.device, &self.context.queue);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Screen Text Test Target"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let texts = collect_texts(&mut self.world);
        let stores = Stores::of(&self.world);
        let target = (&view, [SIZE, SIZE]);
        self.text
            .draw_scene((device, queue), target, &texts, stores);
        read_texture(device, queue, &texture).expect("read back")
    }

    fn layouts(&self) -> u64 {
        self.text.scene_layouts.layouts()
    }
}

fn target() -> Option<Target> {
    Target::new(wgpu::TextureFormat::Bgra8UnormSrgb)
}

fn is_seen(picture: &image::RgbaImage) -> bool {
    picture.pixels().any(|pixel| pixel.0[..3] != [0, 0, 0])
}

#[test]
fn req_text_004_a_text_of_a_scene_is_laid_out_only_when_it_changes() {
    let Some(mut target) = target() else { return };
    let first = target.world.spawn(TextOnScreen::new("one"));
    target.world.spawn(TextOnScreen::new("two"));
    target.draw();
    target.draw();
    assert_eq!(target.layouts(), 2);

    let mut text = target.world.get_mut::<TextOnScreen>(first).expect("a text");
    text.offset = [10.0, 10.0];
    text.look.color = [1.0, 0.0, 0.0, 1.0];
    target.draw();
    assert_eq!(
        target.layouts(),
        2,
        "the place and the colour are no layout"
    );

    let mut text = target.world.get_mut::<TextOnScreen>(first).expect("a text");
    text.text = "three".to_string();
    target.draw();
    assert_eq!(target.layouts(), 3);
}

#[test]
fn req_text_005_a_text_waits_for_its_font() {
    let Some(mut target) = target() else { return };
    let look = TextLook::default().with_font("label.ttf");
    target
        .world
        .spawn(TextOnScreen::new("text").with_look(look));
    assert!(!is_seen(&target.draw()), "the font is not loaded");

    let font = collect_texts(&mut target.world).fonts().next();
    let font = font.expect("the text names a font");
    let file = FontFile::new(BUILTIN_FONT.to_vec()).expect("a font");
    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font, file);
    assert!(is_seen(&target.draw()));
    assert_eq!(target.text.loaded.len(), 1);

    // The font is removed, as it is some time after its last use.
    let failed = vibe_assets::LoadState::Failed("gone".to_string());
    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    fonts.set_load_state(&Handle::new(font), failed);
    assert!(is_seen(&target.draw()), "in the built-in font");
}

#[test]
fn req_text_005_3_a_world_without_a_scale_has_a_scale_of_one() {
    let mut world = World::new();
    assert_eq!(collect_texts(&mut world).scale, 1.0);
    DisplayScale(2.0).put_into(&mut world);
    assert_eq!(collect_texts(&mut world).scale, 2.0);
}

#[test]
fn req_text_005_5_the_colour_is_the_same_on_a_target_that_does_not_encode() {
    let look = TextLook::new(100.0).with_color([0.2, 0.5, 0.05, 1.0]);
    let text = TextOnScreen::new("H")
        .with_look(look.with_outline(4.0, [0.0, 0.2, 0.0, 1.0]))
        .at(ScreenPlace::Center, [0.0; 2]);
    let draw = |format| {
        let mut target = Target::new(format)?;
        target.world.spawn(text.clone());
        Some(target.draw())
    };
    let Some(encoded) = draw(wgpu::TextureFormat::Bgra8UnormSrgb) else {
        return;
    };
    let plain = draw(wgpu::TextureFormat::Bgra8Unorm).expect("there is a GPU");
    for color in [[124_u8, 188, 63, 255], [0, 124, 0, 255]] {
        // GPUs round differently, so a channel can be off by one.
        let same = |pixel: &&image::Rgba<u8>| {
            let mut channels = pixel.0.iter().zip(color);
            channels.all(|(a, b)| a.abs_diff(b) <= 1)
        };
        let count = |picture: &image::RgbaImage| picture.pixels().filter(same).count();
        let (encoded, plain) = (count(&encoded), count(&plain));
        assert!(encoded > 100, "{color:?}: {encoded}");
        assert!(encoded.abs_diff(plain) < encoded / 20, "{encoded} {plain}");
    }
}

#[test]
fn req_text_005_a_size_that_cannot_be_drawn_is_left_out() {
    let mut fonts = Fonts::new();
    for size in [0.0, -5.0, f32::NAN, f32::INFINITY] {
        let text = TextOnScreen::new("text").with_look(TextLook::new(size));
        assert!(
            describe(&text.text, &text.look, None, 1.0).is_none(),
            "{size}"
        );
    }
    let huge = TextOnScreen::new("text").with_look(TextLook::new(1e9).with_width(-1.0));
    let huge = describe(&huge.text, &huge.look, None, 1.0).expect("a size that is made smaller");
    assert!(fonts.layout(&huge).size().1.is_finite());
}

#[test]
fn texts_are_the_same_when_their_components_are() {
    let text = |order| ExtractedText {
        text: Arc::new(TextOnScreen::new("a").with_order(order)),
        font: None,
    };
    assert_eq!(text(1), text(1));
    assert_ne!(text(1), text(2));
}
