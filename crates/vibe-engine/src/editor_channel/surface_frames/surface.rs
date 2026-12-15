//! An IOSurface: memory of the system that a texture of Metal can use in place of its own,
//! and that another process opens by a Mach port (`IOSurfaceRef.h`). The functions are those
//! of the system's C interface, declared here: the crates that wrap them are in `Cargo.lock`
//! only through `wgpu-hal`, not as dependencies of this crate (ADR-0112).

use std::ffi::c_void;
use std::ptr::NonNull;

/// An object of Core Foundation, by its pointer.
type CfRef = *const c_void;

/// The type of a `CFNumber` of 32 bits with a sign, `kCFNumberSInt32Type`.
const CF_NUMBER_SINT32: isize = 3;

/// The pixel format of the surfaces, `'RGBA'`: 8 bits of red, green, blue and alpha.
const PIXEL_FORMAT_RGBA: i32 = i32::from_be_bytes(*b"RGBA");

/// The bytes of a pixel of the surfaces.
const BYTES_PER_PIXEL: usize = 4;

/// A static of a framework, of which only the address is used.
#[repr(C)]
struct Opaque {
    _private: [u8; 0],
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFTypeDictionaryKeyCallBacks: Opaque;
    static kCFTypeDictionaryValueCallBacks: Opaque;
    fn CFDictionaryCreateMutable(
        allocator: CfRef,
        capacity: isize,
        key_callbacks: *const Opaque,
        value_callbacks: *const Opaque,
    ) -> *mut c_void;
    fn CFDictionarySetValue(dictionary: *mut c_void, key: CfRef, value: CfRef);
    fn CFNumberCreate(allocator: CfRef, kind: isize, value: *const c_void) -> CfRef;
    fn CFRelease(object: CfRef);
}

#[link(name = "IOSurface", kind = "framework")]
extern "C" {
    static kIOSurfaceWidth: CfRef;
    static kIOSurfaceHeight: CfRef;
    static kIOSurfaceBytesPerElement: CfRef;
    static kIOSurfaceBytesPerRow: CfRef;
    static kIOSurfacePixelFormat: CfRef;
    fn IOSurfaceCreate(properties: CfRef) -> *mut c_void;
    fn IOSurfaceCreateMachPort(surface: *mut c_void) -> u32;
    fn IOSurfaceLookupFromMachPort(port: u32) -> *mut c_void;
    fn IOSurfaceAlignProperty(property: CfRef, value: usize) -> usize;
    fn IOSurfaceGetWidth(surface: *mut c_void) -> usize;
    fn IOSurfaceGetHeight(surface: *mut c_void) -> usize;
}

/// An IOSurface that this process holds a reference to; dropping it gives the reference back.
pub(super) struct Surface(NonNull<c_void>);

// SAFETY: an IOSurface is an object of Core Foundation whose reference counting is thread
// safe, and this type only reads it and passes it to Metal, which may use it on any thread.
unsafe impl Send for Surface {}
// SAFETY: as above; no method changes the surface through a shared reference.
unsafe impl Sync for Surface {}

impl Surface {
    /// A new surface of `width` × `height` pixels of 8 bits for each of red, green, blue and
    /// alpha, rows aligned as the system wants them.
    pub(super) fn new(width: u32, height: u32) -> Result<Self, String> {
        let dictionary = Properties::new()?;
        // SAFETY: the keys are constants of the framework, valid for the life of the process.
        let (width_key, height_key, element_key, row_key, format_key) = unsafe {
            (
                kIOSurfaceWidth,
                kIOSurfaceHeight,
                kIOSurfaceBytesPerElement,
                kIOSurfaceBytesPerRow,
                kIOSurfacePixelFormat,
            )
        };
        let row = width as usize * BYTES_PER_PIXEL;
        // SAFETY: the key is a constant of the framework; the function only computes a size.
        let row = unsafe { IOSurfaceAlignProperty(row_key, row) };
        let row = i32::try_from(row).map_err(|_| "a row of the surface is too long")?;
        dictionary.set(width_key, width as i32)?;
        dictionary.set(height_key, height as i32)?;
        dictionary.set(element_key, BYTES_PER_PIXEL as i32)?;
        dictionary.set(row_key, row)?;
        dictionary.set(format_key, PIXEL_FORMAT_RGBA)?;
        // SAFETY: the dictionary is a valid `CFDictionary` of the properties of a surface; the
        // surface that it returns is new, with one reference for this process.
        let surface = unsafe { IOSurfaceCreate(dictionary.0.as_ptr()) };
        NonNull::new(surface)
            .map(Self)
            .ok_or_else(|| format!("the system made no IOSurface of {width} × {height}"))
    }

