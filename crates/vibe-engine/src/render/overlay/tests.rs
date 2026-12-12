//! REQ-TEXT-002: the debug overlay, drawn without a window. Each test returns early when
//! there is no GPU.

use image::RgbaImage;
use vibe_core::ecs::World;
use vibe_renderer::{RenderConfig, RenderContext};

use super::FrameText;
use crate::asset_loading::Stores;
use crate::render::capture::read_texture;
use crate::render::extraction::extract_scene_data;
use crate::render::state::RenderState;
use crate::render::TextureSettings;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 200;

struct Target {
    context: RenderContext,
    texture: wgpu::Texture,
    text: FrameText,
}

fn target() -> Option<Target> {
    let context = pollster::block_on(RenderContext::new_headless(WIDTH, HEIGHT)).ok()?;
    let texture = context.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Overlay Test Target"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: context.surface_format(),
        usage: context.surface_config.usage | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let text = FrameText::new(&context.device, context.surface_format());
    Some(Target {
        context,
        texture,
        text,
    })
}

impl Target {
    /// Fills the target with a picture, draws the lines over it and reads it back.
    fn draw(&mut self, background: &RgbaImage, lines: &[&str], size: f32, scale: f32) -> RgbaImage {
        self.fill(background);
        let lines: Vec<String> = lines.iter().map(ToString::to_string).collect();
        let view = self
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let (device, queue) = (&self.context.device, &self.context.queue);
        let target = (&view, [WIDTH, HEIGHT]);
        self.text
            .draw_overlay((device, queue), target, &lines, size, scale);
        read_texture(device, queue, &self.texture).expect("read back")
    }

    fn fill(&self, picture: &RgbaImage) {
        // The target is BGRA.
        let mut bytes = picture.as_raw().clone();
        for pixel in bytes.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        self.context.queue.write_texture(
            self.texture.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WIDTH * 4),
                rows_per_image: Some(HEIGHT),
            },
            self.texture.size(),
        );
    }
}

fn plain(value: u8) -> RgbaImage {
    RgbaImage::from_pixel(WIDTH, HEIGHT, image::Rgba([value, value, value, 255]))
}

/// A picture with detail everywhere: every pixel another colour.
fn detailed() -> RgbaImage {
    RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let hash =
            (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).wrapping_mul(2_654_435_761);
        let [r, g, b, _] = hash.to_le_bytes();
        image::Rgba([r, g, b, 255])
    })
}

fn is_white(pixel: &image::Rgba<u8>) -> bool {
    pixel.0[..3].iter().all(|c| *c > 230)
}

fn is_black(pixel: &image::Rgba<u8>) -> bool {
    pixel.0[..3].iter().all(|c| *c < 25)
}

/// The first row of each band of rows with white pixels: the tops of the lines.
fn line_tops(image: &RgbaImage) -> Vec<u32> {
    let rows: Vec<bool> = (0..HEIGHT)
        .map(|y| (0..WIDTH).any(|x| is_white(image.get_pixel(x, y))))
        .collect();
    (0..HEIGHT as usize)
        .filter(|y| rows[*y] && (*y == 0 || !rows[*y - 1]))
        .map(|y| y as u32)
        .collect()
}

/// The right-most column with a white pixel.
fn right_edge(image: &RgbaImage) -> u32 {
    (0..WIDTH)
        .rev()
        .find(|x| (0..HEIGHT).any(|y| is_white(image.get_pixel(*x, y))))
        .expect("text is drawn")
}

#[test]
fn req_text_002_1_at_scale_2_a_line_is_twice_as_high() {
    let Some(mut target) = target() else { return };
    let lines = ["Hx", "Hx"];
    let one = line_tops(&target.draw(&plain(0), &lines, 20.0, 1.0));
    let two = line_tops(&target.draw(&plain(0), &lines, 20.0, 2.0));
    assert_eq!(one.len(), 2, "{one:?}");
    assert_eq!(two.len(), 2, "{two:?}");
    assert_eq!(one[1] - one[0], 26);
    assert_eq!(two[1] - two[0], 52);
}

