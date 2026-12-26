//! The GPU driver in the test programs that draw.

use std::sync::Once;

use vibe_engine::render::HeadlessRenderer;

/// Keeps the GPU driver loaded until this test program ends. Every test calls it before it
/// opens the GPU.
///
/// The Vulkan loader loads the driver with the first instance and unloads it with the last.
/// `cargo test` runs the tests in threads of one process, and that process could crash when
/// tests opened and closed their instances at the same time (#523). While one instance stays
/// open, the driver is not unloaded.
pub fn keep_driver_loaded() {
    static DRIVER: Once = Once::new();
    DRIVER.call_once(|| {
        let instance = vibe_engine::renderer::RenderContext::instance();
        // Never dropped. Its type is not named, so that a test program of a crate that does
        // not depend on `wgpu` can use this file.
        std::mem::forget(instance.unwrap_or_else(|error| panic!("{error}")));
    });
}

/// The renderer that `make` gives, or `None` when the machine has no GPU, which ends the test
/// early.
///
/// # Panics
///
/// Panics when there is no GPU and `VIBE_REQUIRE_GPU` is set, as in CI, and when the renderer
/// cannot be made for another reason.
pub fn open(make: impl FnOnce() -> Result<HeadlessRenderer, String>) -> Option<HeadlessRenderer> {
    keep_driver_loaded();
    match make() {
        Ok(renderer) => Some(renderer),
        Err(err) if err.contains("adapter") && std::env::var_os("VIBE_REQUIRE_GPU").is_none() => {
            eprintln!("skipped: {err}");
            None
        }
        Err(err) => panic!("cannot create renderer: {err}"),
    }
}
