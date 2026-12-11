//! The textures that egui's meshes sample: the ones egui manages (fonts, images) and the
//! ones the editor registers from its own wgpu textures (the viewport).
//!
//! Adapted from `Renderer::update_texture`, `register_native_texture` and the texture flags
//! of egui-wgpu 0.38.0 (<https://github.com/emilk/egui>), Copyright (c) 2018-2021 Emil
//! Ernerfeldt <emil.ernerfeldt@gmail.com>, used under the MIT licence; its text is in
//! `mod.rs`.

use std::collections::HashMap;

use egui::epaint::ImageDelta;
use egui::{TextureFilter, TextureId, TextureOptions, TextureWrapMode};

use super::pipeline::Pipeline;

/// Bit 0 of the texture flags: the sampler uses nearest filtering. Matches `egui.wgsl`.
const TEX_FLAG_NEAREST: u32 = 1;

/// Wrap modes, in bits 1 and up of the texture flags. Match `egui.wgsl`.
const WRAP_MODE_CLAMP_TO_EDGE: u32 = 0;
const WRAP_MODE_REPEAT: u32 = 1;
const WRAP_MODE_MIRRORED_REPEAT: u32 = 2;

/// How many values [`texture_flags`] can return.
pub(super) const TEXTURE_FLAG_COUNT: usize = 6;

/// A texture that meshes can sample.
struct Entry {
    /// The texture, when egui manages it. `None` for a texture of the editor's own.
    texture: Option<wgpu::Texture>,
    bind_group: wgpu::BindGroup,
    /// The options of a managed texture.
    options: Option<TextureOptions>,
}

/// What an existing texture is, as far as an update of egui is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Existing {
    /// Managed by egui, with these options.
    Managed(TextureOptions),
    /// Registered from a texture of the editor.
    Native,
}

/// How an [`ImageDelta`] is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Upload {
    /// A new texture of the delta's size replaces any old one.
    Create,
    /// The delta is written into the existing texture at `origin`. `rebind` is set when the
    /// options changed, so the bind group has to be made again.
    Patch { origin: [u32; 2], rebind: bool },
}

/// Why an [`ImageDelta`] cannot be applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UploadError {
    /// A partial update for a texture that does not exist.
    Missing,
    /// A partial update for a texture that the editor registered: egui cannot write into it.
    Native,
}

/// Decides how a delta with position `pos` and options `options` is applied to a texture
/// that is `existing`.
pub(super) fn plan_upload(
    pos: Option<[usize; 2]>,
    options: TextureOptions,
    existing: Option<Existing>,
) -> Result<Upload, UploadError> {
    let Some([x, y]) = pos else {
        return Ok(Upload::Create);
    };
    match existing {
        None => Err(UploadError::Missing),
        Some(Existing::Native) => Err(UploadError::Native),
        Some(Existing::Managed(old)) => Ok(Upload::Patch {
            origin: [x as u32, y as u32],
            rebind: old != options,
        }),
    }
}

/// The texture flags the shader reads for a sampler: bit 0 is [`TEX_FLAG_NEAREST`], bits 1
/// and up are one of the `WRAP_MODE_*` values. Also the index of the flag buffer.
pub(super) fn texture_flags(nearest: bool, wrap_mode: u32) -> usize {
    let nearest = if nearest { TEX_FLAG_NEAREST } else { 0 };
    (nearest | (wrap_mode << 1)) as usize
}

fn wrap_mode_flag(wrap_mode: TextureWrapMode) -> u32 {
    match wrap_mode {
        TextureWrapMode::ClampToEdge => WRAP_MODE_CLAMP_TO_EDGE,
        TextureWrapMode::Repeat => WRAP_MODE_REPEAT,
        TextureWrapMode::MirroredRepeat => WRAP_MODE_MIRRORED_REPEAT,
    }
}

fn filter_mode(filter: TextureFilter) -> wgpu::FilterMode {
    match filter {
        TextureFilter::Nearest => wgpu::FilterMode::Nearest,
        TextureFilter::Linear => wgpu::FilterMode::Linear,
    }
}

