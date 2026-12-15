//! An IOSurface: memory of the system that a texture of Metal can use in place of its own,
//! and that another process opens by a Mach port (`IOSurfaceRef.h`), through the types of
//! `objc2-io-surface` and `objc2-core-foundation` (ADR-0112).

use std::ptr::NonNull;

use mach2::port::mach_port_t;
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString};
use objc2_io_surface::{
    kIOSurfaceBytesPerElement, kIOSurfaceBytesPerRow, kIOSurfaceHeight, kIOSurfacePixelFormat,
    kIOSurfaceWidth, IOSurfaceRef,
};

/// The pixel format of the surfaces, `'RGBA'`: 8 bits of red, green, blue and alpha.
const PIXEL_FORMAT_RGBA: i32 = i32::from_be_bytes(*b"RGBA");

/// The bytes of a pixel of the surfaces.
const BYTES_PER_PIXEL: usize = 4;

// The two functions of Mach ports. `objc2-io-surface` has them only with its feature `libc`,
// which would add an edge to the entry of `objc2-io-surface` in `Cargo.lock` (issue #903).
#[link(name = "IOSurface", kind = "framework")]
extern "C" {
    fn IOSurfaceCreateMachPort(surface: &IOSurfaceRef) -> mach_port_t;
    fn IOSurfaceLookupFromMachPort(port: mach_port_t) -> Option<NonNull<IOSurfaceRef>>;
}

/// An IOSurface that this process holds a reference to.
pub(super) struct Surface(CFRetained<IOSurfaceRef>);

// SAFETY: an IOSurface is an object of Core Foundation whose reference counting is thread
// safe; this type only reads its size, makes ports of it and passes it to Metal, which may
// use it on any thread.
unsafe impl Send for Surface {}
// SAFETY: as above; no method changes the surface.
unsafe impl Sync for Surface {}

impl Surface {
    /// A new surface of `width` × `height` pixels of 8 bits for each of red, green, blue and
    /// alpha, rows aligned as the system wants them.
    pub(super) fn new(width: u32, height: u32) -> Result<Self, String> {
        // SAFETY: the keys are constants of the framework, valid for the life of the process.
        let keys: [&CFString; 5] = unsafe {
            [
                kIOSurfaceWidth,
                kIOSurfaceHeight,
                kIOSurfaceBytesPerElement,
                kIOSurfaceBytesPerRow,
                kIOSurfacePixelFormat,
            ]
        };
        let row = IOSurfaceRef::align_property(keys[3], width as usize * BYTES_PER_PIXEL);
        let row = i32::try_from(row).map_err(|_| "a row of the surface is too long")?;
        let numbers = [
            width as i32,
            height as i32,
            BYTES_PER_PIXEL as i32,
            row,
            PIXEL_FORMAT_RGBA,
        ]
        .map(CFNumber::new_i32);
        let values: Vec<&CFNumber> = numbers.iter().map(|number| &**number).collect();
        let properties = CFDictionary::from_slices(&keys, &values);
        // SAFETY: the dictionary's keys are strings and its values numbers, as
        // `IOSurfaceCreate` reads them.
        let surface = unsafe { IOSurfaceRef::new(properties.as_opaque()) };
        surface
            .map(Self)
            .ok_or_else(|| format!("the system made no IOSurface of {width} × {height}"))
    }

    /// The surface that a send right of a Mach port names, which another process made with
    /// [`Surface::mach_port`]. The right stays with the caller.
    pub(super) fn from_mach_port(port: mach_port_t) -> Result<Self, String> {
        // SAFETY: the function checks the port, and gives null for one that names no surface.
        let surface = unsafe { IOSurfaceLookupFromMachPort(port) };
        let surface = surface.ok_or("the port names no IOSurface")?;
        // SAFETY: the surface has one reference for this process (`CF_RETURNS_RETAINED` in
        // `IOSurfaceRef.h`), which `CFRetained` gives back when it is dropped.
        Ok(Self(unsafe { CFRetained::from_raw(surface) }))
    }

    /// A new send right of a Mach port that names the surface, for another process. The
    /// right belongs to the caller, who moves it to the other process.
    pub(super) fn mach_port(&self) -> Result<mach_port_t, String> {
        // SAFETY: the surface is valid while `self` holds its reference.
        let port = unsafe { IOSurfaceCreateMachPort(&self.0) };
        if port == 0 {
            return Err("the system made no Mach port for the IOSurface".to_owned());
        }
        Ok(port)
    }

    /// The width and height of the surface, in pixels.
    pub(super) fn size(&self) -> (u32, u32) {
        (self.0.width() as u32, self.0.height() as u32)
    }

    /// The surface.
    pub(super) fn surface(&self) -> &IOSurfaceRef {
        &self.0
    }
}
