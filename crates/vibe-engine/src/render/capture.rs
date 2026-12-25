//! Render output capture utilities.
//!
//! This module provides a lightweight readback path for capturing the
//! render graph's final surface output to disk for parity testing.

use image::{Rgba32FImage, RgbaImage};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// Environment variable for capture path.
pub const CAPTURE_PATH_ENV: &str = "VIBE_RENDER_CAPTURE_PATH";
/// Environment variable for capture frame index.
pub const CAPTURE_FRAME_ENV: &str = "VIBE_RENDER_CAPTURE_FRAME";

/// Request to capture a frame to disk.
#[derive(Clone)]
pub struct RenderCaptureRequest {
    pub path: PathBuf,
    pub frame_index: u64,
    pub captured: bool,
}
vibe_core::resource!(RenderCaptureRequest);

impl RenderCaptureRequest {
    /// Creates a capture request from environment variables.
    ///
    /// `VIBE_RENDER_CAPTURE_PATH` is required. `VIBE_RENDER_CAPTURE_FRAME`
    /// defaults to 0 (first rendered frame).
    pub fn from_env() -> Option<Self> {
        let path = std::env::var_os(CAPTURE_PATH_ENV)?;
        let path = ensure_png_path(PathBuf::from(path));
        let frame_index = std::env::var(CAPTURE_FRAME_ENV)
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);

        Some(Self {
            path: PathBuf::from(path),
            frame_index,
            captured: false,
        })
    }

    /// Returns true if this request should capture the current frame.
    pub fn should_capture(&self, frame_index: u64) -> bool {
        !self.captured && frame_index >= self.frame_index
    }
}

/// Captures a surface texture into a PNG file.
pub(crate) fn capture_surface_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    path: &Path,
) -> Result<(), String> {
    let image = read_texture(device, queue, texture)?;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    image.save(path).map_err(|err| err.to_string())
}

/// Reads an 8-bit RGBA or BGRA texture back into CPU memory.
pub(crate) fn read_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<RgbaImage, String> {
    let is_bgra = match texture.format() {
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => true,
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => false,
        format => return Err(format!("unsupported capture format: {format:?}")),
    };
    let mut pixels = read_bytes(device, queue, texture)?;
    if is_bgra {
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    RgbaImage::from_raw(texture.width(), texture.height(), pixels)
        .ok_or_else(|| "failed to build RGBA image".to_string())
}

/// Reads a 16-bit float RGBA texture back into CPU memory.
pub(crate) fn read_hdr_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<Rgba32FImage, String> {
    let format = texture.format();
    if format != wgpu::TextureFormat::Rgba16Float {
        return Err(format!("unsupported capture format: {format:?}"));
    }
    let values = read_bytes(device, queue, texture)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|bytes| f16_to_f32(u16::from_le_bytes(*bytes)))
        .collect();
    Rgba32FImage::from_raw(texture.width(), texture.height(), values)
        .ok_or_else(|| "failed to build HDR image".to_string())
}

/// Reads a texture of 32-bit depth back into CPU memory, row by row.
pub(crate) fn read_depth_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<Vec<f32>, String> {
    let format = texture.format();
    if format != wgpu::TextureFormat::Depth32Float {
        return Err(format!("unsupported capture format: {format:?}"));
    }
    let bytes = read_bytes(device, queue, texture)?;
    let depths = bytes.as_chunks::<4>().0.iter();
    Ok(depths.map(|depth| f32::from_le_bytes(*depth)).collect())
}

/// Reads the pixels of a texture without gaps between its rows.
fn read_bytes(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<Vec<u8>, String> {
    let (format, width, height) = (texture.format(), texture.width(), texture.height());
    let bytes_per_pixel = format
        .block_copy_size(None)
        .ok_or_else(|| format!("unsupported texture format: {format:?}"))?;
    let bytes_per_row = width * bytes_per_pixel;
    let padded_bytes_per_row = align_to(bytes_per_row, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Render Capture Readback"),
        size: u64::from(padded_bytes_per_row) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Render Capture Encoder"),
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    queue.submit(std::iter::once(encoder.finish()));

    let buffer_slice = readback.slice(..);
    let (sender, receiver) = mpsc::channel();
    buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    receiver
        .recv()
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;

    let data = buffer_slice
        .get_mapped_range()
        .map_err(|err| err.to_string())?;
    Ok(data
        .chunks_exact(padded_bytes_per_row as usize)
        .flat_map(|row| &row[..bytes_per_row as usize])
        .copied()
        .collect())
}

/// Converts a 16-bit float.
fn f16_to_f32(half: u16) -> f32 {
    let sign = if half >> 15 == 1 { -1.0 } else { 1.0 };
    let exponent = i32::from(half >> 10 & 0x1f);
    let fraction = f32::from(half & 0x3ff) / 1024.0;
    match exponent {
        0 => sign * fraction * 2.0_f32.powi(-14),
        31 if fraction == 0.0 => sign * f32::INFINITY,
        31 => f32::NAN,
        _ => sign * (1.0 + fraction) * 2.0_f32.powi(exponent - 15),
    }
}

fn align_to(value: u32, alignment: u32) -> u32 {
    (value + alignment - 1) / alignment * alignment
}

fn ensure_png_path(path: PathBuf) -> PathBuf {
    if path.extension().is_none() {
        return path.with_extension("png");
    }

    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, OnceLock};

    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        static ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        ENV_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .expect("env lock poisoned")
    }

    #[test]
    fn capture_request_defaults_to_first_frame() {
        let _guard = env_lock();
        std::env::set_var(CAPTURE_PATH_ENV, "test.png");
        std::env::remove_var(CAPTURE_FRAME_ENV);

        let request = RenderCaptureRequest::from_env().expect("request");
        assert_eq!(request.frame_index, 0);
        assert!(!request.captured);

        std::env::remove_var(CAPTURE_PATH_ENV);
    }

    #[test]
    fn capture_request_respects_frame_env() {
        let _guard = env_lock();
        std::env::set_var(CAPTURE_PATH_ENV, "test.png");
        std::env::set_var(CAPTURE_FRAME_ENV, "5");

        let request = RenderCaptureRequest::from_env().expect("request");
        assert_eq!(request.frame_index, 5);
        assert!(request.should_capture(5));
        assert!(request.should_capture(6));

        std::env::remove_var(CAPTURE_PATH_ENV);
        std::env::remove_var(CAPTURE_FRAME_ENV);
    }

    // REQ-RND-019, criterion 3
    #[test]
    fn half_floats_are_converted() {
        let cases = [
            (0x0000, 0.0),
            (0x3c00, 1.0),
            (0xc000, -2.0),
            (0x3555, 0.333_251_95),
            (0x7bff, 65504.0),
            (0x0001, 5.960_464_5e-8),
            (0x7c00, f32::INFINITY),
        ];
        for (half, expected) in cases {
            assert_eq!(f16_to_f32(half), expected, "{half:#06x}");
        }
        assert!(f16_to_f32(0x7e00).is_nan());
    }

    #[test]
    fn align_to_rounds_up() {
        assert_eq!(align_to(1, 256), 256);
        assert_eq!(align_to(256, 256), 256);
        assert_eq!(align_to(257, 256), 512);
    }

    #[test]
    fn ensure_png_path_adds_extension() {
        let path = ensure_png_path(PathBuf::from("captures/frame"));
        assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("png"));
    }

    #[test]
    fn ensure_png_path_keeps_extension() {
        let path = ensure_png_path(PathBuf::from("captures/frame.jpg"));
        assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("jpg"));
    }
}