fn address_mode(wrap_mode: TextureWrapMode) -> wgpu::AddressMode {
    match wrap_mode {
        TextureWrapMode::ClampToEdge => wgpu::AddressMode::ClampToEdge,
        TextureWrapMode::Repeat => wgpu::AddressMode::Repeat,
        TextureWrapMode::MirroredRepeat => wgpu::AddressMode::MirrorRepeat,
    }
}

/// The textures of the painter, the samplers they share and the next free id for a texture
/// of the editor.
#[derive(Default)]
pub(super) struct Textures {
    entries: HashMap<TextureId, Entry>,
    samplers: HashMap<TextureOptions, wgpu::Sampler>,
    next_native_id: u64,
}

impl Textures {
    /// The bind group of the texture `id`, if there is one.
    pub fn bind_group(&self, id: TextureId) -> Option<&wgpu::BindGroup> {
        self.entries.get(&id).map(|entry| &entry.bind_group)
    }

    fn existing(&self, id: TextureId) -> Option<Existing> {
        self.entries.get(&id).map(|entry| match entry.options {
            Some(options) => Existing::Managed(options),
            None => Existing::Native,
        })
    }

    /// Applies one change of a managed texture.
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &Pipeline,
        id: TextureId,
        delta: &ImageDelta,
    ) {
        let upload = match plan_upload(delta.pos, delta.options, self.existing(id)) {
            Ok(upload) => upload,
            Err(err) => {
                log::warn!("Ignoring an update of egui texture {id:?}: {err:?}");
                return;
            }
        };
        let [width, height] = delta.image.resolution().map(|side| side as u32);
        let (texture, origin, old_bind_group) = match upload {
            Upload::Create => (create_texture(device, id, width, height), [0, 0], None),
            Upload::Patch { origin, rebind } => {
                let entry = self
                    .entries
                    .remove(&id)
                    .expect("the plan found the texture");
                let texture = entry.texture.expect("the plan found a managed texture");
                (texture, origin, (!rebind).then_some(entry.bind_group))
            }
        };
        write_pixels(queue, &texture, origin, delta);
        let bind_group = old_bind_group
            .unwrap_or_else(|| self.managed_bind_group(device, pipeline, &texture, delta.options));
        let entry = Entry {
            texture: Some(texture),
            bind_group,
            options: Some(delta.options),
        };
        self.entries.insert(id, entry);
    }

    fn managed_bind_group(
        &mut self,
        device: &wgpu::Device,
        pipeline: &Pipeline,
        texture: &wgpu::Texture,
        options: TextureOptions,
    ) -> wgpu::BindGroup {
        let sampler = self
            .samplers
            .entry(options)
            .or_insert_with(|| create_sampler(device, options));
        let nearest = options.magnification == TextureFilter::Nearest;
        let flags = texture_flags(nearest, wrap_mode_flag(options.wrap_mode));
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        pipeline.texture_bind_group(device, &view, sampler, flags)
    }

    /// Removes the texture `id`. A texture of the editor is only forgotten, not destroyed.
    pub fn free(&mut self, id: TextureId) {
        let texture = self.entries.remove(&id).and_then(|entry| entry.texture);
        if let Some(texture) = texture {
            texture.destroy();
        }
    }

    /// Gives `view` an id that meshes can use, sampled with `filter` and clamped to the edge.
    pub fn register_native(
        &mut self,
        device: &wgpu::Device,
        pipeline: &Pipeline,
        view: &wgpu::TextureView,
        filter: wgpu::FilterMode,
    ) -> TextureId {
        let id = TextureId::User(self.next_native_id);
        self.next_native_id += 1;
        self.insert_native(device, pipeline, view, filter, id);
        id
    }

    /// Lets the id `id`, which [`Self::register_native`] gave, stand for `view` from now on.
    pub fn update_native(
        &mut self,
        device: &wgpu::Device,
        pipeline: &Pipeline,
        view: &wgpu::TextureView,
        filter: wgpu::FilterMode,
        id: TextureId,
    ) {
        if self.existing(id) != Some(Existing::Native) {
            log::warn!("Ignoring an update of {id:?}: it is not a registered texture");
            return;
        }
        self.insert_native(device, pipeline, view, filter, id);
    }

    fn insert_native(
        &mut self,
        device: &wgpu::Device,
        pipeline: &Pipeline,
        view: &wgpu::TextureView,
        filter: wgpu::FilterMode,
        id: TextureId,
    ) {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("egui native texture"),
            mag_filter: filter,
            min_filter: filter,
            ..Default::default()
        });
        let nearest = filter == wgpu::FilterMode::Nearest;
        let flags = texture_flags(nearest, WRAP_MODE_CLAMP_TO_EDGE);
        let bind_group = pipeline.texture_bind_group(device, view, &sampler, flags);
        let entry = Entry {
            texture: None,
            bind_group,
            options: None,
        };
        self.entries.insert(id, entry);
    }
}

