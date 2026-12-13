//! The GPU of the unit tests of this crate that draw without a window.

use std::sync::OnceLock;

use vibe_renderer::{RenderContext, RenderError};

/// Keeps the GPU driver loaded until this test program ends. Every test calls it before it
/// opens the GPU.
///
/// The Vulkan loader loads the driver with the first instance and unloads it with the last.
/// `cargo test` runs the tests in threads of one process, and that process could crash when
/// tests opened and closed their instances at the same time (#523). While one instance stays
/// open, the driver is not unloaded.
pub(super) fn keep_driver_loaded() {
    static DRIVER: OnceLock<wgpu::Instance> = OnceLock::new();
    DRIVER.get_or_init(|| {
        wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all().with_env(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
    });
}

/// A context without a window, for a test. `None` when the machine has no GPU, which ends
/// the test early.
///
/// # Panics
///
/// Panics when there is no GPU and `VIBE_REQUIRE_GPU` is set, as in CI, and when a GPU that
/// is there cannot be used.
pub(super) fn headless(width: u32, height: u32) -> Option<RenderContext> {
    keep_driver_loaded();
    let error = match pollster::block_on(RenderContext::new_headless(width, height)) {
        Ok(context) => return Some(context),
        Err(error) => error,
    };
    let is_missing = matches!(error, RenderError::RequestAdapterError);
    let is_required = std::env::var_os("VIBE_REQUIRE_GPU").is_some();
    assert!(is_missing && !is_required, "no GPU for the test: {error}");
    eprintln!("skipped: {error}");
    None
}
