//! The graphics APIs that the engine draws with, and the one place that chooses among them.
//!
//! The engine draws with Vulkan, DirectX 12 and Metal, and with WebGPU in a browser. OpenGL
//! is not supported (REQ-CORE-034, issue #1268). The engine, its editor, its tools and its tests make
//! their `wgpu` instance with [`RenderContext::instance`], so that no part of them offers
//! another API.

use wgpu::Backends;

use crate::{RenderContext, RenderError};

/// What the engine draws with, as sentences for a message to a person.
pub const SUPPORTED_BACKENDS_NOTE: &str = "The engine draws with Vulkan, DirectX 12 and Metal, \
     and with WebGPU in a browser. OpenGL is not supported.";

/// The variable of `wgpu` that narrows the choice, for example `WGPU_BACKEND=vulkan`.
const VARIABLE: &str = "WGPU_BACKEND";

impl RenderContext {
    /// The `wgpu` instance that every part of the engine opens the GPU with. It offers only
    /// the APIs that the engine draws with: see [`Self::instance_descriptor`].
    ///
    /// # Errors
    ///
    /// When the variable `WGPU_BACKEND` names no API that the engine draws with.
    pub fn instance() -> Result<wgpu::Instance, RenderError> {
        Ok(wgpu::Instance::new(Self::instance_descriptor()?))
    }

