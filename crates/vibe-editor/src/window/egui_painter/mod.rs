//! Draws egui's output with the workspace's wgpu (ADR-0015).
//!
//! egui gives a frame as a list of meshes, each with a clip rectangle and a texture, and a
//! list of texture changes. [`EguiPainter`] keeps the textures, uploads the meshes and draws
//! them into a render pass of the caller. It draws meshes only: paint callbacks and
//! `Primitive::Clear` (from embedded views) are not used by the editor and are skipped.
//!
//! When wgpu is upgraded, this module changes in the same pull request as the renderer.
//!
//! The module is adapted from `renderer.rs` and `egui.wgsl` of egui-wgpu 0.38.0
//! (<https://github.com/emilk/egui>), licensed MIT OR Apache-2.0 and used here under the MIT
//! licence:
//!
//! > Copyright (c) 2018-2021 Emil Ernerfeldt <emil.ernerfeldt@gmail.com>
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

mod buffers;
mod pipeline;
mod scissor;
mod textures;

use egui::epaint::{ClippedPrimitive, ImageDelta, Primitive};
use egui::TextureId;

use buffers::SlicedBuffer;
use pipeline::{Pipeline, Uniforms};
use scissor::ScissorRect;
use textures::Textures;

/// How the painter treats colours and textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PainterOptions {
    /// Adds noise below one step of 8 bits, so that gradients show no bands.
    pub dithering: bool,
    /// Filters textures in the shader instead of the GPU's sampler, so that every GPU gives
    /// the same pixels. For picture tests.
    pub predictable_texture_filtering: bool,
}

impl PainterOptions {
    /// For the window: dithering on, the GPU's own filtering.
    pub const WINDOW: Self = Self {
        dithering: true,
        predictable_texture_filtering: false,
    };

    /// For picture tests: no dithering, filtering in the shader.
    pub const PREDICTABLE: Self = Self {
        dithering: false,
        predictable_texture_filtering: true,
    };
}

impl Default for PainterOptions {
    fn default() -> Self {
        Self::WINDOW
    }
}

/// The target that a frame is drawn into.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// Size of the target in pixels.
    pub size_in_pixels: [u32; 2],
    /// How many pixels one of egui's points is.
    pub pixels_per_point: f32,
}

impl Screen {
    fn size_in_points(&self) -> [f32; 2] {
        self.size_in_pixels
            .map(|side| side as f32 / self.pixels_per_point)
    }
}

/// Draws egui's meshes into a render pass, with the textures egui and the editor give it.
pub struct EguiPainter {
    pipeline: Pipeline,
    options: PainterOptions,
    /// What the uniform buffer holds, so that it is written only when it changes.
    uniforms: Option<Uniforms>,
    vertices: SlicedBuffer,
    indices: SlicedBuffer,
    textures: Textures,
}

