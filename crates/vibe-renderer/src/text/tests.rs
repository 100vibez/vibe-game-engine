//! Tests that draw text on the GPU. Without a GPU they are skipped, unless
//! `VIBE_REQUIRE_GPU` is set.

use vibe_text::{Fonts, LayoutCache, Text, TextStyle};

use super::{ScreenText, TextDraw, TextOutline};
use crate::timing::TimedEncoder;
use crate::work::prelude::*;
use crate::{RenderContext, RenderError};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: u32 = 128;
const WHITE: [f32; 4] = [1.0; 4];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

struct Gpu {
    context: RenderContext,
    target: wgpu::Texture,
}

fn gpu() -> Option<Gpu> {
    crate::test_gpu::keep_driver_loaded();
    let context = match pollster::block_on(RenderContext::new_headless(SIZE, SIZE)) {
        Ok(context) => context,
        Err(error) => {
            let is_missing = matches!(error, RenderError::RequestAdapterError(_));
            let is_required = std::env::var_os("VIBE_REQUIRE_GPU").is_some();
            assert!(is_missing && !is_required, "no GPU for the test: {error}");
            eprintln!("skipped: {error}");
            return None;
        }
    };
    let target = context.device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Text Test Target"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    Some(Gpu { context, target })
}

impl Gpu {
    /// Clears the target to `background`, draws the texts over it and returns the red
    /// channel of each pixel.
    fn draw(&self, text: &mut ScreenText, background: f64) -> Vec<u8> {
        let (device, queue) = (&self.context.device, &self.context.queue);
        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        clear(&mut encoder, &view, background);
        text.render(&mut encoder, &view);
        let readback = device.make_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(SIZE * SIZE * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: Some(SIZE),
                },
            },
            self.target.size(),
        );
        queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |result| result.expect("map"));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let bytes = slice.get_mapped_range().expect("mapped");
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[0])
            .collect()
    }
}

