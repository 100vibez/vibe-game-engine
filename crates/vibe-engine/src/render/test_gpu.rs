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
pub(crate) fn keep_driver_loaded() {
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
pub(crate) fn headless(width: u32, height: u32) -> Option<RenderContext> {
    keep_driver_loaded();
    let error = match pollster::block_on(RenderContext::new_headless(width, height)) {
        Ok(context) => return Some(context),
        Err(error) => error,
    };
    let is_missing = matches!(error, RenderError::RequestAdapterError(_));
    let is_required = std::env::var_os("VIBE_REQUIRE_GPU").is_some();
    assert!(is_missing && !is_required, "no GPU for the test: {error}");
    eprintln!("skipped: {error}");
    None
}

/// A GPU that may use only a small part of its memory. `wgpu` then gives the same error as
/// when all of it is used. The first limit that leaves room for a device is taken. `None` if
/// there is no such device; whether the backend keeps to the limit is for the caller to see.
pub(super) fn limited() -> Option<(wgpu::Device, wgpu::Queue)> {
    keep_driver_loaded();
    (1..=100).find_map(|percent| {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all().with_env(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds {
                for_resource_creation: Some(percent),
                for_device_loss: None,
            },
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = pollster::block_on(instance.request_adapter(&options)).ok()?;
        let description = wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits {
                max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d,
                ..Default::default()
            },
            ..Default::default()
        };
        pollster::block_on(adapter.request_device(&description)).ok()
    })
}
