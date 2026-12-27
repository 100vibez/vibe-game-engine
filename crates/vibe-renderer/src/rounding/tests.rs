//! What tone mapping writes with the noise before the rounding (REQ-RND-108). The pictures
//! are skipped without a GPU.

use std::sync::Arc;

use wgpu::TextureFormat;

use super::*;
use crate::brdf_lut::f32_to_f16;
use crate::pass::{
    test_context, KeptBindGroups, Node, NodeContext, PassResources, TargetViews, TonemapPass,
};
use crate::pipeline_config::Tonemapping;

mod last_pass;
mod pictures;

const SRGB: TextureFormat = TextureFormat::Rgba8UnormSrgb;
/// A target that does not encode on write, as the surface of a browser.
const PLAIN: TextureFormat = TextureFormat::Rgba8Unorm;
const HDR: TextureFormat = TextureFormat::Rgba16Float;

/// The light that a display shows as the stored value `stored`, from 0 to 1.
fn light_of(stored: f32) -> f32 {
    if stored <= 0.04045 {
        stored / 12.92
    } else {
        ((stored + 0.055) / 1.055).powf(2.4)
    }
}

/// The value from 0 to 1 that stands for `light` in a target.
fn stored_of(light: f32) -> f32 {
    let light = light.clamp(0.0, 1.0);
    if light < 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

/// The number that the bits of a 16-bit float stand for.
fn from_half(bits: u16) -> f32 {
    let (power, rest) = (i32::from((bits >> 10) & 31), f32::from(bits & 1023));
    if power == 0 {
        return rest / 1024.0 * 2f32.powi(-14);
    }
    (1.0 + rest / 1024.0) * 2f32.powi(power - 15)
}

/// A picture of light, as tone mapping reads it: 16-bit floats.
struct Light {
    width: u32,
    pixels: Vec<[u16; 4]>,
}

impl Light {
    /// A picture of `width` by `height` pixels whose pixel at `x`, `y` a display shows as the
    /// stored values `stored(x, y)`, from 0 to 1.
    fn shown_as(width: u32, height: u32, stored: impl Fn(u32, u32) -> [f32; 3]) -> Self {
        Self::of(width, height, |x, y| stored(x, y).map(light_of))
    }

    /// A picture with the light `light(x, y)`.
    fn of(width: u32, height: u32, light: impl Fn(u32, u32) -> [f32; 3]) -> Self {
        let pixel = |at: u32| {
            let [red, green, blue] = light(at % width, at / width);
            [red, green, blue, 1.0].map(f32_to_f16)
        };
        Self {
            width,
            pixels: (0..width * height).map(pixel).collect(),
        }
    }

    fn height(&self) -> u32 {
        self.pixels.len() as u32 / self.width
    }

    /// What a target with `steps` steps would hold for each pixel if it could hold parts of
    /// a step.
    fn wanted(&self, steps: f32) -> Vec<[f32; 3]> {
        let wanted = |pixel: &[u16; 4]| [0, 1, 2].map(|c| stored_of(from_half(pixel[c])) * steps);
        self.pixels.iter().map(wanted).collect()
    }
}

fn texture(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    format: TextureFormat,
    usage: wgpu::TextureUsages,
) -> Arc<wgpu::TextureView> {
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

/// Rows without a gap: a width has to be a multiple of 64 pixels.
fn rows(width: u32, bytes: u32) -> wgpu::TexelCopyBufferLayout {
    wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(width * bytes),
        rows_per_image: None,
    }
}

/// The bytes of a target.
fn read(device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView) -> Vec<u8> {
    let size = target.texture().size();
    let bytes = if target.texture().format() == HDR {
        8
    } else {
        4
    };
    let buffer = device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(size.width * size.height * bytes),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let to = wgpu::TexelCopyBufferInfo {
        buffer: &buffer,
        layout: rows(size.width, bytes),
    };
    encoder.copy_texture_to_buffer(target.texture().as_image_copy(), to, size);
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |result| {
        result.expect("the buffer can be read");
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU answers");
    let mapped = buffer.slice(..).get_mapped_range();
    mapped.expect("the buffer is mapped").to_vec()
}

/// What tone mapping without a curve writes for `light` into a target of `format` in the
/// frame with the number `frame`: the bytes of the target, or nothing without a GPU.
fn drawn(light: &Light, format: TextureFormat, noise: Dithering, frame: u64) -> Option<Vec<u8>> {
    let context = test_context()?;
    let (device, queue) = (context.device, context.queue);
    let size = [light.width, light.height()];
    let read_and_filled = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    let hdr = texture(&device, size, HDR, read_and_filled);
    queue.upload_texture(
        hdr.texture().as_image_copy(),
        bytemuck::cast_slice(&light.pixels),
        rows(light.width, 8),
        hdr.texture().size(),
    );
    let drawn_and_read = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let target = texture(&device, size, format, drawn_and_read);
    let mut pass = TonemapPass::new(&device, &queue, format).sized(size[0], size[1]);
    pass.set_mode(Tonemapping::None);
    pass.set_dithering(noise);
    let resources = PassResources {
        targets: TargetViews {
            hdr: Some(hdr),
            surface: Some(target.clone()),
            ..Default::default()
        },
        frame_index: frame,
        ..Default::default()
    };
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let mut bind_groups = KeptBindGroups::new(&device);
    let mut context = NodeContext {
        device: &device,
        queue: &queue,
        encoder: &mut encoder,
        bind_groups: &mut bind_groups,
        frame_index: frame,
        delta_time: 0.0,
        surface_format: format,
    };
    pass.run(&mut context, &resources).expect("the pass runs");
    queue.submit([encoder.finish()]);
    Some(read(&device, &queue, &target))
}

/// The steps that a target of 8 bits holds for red, green and blue.
fn steps_of_bytes(bytes: &[u8]) -> Vec<[f32; 3]> {
    let (pixels, _) = bytes.as_chunks::<4>();
    let steps = |&[red, green, blue, _]: &[u8; 4]| [red, green, blue].map(f32::from);
    pixels.iter().map(steps).collect()
}

/// The steps that a target of 10 bits holds.
fn steps_of_ten_bits(bytes: &[u8]) -> Vec<[f32; 3]> {
    let pixels: &[u32] = bytemuck::cast_slice(bytes);
    let steps = |pixel: &u32| [0, 10, 20].map(|shift| ((pixel >> shift) & 1023) as f32);
    pixels.iter().map(steps).collect()
}

/// What is left of the rounding in the mean of 13 by 13 pixels, in steps: the root of the mean
/// square over every such square of the picture and the three colours.
fn left_of_rounding(drawn: &[[f32; 3]], wanted: &[[f32; 3]], width: usize) -> f32 {
    const SIDE: usize = 13;
    let height = drawn.len() / width;
    let mut squares = 0.0;
    let mut count = 0.0;
    for y in 0..=height - SIDE {
        for x in 0..=width - SIDE {
            let mut sums = [0.0_f32; 3];
            for at in (0..SIDE * SIDE).map(|at| (y + at / SIDE) * width + x + at % SIDE) {
                let off = |colour: usize| drawn[at][colour] - wanted[at][colour];
                sums = std::array::from_fn(|colour| sums[colour] + off(colour));
            }
            squares += sums
                .iter()
                .map(|sum| (sum / (SIDE * SIDE) as f32).powi(2))
                .sum::<f32>();
            count += 3.0;
        }
    }
    (squares / count).sqrt()
}

#[test]
fn req_rnd_108_the_steps_are_those_of_the_target() {
    for format in [
        SRGB,
        PLAIN,
        TextureFormat::Bgra8Unorm,
        TextureFormat::Bgra8UnormSrgb,
    ] {
        assert_eq!(steps_of(format), Some(255.0), "{format:?}");
    }
    assert_eq!(steps_of(TextureFormat::Rgb10a2Unorm), Some(1023.0));
    for format in [
        HDR,
        TextureFormat::Rgba32Float,
        TextureFormat::Rg11b10Ufloat,
    ] {
        assert_eq!(steps_of(format), None, "{format:?}");
    }
}

#[test]
fn req_rnd_108_a_project_has_the_still_pattern_unless_it_says_otherwise_and_a_2d_frame_none() {
    assert_eq!(Dithering::default(), Dithering::Still);
    assert_eq!(
        crate::RenderConfig::default().output.dithering,
        Dithering::Still
    );
    // The frame of a 2D game shows the bytes of its pictures (REQ-RND-043).
    assert_eq!(
        crate::RenderConfig::for_2d().output.dithering,
        Dithering::Off
    );
    let choices = |file: &str| serde_json::from_str::<crate::RenderChoices>(file).expect("read");
    assert_eq!(choices("{}").config().output.dithering, Dithering::Still);
    // A file that leaves the value out has the default of a new project, also the file of a
    // 2D project: no rule reads its surface and its tone curve (ADR-0188, amendment of
    // 2026-12-27). A game with pixel art writes "Off".
    let flat = choices(r#"{ "surface": "None", "tonemapping": "None" }"#);
    assert_eq!(flat.config().output.dithering, Dithering::Still);
    for (name, noise) in [
        ("Off", Dithering::Off),
        ("Still", Dithering::Still),
        ("NewEachFrame", Dithering::NewEachFrame),
    ] {
        let read = choices(&format!(r#"{{ "dithering": "{name}" }}"#));
        assert_eq!(read.config().output.dithering, noise);
        let written = serde_json::to_string(&read).expect("written");
        assert!(
            written.contains(&format!(r#""dithering":"{name}""#)),
            "{written}"
        );
    }
}