#[test]
fn req_text_002_2_the_text_stands_out_from_any_picture() {
    let Some(mut target) = target() else { return };
    let lines = ["FPS 59.9", "Frame 16.7 ms"];
    let on_black = target.draw(&plain(0), &lines, 20.0, 1.0);
    let text: Vec<(u32, u32)> = on_black
        .enumerate_pixels()
        .filter(|(_, _, pixel)| is_white(pixel))
        .map(|(x, y, _)| (x, y))
        .collect();
    assert!(text.len() > 200, "{} pixels of text", text.len());

    for (name, background) in [
        ("white", plain(255)),
        ("black", plain(0)),
        ("detailed", detailed()),
    ] {
        let image = target.draw(&background, &lines, 20.0, 1.0);
        for &(x, y) in &text {
            assert!(is_white(image.get_pixel(x, y)), "{name}: text at {x},{y}");
            // Each pixel of text has its dark outline near it, between it and the picture.
            let outlined = (x.saturating_sub(3)..=x + 3)
                .flat_map(|ox| (y.saturating_sub(3)..=y + 3).map(move |oy| (ox, oy)))
                .any(|(ox, oy)| is_black(image.get_pixel(ox, oy)));
            assert!(outlined, "{name}: no outline near {x},{y}");
        }
    }
}

#[test]
fn req_text_002_3_digits_are_equally_wide() {
    let Some(mut target) = target() else { return };
    let edges: Vec<u32> = ["1111.1 ms|", "8888.8 ms|", "0123.4 ms|", "7777.7 ms|"]
        .iter()
        .map(|line| right_edge(&target.draw(&plain(0), &[line], 20.0, 1.0)))
        .collect();
    assert!(edges.iter().all(|edge| *edge == edges[0]), "{edges:?}");
}

#[test]
fn req_text_002_4_the_program_chooses_the_size() {
    let Some(mut target) = target() else { return };
    let lines = ["Hx", "Hx"];
    let large = line_tops(&target.draw(&plain(0), &lines, 40.0, 1.0));
    assert_eq!(large[1] - large[0], 52);
}

#[test]
fn req_text_002_6_the_render_scale_does_not_change_the_overlay() {
    let Some(context) = pollster::block_on(RenderContext::new_headless(WIDTH, HEIGHT)).ok() else {
        return;
    };
    let mut config = RenderConfig::default();
    config.output.scale = 0.5;
    let mut state =
        RenderState::from_context(context, config, &TextureSettings::default()).expect("state");
    let context = &state.context;
    let texture = context.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Overlay Test Output"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: context.surface_format(),
        usage: context.surface_config.usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut world = World::new();
    let scene = extract_scene_data(&mut world, state.aspect_ratio());
    state
        .render_graph_frame(&view, &scene, Stores::of(&world), 1.0 / 60.0)
        .expect("frame");
    let lines = ["Hx".to_string(), "Hx".to_string()];
    let state = &mut state;
    let (device, queue) = (&state.context.device, &state.context.queue);
    let target = (&view, [WIDTH, HEIGHT]);
    state
        .text
        .draw_overlay((device, queue), target, &lines, 20.0, 1.0);
    let image = read_texture(device, queue, &texture).expect("read back");
    let tops = line_tops(&image);
    assert_eq!(tops.len(), 2, "{tops:?}");
    assert_eq!(tops[1] - tops[0], 26);
}

#[test]
fn req_text_004_1_req_text_004_2_only_changed_lines_are_laid_out() {
    let Some(mut target) = target() else { return };
    let black = plain(0);
    target.draw(&black, &["FPS 60", "Frame 16.7 ms", "Draws 12"], 20.0, 1.0);
    assert_eq!(target.text.overlay_layouts.layouts(), 3);
    target.draw(&black, &["FPS 60", "Frame 16.7 ms", "Draws 12"], 20.0, 1.0);
    assert_eq!(target.text.overlay_layouts.layouts(), 3);
    target.draw(&black, &["FPS 61", "Frame 16.7 ms", "Draws 12"], 20.0, 1.0);
    assert_eq!(target.text.overlay_layouts.layouts(), 4);
}
