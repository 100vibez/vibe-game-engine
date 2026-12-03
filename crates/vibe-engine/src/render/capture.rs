//! Render output capture utilities.
//!
//! This module provides a lightweight readback path for capturing the
//! render graph's final surface output to disk for parity testing.

use bevy_ecs::prelude::Resource;
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// Environment variable for capture path.
pub const CAPTURE_PATH_ENV: &str = "VIBE_RENDER_CAPTURE_PATH";
/// Environment variable for capture frame index.
pub const CAPTURE_FRAME_ENV: &str = "VIBE_RENDER_CAPTURE_FRAME";

/// Request to capture a frame to disk.
#[derive(Clone, Resource)]
pub struct RenderCaptureRequest {
    pub path: PathBuf,
    pub frame_index: u64,
    pub captured: bool,
}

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
    let (format, width, height) = (texture.format(), texture.width(), texture.height());
    let bytes_per_pixel = format
        .block_copy_size(None)
        .ok_or_else(|| format!("unsupported texture format: {format:?}"))?;

    if bytes_per_pixel != 4 {
        return Err(format!(
            "unsupported capture format: {format:?} ({} bytes per pixel)",
            bytes_per_pixel
        ));
    }

    let bytes_per_row = width * bytes_per_pixel;
    let padded_bytes_per_row = align_to(bytes_per_row, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer_size = padded_bytes_per_row as u64 * height as u64;

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Render Capture Readback"),
        size: buffer_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Render Capture Encoder"),
    });

    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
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
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    let row_stride = padded_bytes_per_row as usize;
    let row_len = bytes_per_row as usize;

    for row in 0..height as usize {
        let start = row * row_stride;
        let row_bytes = &data[start..start + row_len];
        for pixel in row_bytes.as_chunks::<4>().0 {
            let (r, g, b, a) = match format {
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                    (pixel[2], pixel[1], pixel[0], pixel[3])
                }
                wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
                    (pixel[0], pixel[1], pixel[2], pixel[3])
                }
                _ => {
                    return Err(format!("unsupported capture format: {format:?}"));
                }
            };
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }

    drop(data);
    readback.unmap();

    RgbaImage::from_raw(width, height, rgba).ok_or_else(|| "failed to build RGBA image".to_string())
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