fn clear(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, value: f64) {
    encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: value,
                    g: value,
                    b: value,
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

/// The smallest and largest row and column with a pixel that differs from `background`.
fn bounds(pixels: &[u8], background: u8) -> Option<[u32; 4]> {
    let mut bounds: Option<[u32; 4]> = None;
    for (i, pixel) in pixels.iter().enumerate() {
        if pixel.abs_diff(background) < 32 {
            continue;
        }
        let (x, y) = (i as u32 % SIZE, i as u32 / SIZE);
        let b = bounds.get_or_insert([x, y, x, y]);
        *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    bounds
}

#[test]
fn text_is_drawn_inside_its_layout_at_its_position() {
    let Some(gpu) = gpu() else { return };
    let mut fonts = Fonts::new();
    let mut text = ScreenText::new(&gpu.context.device, FORMAT);
    let layout = fonts.layout(&Text::new("Hy", TextStyle::new(20.0)));
    let draw = TextDraw {
        layout: &layout,
        position: [30.0, 40.0],
        color: WHITE,
        outline: None,
    };
    let (device, queue) = (&gpu.context.device, &gpu.context.queue);
    text.prepare(device, queue, &mut fonts, [SIZE, SIZE], &[draw]);
    let [left, top, right, bottom] = bounds(&gpu.draw(&mut text, 0.0), 0).expect("drawn");
    let (width, height) = layout.size();
    assert!(left >= 30 && top >= 40, "{left},{top}");
    assert!(right as f32 <= 30.0 + width && bottom as f32 <= 40.0 + height);
    assert!(right - left > 15 && bottom - top > 12);
}

#[test]
fn req_text_002_2_an_outline_makes_text_stand_out_from_white_and_black() {
    let Some(gpu) = gpu() else { return };
    let mut fonts = Fonts::new();
    let mut text = ScreenText::new(&gpu.context.device, FORMAT);
    let layout = fonts.layout(&Text::new("Ag", TextStyle::new(24.0)));
    let draw = TextDraw {
        layout: &layout,
        position: [10.0, 10.0],
        color: WHITE,
        outline: Some(TextOutline {
            width: 2.0,
            color: BLACK,
        }),
    };
    let (device, queue) = (&gpu.context.device, &gpu.context.queue);
    text.prepare(device, queue, &mut fonts, [SIZE, SIZE], &[draw]);
    for background in [0u8, 255] {
        let pixels = gpu.draw(&mut text, f64::from(background) / 255.0);
        let white = pixels.iter().filter(|p| **p > 240).count();
        let black = pixels.iter().filter(|p| **p < 15).count();
        assert!(
            white > 50 && black > 50,
            "{background}: {white} white, {black} black"
        );
    }
}

#[test]
fn req_text_004_1_a_second_frame_of_the_same_texts_creates_nothing() {
    let Some(gpu) = gpu() else { return };
    let mut fonts = Fonts::new();
    let mut layouts = LayoutCache::new();
    let mut text = ScreenText::new(&gpu.context.device, FORMAT);
    let lines: Vec<Text> = (0..5)
        .map(|i| Text::new(format!("Line {i}: 12.5 ms"), TextStyle::new(14.0)))
        .collect();
    let mut frame = |text: &mut ScreenText, y: f32, color: [f32; 4]| {
        let shown: Vec<_> = lines.iter().map(|t| layouts.get(&mut fonts, t)).collect();
        let draws: Vec<TextDraw> = shown
            .iter()
            .enumerate()
            .map(|(i, layout)| TextDraw {
                layout,
                position: [4.0, y + 20.0 * i as f32],
                color,
                outline: None,
            })
            .collect();
        let (device, queue) = (&gpu.context.device, &gpu.context.queue);
        text.prepare(device, queue, &mut fonts, [SIZE, SIZE], &draws);
        layouts.end_frame();
        (layouts.layouts(), text.counters())
    };
    let first = frame(&mut text, 0.0, WHITE);
    gpu.draw(&mut text, 0.0);
    // The same texts, moved and in another colour (REQ-TEXT-004 criterion 3).
    let second = frame(&mut text, 3.0, [1.0, 0.0, 0.0, 1.0]);
    gpu.draw(&mut text, 0.0);
    assert_eq!(first.0, second.0);
    assert_eq!(first.1.gpu_objects_created, second.1.gpu_objects_created);
    assert_eq!(first.1.glyphs_rasterized, second.1.glyphs_rasterized);
    assert!(second.1.glyphs_drawn > 40);
}

#[test]
fn req_text_004_5_glyphs_that_do_not_fit_are_left_out_and_the_rest_drawn() {
    let Some(gpu) = gpu() else { return };
    let mut fonts = Fonts::new();
    let mut text = ScreenText::with_atlas_size(&gpu.context.device, FORMAT, 64);
    let layout = fonts.layout(&Text::new("ABCDEFGHIJKLMNOP", TextStyle::new(40.0)));
    let draw = TextDraw {
        layout: &layout,
        position: [0.0, 0.0],
        color: WHITE,
        outline: None,
    };
    let (device, queue) = (&gpu.context.device, &gpu.context.queue);
    for _ in 0..3 {
        text.prepare(device, queue, &mut fonts, [SIZE, SIZE], &[draw]);
        gpu.draw(&mut text, 0.0);
    }
    let counters = text.counters();
    assert!(counters.glyphs_left_out > 0);
    assert!(counters.glyphs_drawn > 0 && counters.glyphs_drawn < 16);
}

#[test]
fn req_text_004_3_a_moved_or_recoloured_text_is_drawn_without_new_work() {
    let Some(gpu) = gpu() else { return };
    let mut fonts = Fonts::new();
    let mut layouts = LayoutCache::new();
    let mut text = ScreenText::new(&gpu.context.device, FORMAT);
    let hello = Text::new("Hello", TextStyle::new(20.0));
    // One frame: the text at `position` in `color`. Returns the place of what was drawn,
    // the layouts made so far and the counters.
    let mut frame = |text: &mut ScreenText, position: [f32; 2], color: [f32; 4]| {
        let layout = layouts.get(&mut fonts, &hello);
        let draw = TextDraw {
            layout: &layout,
            position,
            color,
            outline: None,
        };
        let (device, queue) = (&gpu.context.device, &gpu.context.queue);
        text.prepare(device, queue, &mut fonts, [SIZE, SIZE], &[draw]);
        layouts.end_frame();
        let drawn = bounds(&gpu.draw(text, 0.0), 0);
        (drawn, layouts.layouts(), text.counters())
    };
    let (first, layouts_made, counters) = frame(&mut text, [10.0, 10.0], WHITE);
    let [left, top, ..] = first.expect("the white text is drawn");

    // Moved by whole pixels: drawn at the new place, with no new layout, glyph or object.
    let (moved, layouts_after, after) = frame(&mut text, [30.0, 50.0], WHITE);
    let [moved_left, moved_top, ..] = moved.expect("the moved text is drawn");
    assert_eq!((moved_left - left, moved_top - top), (20, 40));
    assert_eq!(layouts_after, layouts_made);
    assert_eq!(after.gpu_objects_created, counters.gpu_objects_created);
    assert_eq!(after.glyphs_rasterized, counters.glyphs_rasterized);

    // In blue: the red channel shows nothing, and again nothing new is made.
    let (blue, layouts_after, after) = frame(&mut text, [30.0, 50.0], [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(blue, None, "the text is still white");
    assert_eq!(after.glyphs_drawn, counters.glyphs_drawn);
    assert_eq!(layouts_after, layouts_made);
    assert_eq!(after.gpu_objects_created, counters.gpu_objects_created);
    assert_eq!(after.glyphs_rasterized, counters.glyphs_rasterized);
}
