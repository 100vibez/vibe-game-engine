//! The GPU driver in the unit tests of this crate.

use std::sync::OnceLock;

/// Keeps the GPU driver loaded until this test program ends. Every test calls it before it
/// opens the GPU.
///
/// The Vulkan loader loads the driver with the first instance and unloads it with the last.
/// `cargo test` runs the tests in threads of one process, and that process could crash when
/// tests opened and closed their instances at the same time (#523). While one instance stays
/// open, the driver is not unloaded.
pub(crate) fn keep_driver_loaded() {
    static DRIVER: OnceLock<wgpu::Instance> = OnceLock::new();
    DRIVER.get_or_init(|| {
        wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all().with_env(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
    });
}
