//! Makes an IOSurface a texture of a `wgpu` device of Metal: an `MTLTexture` made by
//! `newTextureWithDescriptor:iosurface:plane:`, wrapped with
//! `wgpu_hal::metal::Device::texture_from_raw` (ADR-0076, "What `wgpu` 31 offers").
//!
//! The messages of Objective-C are sent through the runtime's C interface, declared here: the
//! crates that wrap Metal are in `Cargo.lock` only through `wgpu-hal`, not as dependencies of
//! this crate (ADR-0112). The types of those crates that `texture_from_raw` takes are reached
//! by inference, as the pointer and the number that they are.

use std::ffi::{c_char, c_void, CStr};
use std::ptr::NonNull;

use wgpu::hal::api::Metal;

use super::surface::Surface;
use crate::editor_channel::FRAME_FORMAT;

/// `MTLPixelFormatRGBA8Unorm_sRGB`, the format of the frames.
const PIXEL_FORMAT: usize = 71;
/// `MTLTextureType2D`.
const TEXTURE_2D: usize = 2;
/// `MTLTextureUsageShaderRead`.
const USAGE_SHADER_READ: usize = 0x1;
/// `MTLTextureUsageRenderTarget`.
const USAGE_RENDER_TARGET: usize = 0x4;
/// `MTLTextureUsagePixelFormatView`: a view of `Rgba8Unorm` can be made of the texture.
const USAGE_PIXEL_FORMAT_VIEW: usize = 0x10;

/// An object of Objective-C, by its pointer.
type Object = *mut c_void;
/// A selector of Objective-C.
type Selector = *const c_void;

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Object;
    fn sel_registerName(name: *const c_char) -> Selector;
    fn objc_msgSend();
    fn objc_release(object: Object);
}

/// Who uses a texture: the game draws into it, the editor shows it.
#[derive(Clone, Copy)]
pub(super) enum Use {
    Draw,
    Show,
}

impl Use {
    fn metal(self) -> usize {
        match self {
            Self::Draw => USAGE_RENDER_TARGET | USAGE_SHADER_READ,
            Self::Show => USAGE_SHADER_READ | USAGE_PIXEL_FORMAT_VIEW,
        }
    }

    fn wgpu(self) -> wgpu::TextureUsages {
        match self {
            Self::Draw => wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            Self::Show => wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        }
    }
}

/// Sends the message `selector` without arguments to `receiver`, and gives the answer of the
/// type `R`.
///
/// # Safety
///
/// `receiver` is a valid object that answers `selector`, whose method takes no argument and
/// gives `R`, as the types of C say.
unsafe fn send0<R>(receiver: Object, selector: &CStr) -> R {
    // SAFETY: `objc_msgSend` is called with the signature of the method, as the runtime
    // requires; the caller vouches for it.
    unsafe {
        let method: unsafe extern "C" fn(Object, Selector) -> R =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        method(receiver, sel_registerName(selector.as_ptr()))
    }
}

/// Sends the message `selector` with one `NSUInteger` to `receiver`, which gives nothing.
///
/// # Safety
///
/// `receiver` is a valid object that answers `selector`, whose method takes one
/// `NSUInteger` and gives nothing.
unsafe fn send_number(receiver: Object, selector: &CStr, number: usize) {
    // SAFETY: as in `send0`.
    unsafe {
        let method: unsafe extern "C" fn(Object, Selector, usize) =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        method(receiver, sel_registerName(selector.as_ptr()), number);
    }
}

/// The Metal device of `device`, if its backend is Metal, by its pointer, and what `with`
/// gives for it.
fn with_metal<T>(device: &wgpu::Device, with: impl FnOnce(Object) -> T) -> Option<T> {
    // SAFETY: the device of the backend is only read while the guard lives.
    let hal = unsafe { device.as_hal::<Metal>() }?;
    let raw = std::ptr::from_ref(&**hal.raw_device());
    Some(with(raw.cast_mut().cast()))
}

