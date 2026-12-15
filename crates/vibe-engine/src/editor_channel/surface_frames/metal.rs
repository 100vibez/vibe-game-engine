//! Makes an IOSurface a texture of a `wgpu` device of Metal: an `MTLTexture` made by
//! `newTextureWithDescriptor:iosurface:plane:`, wrapped with
//! `wgpu_hal::metal::Device::texture_from_raw` (ADR-0076, "What `wgpu` 31 offers"), through
//! the types of `objc2` and `objc2-metal` (ADR-0112).

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLDevice, MTLPixelFormat, MTLTexture, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage,
};
use wgpu::hal::api::Metal;

use super::surface::Surface;
use crate::editor_channel::FRAME_FORMAT;

/// Who uses a texture: the game draws into it, the editor shows it.
#[derive(Clone, Copy)]
pub(super) enum Use {
    Draw,
    Show,
}

impl Use {
    fn metal(self) -> MTLTextureUsage {
        match self {
            Self::Draw => MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead,
            // A view of `Rgba8Unorm` is made of it, for egui.
            Self::Show => MTLTextureUsage::ShaderRead | MTLTextureUsage::PixelFormatView,
        }
    }

    fn wgpu(self) -> wgpu::TextureUsages {
        match self {
            Self::Draw => wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            Self::Show => wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        }
    }
}

/// What `with` gives for the Metal device of `device`, if its backend is Metal.
fn with_metal<T>(
    device: &wgpu::Device,
    with: impl FnOnce(&ProtocolObject<dyn MTLDevice>) -> T,
) -> Option<T> {
    // SAFETY: the device of the backend is only read while the guard lives, and no handle
    // of it is kept.
    let hal = unsafe { device.as_hal::<Metal>() }?;
    Some(with(hal.raw_device()))
}

/// The registry id of the GPU of `device`, the same in every process (`MTLDevice.registryID`),
/// when its backend is Metal.
pub(in crate::editor_channel) fn registry_id(device: &wgpu::Device) -> Option<u64> {
    with_metal(device, |metal| metal.registryID())
}

/// Makes `surface` a texture of `device`, for `usage`. The texture keeps the surface.
pub(super) fn texture(
    device: &wgpu::Device,
    surface: &Surface,
    usage: Use,
) -> Result<wgpu::Texture, String> {
    let (width, height) = surface.size();
    let raw = with_metal(device, |metal| new_texture(metal, surface, usage))
        .ok_or("the GPU's backend is not Metal")?
        .ok_or("Metal made no texture of the IOSurface")?;
    let copy_size = wgpu::hal::CopyExtent {
        width,
        height,
        depth: 1,
    };
    // SAFETY: the texture is an `MTLTexture` of 2D, of `FRAME_FORMAT`, with one layer and one
    // level, as `new_texture` described it.
    let hal_texture = unsafe {
        wgpu::hal::metal::Device::texture_from_raw(
            raw,
            FRAME_FORMAT,
            MTLTextureType::Type2D,
            1,
            1,
            copy_size,
            None,
        )
    };
    let descriptor = descriptor(width, height, usage);
    // SAFETY: the texture was made on this device's `MTLDevice`, as `descriptor` describes it.
    // Its contents are defined: the game's frame, or new memory of the system, which is zero.
    Ok(unsafe {
        device.create_texture_from_hal::<Metal>(
            hal_texture,
            &descriptor,
            wgpu::TextureUses::UNINITIALIZED,
            true,
        )
    })
}

/// A new `MTLTexture` of `metal` over `surface`, for `usage`.
fn new_texture(
    metal: &ProtocolObject<dyn MTLDevice>,
    surface: &Surface,
    usage: Use,
) -> Option<Retained<ProtocolObject<dyn MTLTexture>>> {
    let (width, height) = surface.size();
    let descriptor = MTLTextureDescriptor::new();
    descriptor.setTextureType(MTLTextureType::Type2D);
    descriptor.setPixelFormat(MTLPixelFormat::RGBA8Unorm_sRGB);
    descriptor.setUsage(usage.metal());
    // SAFETY: the size is that of the surface, which the system made, so Metal accepts it.
    unsafe {
        descriptor.setWidth(width as usize);
        descriptor.setHeight(height as usize);
    }
    // SAFETY: `newTextureWithDescriptor:iosurface:plane:` of `MTLDevice` takes a descriptor,
    // an `IOSurfaceRef` and an `NSUInteger`, and gives a new texture or nil. The surface has
    // one plane, 0, of the size and the 4 bytes a pixel that the descriptor says.
    // `objc2-metal` has the method only with its feature `objc2-io-surface`, which would add
    // an edge to its entry in `Cargo.lock` (issue #903).
    unsafe {
        msg_send![
            metal,
            newTextureWithDescriptor: &*descriptor,
            iosurface: surface.surface(),
            plane: 0usize
        ]
    }
}

/// The descriptor of a texture of the frames at `width` × `height`.
fn descriptor(width: u32, height: u32, usage: Use) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some("Frame of the Game, IOSurface"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FRAME_FORMAT,
        usage: usage.wgpu(),
        view_formats: match usage {
            Use::Draw => &[],
            Use::Show => &[wgpu::TextureFormat::Rgba8Unorm],
        },
        texture_binding_view_dimension: None,
    }
}
