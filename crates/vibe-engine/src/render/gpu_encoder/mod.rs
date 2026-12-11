//! Compressing colour textures on the GPU with the BC7 shader of the `block_compression`
//! library.
//!
//! The engine runs the shader on its own device, so that no crate from outside the
//! workspace takes its `wgpu` types (ADR-0016). The rest of the library (the encoder on the
//! processor, `CompressionVariant` and `BC7Settings`) is used without its `wgpu` feature.
//!
//! When wgpu is upgraded, this module changes in the same pull request as the renderer, and
//! its tests show whether the compressed bytes stay the same.
//!
//! `bc7.wgsl` is the file of the same name of block_compression 0.11.0
//! (<https://github.com/hasenbanck/block_compression>), unchanged, and `bc7.rs` is adapted
//! from its `src/block_compressor.rs`. The library is licensed MIT:
//!
//! > Copyright (c) 2025, Nils Hasenbanck
//! >
//! > Copyright (c) 2016-2024, Intel Corporation
//! >
//! > Permission is hereby granted, free of charge, to any person obtaining a copy of this
//! > software and associated documentation files (the "Software"), to deal in the Software
//! > without restriction, including without limitation the rights to use, copy, modify,
//! > merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
//! > permit persons to whom the Software is furnished to do so, subject to the following
//! > conditions:
//! >
//! > The above copyright notice and this permission notice shall be included in all copies
//! > or substantial portions of the Software.
//! >
//! > THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
//! > INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
//! > PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
//! > HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
//! > CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR
//! > THE USE OR OTHER DEALINGS IN THE SOFTWARE.

mod bc7;

use std::sync::{mpsc, Mutex, PoisonError};

use bc7::{Bc7Compressor, Part};
use block_compression::{BC7Settings, CompressionVariant};
use vibe_assets::gpu_texture::block_compression_encoder::ID;
use vibe_assets::gpu_texture::{
    blocks_of_level, is_close_enough, variant, BlockCompressionEncoder, EncodeError, Level,
    MipChain, TextureContent, TextureEncoder,
};
use vibe_renderer::work::{CountedDevice, CountedQueue};

/// Smaller textures are compressed on the processor, which is faster than starting the
/// GPU for them.
const SMALLEST: usize = 256 * 256;

/// Pixels that are compressed with one command. A command that takes too long stops the
/// driver, and lets the picture of other programs stand still.
const PIXELS_AT_ONCE: u32 = 1024 * 1024;

/// Compresses colours on the GPU, and everything else on the processor, where it takes no
/// time.
///
/// The engine uses it for [`TextureCompression::BlockCompression`]. Tools can create their
/// own.
///
/// [`TextureCompression::BlockCompression`]: super::TextureCompression::BlockCompression
pub struct GpuTextureEncoder {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// Created when it is needed, because that can take seconds.
    compressor: Mutex<Option<Bc7Compressor>>,
}