    /// The surface that a send right of a Mach port names, which another process made with
    /// [`Surface::mach_port`]. The right stays with the caller.
    pub(super) fn from_mach_port(port: u32) -> Result<Self, String> {
        // SAFETY: the function checks the port: a port that names no surface gives null. A
        // surface that it gives has one reference for this process.
        let surface = unsafe { IOSurfaceLookupFromMachPort(port) };
        NonNull::new(surface)
            .map(Self)
            .ok_or_else(|| "the port names no IOSurface".to_owned())
    }

    /// A new send right of a Mach port that names the surface, for another process. The
    /// right belongs to the caller, who moves it to the other process.
    pub(super) fn mach_port(&self) -> Result<u32, String> {
        // SAFETY: the surface is valid while `self` holds its reference.
        let port = unsafe { IOSurfaceCreateMachPort(self.0.as_ptr()) };
        if port == 0 {
            return Err("the system made no Mach port for the IOSurface".to_owned());
        }
        Ok(port)
    }

    /// The width and height of the surface, in pixels.
    pub(super) fn size(&self) -> (u32, u32) {
        // SAFETY: the surface is valid while `self` holds its reference.
        let (width, height) = unsafe {
            (
                IOSurfaceGetWidth(self.0.as_ptr()),
                IOSurfaceGetHeight(self.0.as_ptr()),
            )
        };
        (width as u32, height as u32)
    }

    /// The surface's pointer, an `IOSurfaceRef`, valid while `self` lives.
    pub(super) fn as_ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: `self` holds one reference to the surface, which it gives back once.
        unsafe { CFRelease(self.0.as_ptr()) };
    }
}

/// A mutable `CFDictionary` of the properties of a new surface.
struct Properties(NonNull<c_void>);

impl Properties {
    fn new() -> Result<Self, String> {
        // SAFETY: the callbacks are the framework's own for objects of Core Foundation, which
        // the dictionary retains and releases; null is the default allocator.
        let dictionary = unsafe {
            CFDictionaryCreateMutable(
                std::ptr::null(),
                0,
                &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks,
            )
        };
        NonNull::new(dictionary)
            .map(Self)
            .ok_or_else(|| "no dictionary for the IOSurface".to_owned())
    }

    /// Sets `key` to the number `value`.
    fn set(&self, key: CfRef, value: i32) -> Result<(), String> {
        // SAFETY: `value` is an `i32`, as the type of the number says; the number is new.
        let number = unsafe {
            CFNumberCreate(
                std::ptr::null(),
                CF_NUMBER_SINT32,
                (&raw const value).cast(),
            )
        };
        if number.is_null() {
            return Err("no number for the IOSurface".to_owned());
        }
        // SAFETY: the dictionary and the number are valid; the dictionary retains the key and
        // the number, so this function's reference to the number is given back after.
        unsafe {
            CFDictionarySetValue(self.0.as_ptr(), key, number);
            CFRelease(number);
        }
        Ok(())
    }
}

impl Drop for Properties {
    fn drop(&mut self) {
        // SAFETY: the dictionary was created with one reference, which is given back once.
        unsafe { CFRelease(self.0.as_ptr()) };
    }
}