/// The registry id of the GPU of `device`, the same in every process (`MTLDevice.registryID`),
/// when its backend is Metal.
pub(in crate::editor_channel) fn registry_id(device: &wgpu::Device) -> Option<u64> {
    // SAFETY: an `MTLDevice` answers `registryID` with an `uint64_t`.
    with_metal(device, |metal| unsafe {
        send0::<u64>(metal, c"registryID")
    })
}

/// Makes `surface` a texture of `device`, for `usage`. The texture keeps the surface.
pub(super) fn texture(
    device: &wgpu::Device,
    surface: &Surface,
    usage: Use,
) -> Result<wgpu::Texture, String> {
    let (width, height) = surface.size();
    let raw = with_metal(device, |metal| new_texture(metal, surface, usage))
        .ok_or("the GPU's backend is not Metal")??;
    let copy_size = wgpu::hal::CopyExtent {
        width,
        height,
        depth: 1,
    };
    // SAFETY: `raw` holds one reference to a new `MTLTexture`, which `texture_from_raw` owns
    // from now on; the type that it takes, `Retained<ProtocolObject<dyn MTLTexture>>` of
    // `objc2`, is `#[repr(transparent)]` over the pointer to the object. The texture is of
    // `FRAME_FORMAT`, 2D, with one layer and one level, as the descriptor said.
    let hal_texture = unsafe {
        wgpu::hal::metal::Device::texture_from_raw(
            same_layout(raw),
            FRAME_FORMAT,
            same_layout(TEXTURE_2D),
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

/// A new `MTLTexture` of `metal` over `surface`, holding one reference.
fn new_texture(metal: Object, surface: &Surface, usage: Use) -> Result<NonNull<c_void>, String> {
    let (width, height) = surface.size();
    // SAFETY: the class is Metal's, which `wgpu-hal` links; `alloc` and `init` make a new
    // descriptor with one reference, and its setters take an `NSUInteger`.
    let texture = unsafe {
        let class = objc_getClass(c"MTLTextureDescriptor".as_ptr());
        let descriptor: Object = send0(send0::<Object>(class, c"alloc"), c"init");
        if descriptor.is_null() {
            return Err("no texture descriptor of Metal".to_owned());
        }
        send_number(descriptor, c"setTextureType:", TEXTURE_2D);
        send_number(descriptor, c"setPixelFormat:", PIXEL_FORMAT);
        send_number(descriptor, c"setWidth:", width as usize);
        send_number(descriptor, c"setHeight:", height as usize);
        send_number(descriptor, c"setUsage:", usage.metal());
        let texture = new_texture_with(metal, descriptor, surface);
        objc_release(descriptor);
        texture
    };
    NonNull::new(texture).ok_or_else(|| "Metal made no texture of the IOSurface".to_owned())
}

/// `[metal newTextureWithDescriptor:descriptor iosurface:surface plane:0]`.
///
/// # Safety
///
/// `metal` is an `MTLDevice` and `descriptor` an `MTLTextureDescriptor`.
unsafe fn new_texture_with(metal: Object, descriptor: Object, surface: &Surface) -> Object {
    // SAFETY: the method takes an object, an `IOSurfaceRef` and an `NSUInteger`, and gives a
    // new texture with one reference, or null; the caller vouches for the objects.
    unsafe {
        let method: unsafe extern "C" fn(Object, Selector, Object, *mut c_void, usize) -> Object =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let selector = sel_registerName(c"newTextureWithDescriptor:iosurface:plane:".as_ptr());
        method(metal, selector, descriptor, surface.as_ptr(), 0)
    }
}

/// `value` as the type `T` that the caller wants, which has the same layout.
///
/// # Safety
///
/// `T` is `#[repr(transparent)]` over the type of `value`, and `value` is a valid `T`.
unsafe fn same_layout<T, V>(value: V) -> T {
    const { assert!(std::mem::size_of::<T>() == std::mem::size_of::<V>()) };
    let value = std::mem::ManuallyDrop::new(value);
    // SAFETY: the sizes are equal, and the caller vouches for the layout.
    unsafe { std::mem::transmute_copy(&*value) }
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