    /// The description of [`Self::instance`], for a caller that sets other fields of it.
    ///
    /// The APIs are Vulkan, DirectX 12 and Metal, and WebGPU in a browser. The variable
    /// `WGPU_BACKEND` narrows the choice to those of them that it names, separated by
    /// commas. A name of another API, such as `gl`, is left out with a warning.
    ///
    /// # Errors
    ///
    /// When the variable names no API that the engine draws with.
    pub fn instance_descriptor() -> Result<wgpu::InstanceDescriptor, RenderError> {
        let asked = std::env::var(VARIABLE).ok();
        Ok(wgpu::InstanceDescriptor {
            backends: choose(asked.as_deref())?,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
    }
}

/// The APIs that the engine draws with.
const SUPPORTED: Backends = Backends::VULKAN
    .union(Backends::DX12)
    .union(Backends::METAL)
    .union(Backends::BROWSER_WEBGPU);

// REQ-CORE-034, criterion 3: a build for a browser has the code of `wgpu` for WebGPU and
// for no other API. The compiler decides it, so the check of the web target in CI fails
// when a feature of `wgpu` adds another API or takes this one away.
#[cfg(target_arch = "wasm32")]
const _: () = assert!(
    wgpu::Instance::enabled_backend_features().bits() == Backends::BROWSER_WEBGPU.bits(),
    "a build for a browser has the code of wgpu for WebGPU only"
);

/// The APIs of an instance, given what the variable asks for, if it is set.
fn choose(asked: Option<&str>) -> Result<Backends, RenderError> {
    let Some(asked) = asked.filter(|asked| !asked.trim().is_empty()) else {
        return Ok(SUPPORTED);
    };
    let named = Backends::from_comma_list(asked);
    let chosen = named & SUPPORTED;
    if chosen.is_empty() {
        return Err(RenderError::UnsupportedBackend {
            asked: asked.to_owned(),
        });
    }
    if named != chosen {
        log::warn!(
            "{VARIABLE}={asked} names more than the engine draws with: {SUPPORTED_BACKENDS_NOTE}"
        );
    }
    Ok(chosen)
}

/// The error of an instance that has no adapter at all, as on a computer without a driver
/// of a supported API. No surface can be made there either, and this error says why.
pub(crate) async fn missing_adapter(instance: &wgpu::Instance) -> Option<RenderError> {
    let any = wgpu::RequestAdapterOptions::default();
    let missing = instance.request_adapter(&any).await.err()?;
    Some(missing.into())
}

/// The tests `issue_1268_*` are those of REQ-CORE-034, criteria 1 and 2: what an instance
/// offers, and what the variable `WGPU_BACKEND` does. They keep the name of the issue that
/// they were written for.
#[cfg(test)]
mod tests {
    use super::*;

    const CHILD: &str = "VIBE_TEST_BACKEND_CHILD";

    fn assert_names_what_is_supported(message: &str) {
        for name in ["Vulkan", "DirectX 12", "Metal", "WebGPU in a browser"] {
            assert!(message.contains(name), "{name} is not named: {message}");
        }
        assert!(message.contains("OpenGL is not supported"), "{message}");
    }

    #[test]
    fn issue_1268_an_instance_offers_the_supported_apis_and_not_opengl() {
        let chosen = choose(None).expect("a choice without the variable");
        let supported =
            Backends::VULKAN | Backends::DX12 | Backends::METAL | Backends::BROWSER_WEBGPU;
        assert_eq!(chosen, supported);
        assert!(!chosen.contains(Backends::GL));
    }

    /// REQ-CORE-034, criterion 3: the program is built with the code of `wgpu` for the APIs
    /// that the engine draws with on this system, and with none for OpenGL. The API that
    /// draws nothing is built into tests only.
    #[test]
    fn req_core_034_the_program_is_built_without_opengl_code() {
        let built = wgpu::Instance::enabled_backend_features();
        assert!(!built.contains(Backends::GL), "{built:?}");
        let of_this_system = if cfg!(target_os = "windows") {
            Backends::VULKAN | Backends::DX12
        } else if cfg!(target_vendor = "apple") {
            Backends::METAL
        } else {
            Backends::VULKAN
        };
        assert_eq!(built - Backends::NOOP, of_this_system);
        assert!(SUPPORTED.contains(of_this_system));
    }

    #[test]
    fn issue_1268_the_variable_narrows_the_choice_to_supported_apis() {
        let choice = |asked| choose(Some(asked)).expect("a supported API is named");
        assert_eq!(choice("vulkan"), Backends::VULKAN);
        assert_eq!(choice("metal, dx12"), Backends::METAL | Backends::DX12);
        assert_eq!(choice("gl,vulkan"), Backends::VULKAN);
        assert_eq!(choice("webgpu"), Backends::BROWSER_WEBGPU);
        // A variable that is set to nothing asks for nothing.
        assert_eq!(choice(" "), choose(None).expect("a choice"));
    }

    #[test]
    fn issue_1268_a_request_for_opengl_alone_is_refused_and_names_what_is_supported() {
        for asked in ["gl", "gles", "OpenGL", "noop", "gl,noop", "no such api"] {
            let Err(error) = choose(Some(asked)) else {
                panic!("WGPU_BACKEND={asked} was accepted");
            };
            assert!(matches!(error, RenderError::UnsupportedBackend { .. }));
            let message = error.to_string();
            assert!(
                message.contains(&format!("WGPU_BACKEND={asked}")),
                "{message}"
            );
            assert_names_what_is_supported(&message);
        }
    }

    #[test]
    fn issue_1268_a_computer_without_an_adapter_is_told_what_is_supported() {
        // An instance without any API finds no adapter, as a computer without a driver of
        // a supported API does. It opens no GPU.
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: Backends::empty(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let missing = pollster::block_on(instance.request_adapter(&Default::default()))
            .expect_err("an adapter without any API");
        let message = RenderError::from(missing.clone()).to_string();
        assert!(message.contains("adapter"), "{message}");
        assert!(message.contains(&missing.to_string()), "{message}");
        assert_names_what_is_supported(&message);
        let ray = crate::rays::RayError::no_adapter(missing).to_string();
        assert_names_what_is_supported(&ray);
    }

    #[test]
    fn issue_1268_an_instance_without_a_driver_says_so_before_any_surface_error() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: Backends::empty(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let error = pollster::block_on(missing_adapter(&instance))
            .expect("an instance without any API has no adapter");
        assert!(matches!(error, RenderError::RequestAdapterError(_)));
        assert_names_what_is_supported(&error.to_string());
    }

    /// The constructors of [`RenderContext`] read the variable themselves. The test runs
    /// itself again with the variable set, because other tests of this program open the GPU
    /// while it runs.
    #[test]
    fn issue_1268_the_environment_cannot_ask_a_context_for_opengl() {
        if std::env::var_os(CHILD).is_some() {
            let Err(error) = pollster::block_on(RenderContext::new_headless(8, 8)) else {
                panic!("a context was made with WGPU_BACKEND=gl");
            };
            assert!(
                matches!(error, RenderError::UnsupportedBackend { .. }),
                "{error}"
            );
            assert!(RenderContext::instance().is_err());
            return;
        }
        let name = "backends::tests::issue_1268_the_environment_cannot_ask_a_context_for_opengl";
        let output = std::process::Command::new(std::env::current_exe().expect("test program"))
            .args(["--exact", name, "--nocapture"])
            .env(CHILD, "1")
            .env(VARIABLE, "gl")
            .output()
            .expect("the test runs itself");
        assert!(output.status.success(), "{output:?}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("1 passed"),
            "the child ran no test: {stdout}"
        );
    }
}
