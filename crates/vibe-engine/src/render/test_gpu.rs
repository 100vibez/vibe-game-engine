//! The GPU of the unit tests of this crate that draw without a window.

use vibe_renderer::{RenderContext, RenderError};

/// A context without a window, for a test. `None` when the machine has no GPU, which ends
/// the test early.
///
/// # Panics
///
/// Panics when there is no GPU and `VIBE_REQUIRE_GPU` is set, as in CI, and when a GPU that
/// is there cannot be used.
pub(super) fn headless(width: u32, height: u32) -> Option<RenderContext> {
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