fn create_texture(device: &wgpu::Device, id: TextureId, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&format!("egui texture {id:?}")),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // egui's colours are sRGB values; the shader works on them as they are stored.
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn write_pixels(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    origin: [u32; 2],
    delta: &ImageDelta,
) {
    let egui::ImageData::Color(image) = &delta.image;
    let [width, height] = image.resolution().map(|side| side as u32);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: origin[0],
                y: origin[1],
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(image.pixels()),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

fn create_sampler(device: &wgpu::Device, options: TextureOptions) -> wgpu::Sampler {
    let address_mode = address_mode(options.wrap_mode);
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("egui sampler"),
        mag_filter: filter_mode(options.magnification),
        min_filter: filter_mode(options.minification),
        address_mode_u: address_mode,
        address_mode_v: address_mode,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_delta_creates_the_texture_whether_or_not_it_exists() {
        let options = TextureOptions::LINEAR;
        assert_eq!(plan_upload(None, options, None), Ok(Upload::Create));
        let managed = Some(Existing::Managed(TextureOptions::NEAREST));
        assert_eq!(plan_upload(None, options, managed), Ok(Upload::Create));
    }

    #[test]
    fn a_partial_delta_patches_at_its_position_and_keeps_the_bind_group() {
        let options = TextureOptions::LINEAR;
        let plan = plan_upload(Some([3, 7]), options, Some(Existing::Managed(options)));
        assert_eq!(
            plan,
            Ok(Upload::Patch {
                origin: [3, 7],
                rebind: false,
            })
        );
    }

    #[test]
    fn a_partial_delta_with_new_options_makes_a_new_bind_group() {
        let existing = Some(Existing::Managed(TextureOptions::NEAREST));
        let plan = plan_upload(Some([0, 0]), TextureOptions::LINEAR, existing);
        assert_eq!(
            plan,
            Ok(Upload::Patch {
                origin: [0, 0],
                rebind: true,
            })
        );
    }

    #[test]
    fn a_partial_delta_needs_a_managed_texture() {
        let options = TextureOptions::LINEAR;
        assert_eq!(
            plan_upload(Some([1, 1]), options, None),
            Err(UploadError::Missing)
        );
        assert_eq!(
            plan_upload(Some([1, 1]), options, Some(Existing::Native)),
            Err(UploadError::Native)
        );
    }

    #[test]
    fn texture_flags_pack_the_filter_and_the_wrap_mode() {
        assert_eq!(texture_flags(false, WRAP_MODE_CLAMP_TO_EDGE), 0);
        assert_eq!(texture_flags(true, WRAP_MODE_CLAMP_TO_EDGE), 1);
        assert_eq!(texture_flags(false, WRAP_MODE_REPEAT), 2);
        assert_eq!(texture_flags(true, WRAP_MODE_MIRRORED_REPEAT), 5);
        let largest = texture_flags(true, wrap_mode_flag(TextureWrapMode::MirroredRepeat));
        assert_eq!(largest, TEXTURE_FLAG_COUNT - 1);
    }
}