impl EguiPainter {
    /// A painter that draws into targets of `format`. egui prefers a format that is not sRGB
    /// (`Rgba8Unorm`, `Bgra8Unorm`); an sRGB format gives the same pixels after conversion.
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        options: PainterOptions,
    ) -> Self {
        Self {
            pipeline: Pipeline::new(device, format),
            options,
            uniforms: None,
            vertices: SlicedBuffer::vertices(device),
            indices: SlicedBuffer::indices(device),
            textures: Textures::default(),
        }
    }

    /// Applies one change of a texture that egui manages: a whole new picture, or a part of
    /// an existing one. Call it for every entry of `TexturesDelta::set` before [`Self::paint`].
    pub fn update_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: TextureId,
        delta: &ImageDelta,
    ) {
        self.textures
            .update(device, queue, &self.pipeline, id, delta);
    }

    #[cfg(test)]
    pub(super) fn contains_texture(&self, id: TextureId) -> bool {
        self.textures.bind_group(id).is_some()
    }

    /// Removes a texture. Call it for every entry of `TexturesDelta::free` after the frame
    /// that may still use it is submitted.
    pub fn free_texture(&mut self, id: TextureId) {
        self.textures.free(id);
    }

    /// Lets meshes show `view`, a texture of the editor, and returns the id they name it by.
    /// The texture's format must be filterable as float.
    pub fn register_native_texture(
        &mut self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        filter: wgpu::FilterMode,
    ) -> TextureId {
        self.textures
            .register_native(device, &self.pipeline, view, filter)
    }

    /// Lets `id`, which [`Self::register_native_texture`] returned, show `view` from now on,
    /// for example after the texture was made again at another size.
    pub fn update_native_texture(
        &mut self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        filter: wgpu::FilterMode,
        id: TextureId,
    ) {
        self.textures
            .update_native(device, &self.pipeline, view, filter, id);
    }

    /// Uploads the meshes of `jobs` and the size of `screen`. Call it before [`Self::paint`]
    /// with the same `jobs`.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        jobs: &[ClippedPrimitive],
        screen: &Screen,
    ) {
        self.write_uniforms(queue, screen);
        let meshes: Vec<&egui::Mesh> = jobs.iter().filter_map(mesh_of).collect();
        let skipped = jobs.len() - meshes.len();
        if skipped > 0 {
            log::warn!("Skipping {skipped} egui primitives that are not meshes");
        }
        let vertices = meshes
            .iter()
            .map(|mesh| bytemuck::cast_slice(&mesh.vertices));
        self.vertices.write(device, queue, vertices);
        let indices = meshes
            .iter()
            .map(|mesh| bytemuck::cast_slice(&mesh.indices));
        self.indices.write(device, queue, indices);
    }

    fn write_uniforms(&mut self, queue: &wgpu::Queue, screen: &Screen) {
        let uniforms = Uniforms {
            screen_size_in_points: screen.size_in_points(),
            dithering: u32::from(self.options.dithering),
            predictable_texture_filtering: u32::from(self.options.predictable_texture_filtering),
        };
        if self.uniforms != Some(uniforms) {
            queue.write_buffer(
                &self.pipeline.uniform_buffer,
                0,
                bytemuck::bytes_of(&uniforms),
            );
            self.uniforms = Some(uniforms);
        }
    }

    /// Draws the meshes of `jobs`, which [`Self::prepare`] uploaded, into `pass`. The pass
    /// draws into a target of `screen`'s size and of the format the painter was made for.
    pub fn paint(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        jobs: &[ClippedPrimitive],
        screen: &Screen,
    ) {
        let [width, height] = screen.size_in_pixels;
        pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
        pass.set_pipeline(&self.pipeline.render);
        pass.set_bind_group(0, &self.pipeline.uniform_bind_group, &[]);
        let mut slices = self.vertices.slices().iter().zip(self.indices.slices());
        for job in jobs {
            let Some(mesh) = mesh_of(job) else {
                continue;
            };
            let Some((vertices, indices)) = slices.next() else {
                log::warn!("egui meshes were painted without being prepared");
                break;
            };
            let scissor =
                ScissorRect::new(&job.clip_rect, screen.pixels_per_point, [width, height]);
            if scissor.is_empty() || vertices.is_empty() || indices.is_empty() {
                continue;
            }
            let Some(bind_group) = self.textures.bind_group(mesh.texture_id) else {
                log::warn!("Missing egui texture: {:?}", mesh.texture_id);
                continue;
            };
            pass.set_scissor_rect(scissor.x, scissor.y, scissor.width, scissor.height);
            pass.set_bind_group(1, bind_group, &[]);
            pass.set_index_buffer(self.indices.slice(indices), wgpu::IndexFormat::Uint32);
            pass.set_vertex_buffer(0, self.vertices.slice(vertices));
            pass.draw_indexed(0..mesh.indices.len() as u32, 0, 0..1);
        }
        pass.set_scissor_rect(0, 0, width, height);
    }
}

/// The mesh of a primitive, if it is one.
fn mesh_of(job: &ClippedPrimitive) -> Option<&egui::Mesh> {
    match &job.primitive {
        Primitive::Mesh(mesh) => Some(mesh),
        Primitive::Callback(_) | Primitive::Clear(_) => None,
    }
}
