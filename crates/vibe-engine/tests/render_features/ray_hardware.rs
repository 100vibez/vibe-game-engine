//! Whether this machine can trace the shadows of lamps, for tests that need it.
use crate::gpu_driver;
use vibe_engine::renderer::rays::{RayError, RayPreference};
use vibe_engine::renderer::{RenderContext, RenderError};

/// What a run of the tests must not go without.
#[derive(Clone, Copy)]
struct Required {
    gpu: bool,
    rays: bool,
}

impl Required {
    fn of_this_run() -> Self {
        let is_set = |name| std::env::var_os(name).is_some();
        let rays = is_set("VIBE_REQUIRE_RAY_HARDWARE");
        Self {
            gpu: rays || is_set("VIBE_REQUIRE_GPU"),
            rays,
        }
    }

    /// Whether a test may be left out for this reason. Only a machine without the hardware is
    /// one, and only where the run does not ask for it.
    fn lets_out(self, error: &RenderError) -> bool {
        match error {
            RenderError::Ray(RayError::UnsupportedHardware(_)) => !self.rays,
            RenderError::Ray(RayError::NoAdapter(_)) | RenderError::RequestAdapterError(_) => {
                !self.gpu
            }
            _ => false,
        }
    }
}

/// Whether the hardware of this machine traces rays. Says so if not.
///
/// # Panics
///
/// Panics without a GPU where `VIBE_REQUIRE_GPU` is set, without ray queries where
/// `VIBE_REQUIRE_RAY_HARDWARE` is set, which needs a GPU too, and for every other error.
pub fn is_there(test: &str) -> bool {
    gpu_driver::keep_driver_loaded();
    let rays = Some(RayPreference::Hardware);
    match pollster::block_on(RenderContext::new_headless_with_rays(8, 8, rays)) {
        Ok(_) => true,
        Err(error) if Required::of_this_run().lets_out(&error) => {
            eprintln!("{test} not run: {error}");
            false
        }
        Err(error) => panic!("{test} needs ray queries: {error}"),
    }
}

#[test]
fn a_test_with_rays_is_left_out_only_where_the_run_does_not_ask_for_them() {
    let why = || "none".to_owned();
    let no_gpu = RenderError::Ray(RayError::NoAdapter(why()));
    let no_rays = RenderError::Ray(RayError::UnsupportedHardware(why()));
    let broken = RenderError::Ray(RayError::Device(why()));
    let left_out = |gpu, rays| {
        let required = Required { gpu, rays };
        [&no_gpu, &no_rays, &broken].map(|error| required.lets_out(error))
    };
    assert_eq!(left_out(false, false), [true, true, false]);
    assert_eq!(left_out(true, false), [false, true, false]);
    assert_eq!(left_out(true, true), [false, false, false]);
}