impl GpuTextureEncoder {
    /// Creates an encoder for a GPU.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            compressor: Mutex::new(None),
        }
    }

    /// Compresses a colour texture, or returns the reason why the GPU cannot do it.
    fn colors(&self, image: &MipChain) -> Result<Vec<Vec<u8>>, String> {
        let blocks = self.blocks(image, variant(image.content, image.has_alpha, false))?;
        if is_close_enough(image, &blocks[0]) {
            return Ok(blocks);
        }
        self.blocks(image, variant(image.content, image.has_alpha, true))
    }

    fn blocks(
        &self,
        image: &MipChain,
        variant: CompressionVariant,
    ) -> Result<Vec<Vec<u8>>, String> {
        // The shader needs whole blocks. The last levels are smaller than that.
        let whole =
            |level: &&Level| level.width.is_multiple_of(4) && level.height.is_multiple_of(4);
        let on_gpu = image.levels.iter().take_while(whole).count();
        let (large, small) = image.levels.split_at(on_gpu);

        let scopes = [
            wgpu::ErrorFilter::OutOfMemory,
            wgpu::ErrorFilter::Validation,
        ]
        .map(|filter| self.device.push_error_scope(filter));
        let blocks = self.compress(large, variant);
        for scope in scopes.into_iter().rev() {
            if let Some(err) = pollster::block_on(scope.pop()) {
                return Err(err.to_string());
            }
        }
        let mut blocks = blocks?;
        let small = small.iter();
        blocks.extend(small.map(|level| blocks_of_level(level, image.content, variant)));
        Ok(blocks)
    }

    fn compress(
        &self,
        levels: &[Level],
        variant: CompressionVariant,
    ) -> Result<Vec<Vec<u8>>, String> {
        let CompressionVariant::BC7(settings) = variant else {
            return Err(format!(
                "only BC7 is compressed on the GPU, not {variant:?}"
            ));
        };
        // One texture at a time, which also limits the memory.
        let mut compressor = self
            .compressor
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let compressor = compressor.get_or_insert_with(|| Bc7Compressor::new(&self.device));

        let source = self.upload(levels);
        let sizes = levels
            .iter()
            .map(|level| variant.blocks_byte_size(level.width, level.height));
        let sizes: Vec<_> = sizes.collect();
        let total = sizes.iter().sum::<usize>() as u64;
        let buffer = |usage| {
            self.device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Compressed Texture"),
                size: total,
                usage,
                mapped_at_creation: false,
            })
        };
        let result = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let readable = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);

        self.add_commands(compressor, &source, levels, settings, &result);

        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&result, 0, &readable, 0, total);
        self.queue.submit([encoder.finish()]);
        let bytes = self.read(&readable)?;
        let mut rest = bytes.as_slice();
        Ok(sizes
            .into_iter()
            .map(|size| {
                let (level, after) = rest.split_at(size);
                rest = after;
                level.to_vec()
            })
            .collect())
    }

    /// Compresses the levels of `source` into `result`, one after the other.
    fn add_commands(
        &self,
        compressor: &Bc7Compressor,
        source: &wgpu::Texture,
        levels: &[Level],
        settings: BC7Settings,
        result: &wgpu::Buffer,
    ) {
        let variant = CompressionVariant::BC7(settings);
        let mut start = 0;
        for (i, level) in levels.iter().enumerate() {
            let view = source.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: i as u32,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let step = (PIXELS_AT_ONCE / level.width).max(4) / 4 * 4;
            for row in (0..level.height).step_by(step as usize) {
                let rows = step.min(level.height - row);
                let part = Part {
                    source: &view,
                    width: level.width,
                    first_row: row,
                    rows,
                    result,
                    offset: (start + variant.blocks_byte_size(level.width, row)) as u32,
                    settings,
                };
                compressor.compress(&self.device, &self.queue, &part);
            }
            start += variant.blocks_byte_size(level.width, level.height);
        }
    }

    /// Sends the levels to the GPU as they are. The encoder works with the stored values,
    /// so the format is not sRGB.
    fn upload(&self, levels: &[Level]) -> wgpu::Texture {
        let texture = self.device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Texture to Compress"),
            size: size_of(&levels[0]),
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (mip_level, level) in (0..).zip(levels) {
            self.queue.upload_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &level.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * level.width),
                    rows_per_image: None,
                },
                size_of(level),
            );
        }
        texture
    }

    fn read(&self, buffer: &wgpu::Buffer) -> Result<Vec<u8>, String> {
        let (sender, receiver) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                // Nobody waits any more if this fails.
                let _ = sender.send(result);
            });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|err| err.to_string())?;
        let mapped = receiver.recv().map_err(|err| err.to_string())?;
        mapped.map_err(|err| err.to_string())?;
        let bytes = buffer.slice(..).get_mapped_range();
        bytes
            .map(|bytes| bytes.to_vec())
            .map_err(|err| err.to_string())
    }
}

impl TextureEncoder for GpuTextureEncoder {
    fn id(&self) -> String {
        // The encoder on the processor is the same one.
        ID.to_string()
    }

    fn encode(&self, image: &MipChain) -> Result<Vec<Vec<u8>>, EncodeError> {
        let largest = &image.levels[0];
        let pixels = largest.width as usize * largest.height as usize;
        if image.content == TextureContent::Color && pixels >= SMALLEST {
            match self.colors(image) {
                Ok(blocks) => return Ok(blocks),
                Err(err) => log::warn!("The GPU cannot compress a texture: {err}"),
            }
        }
        BlockCompressionEncoder.encode(image)
    }
}

fn size_of(level: &Level) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: level.width,
        height: level.height,
        depth_or_array_layers: 1,
    }
}

#[cfg(test)]
mod tests;
