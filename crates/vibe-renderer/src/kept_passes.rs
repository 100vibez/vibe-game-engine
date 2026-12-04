//! Passes that outlive the render graph.
//!
//! A new graph is built when the size of the window or the configuration changes. Most passes
//! only have textures of that size. Some have measured something over many frames that is
//! still right, and would show it being measured again.

use std::sync::{Arc, Mutex};

use crate::pass::{ExposurePass, IndirectLightPass};
use crate::pipeline_config::RenderPipelineConfig;

/// A pass that is created when it first runs.
pub(crate) type Slot<N> = Arc<Mutex<Option<N>>>;

/// The passes that one render graph hands over to the next.
#[derive(Clone, Default)]
pub struct KeptPasses {
    pub(crate) indirect_light: Slot<IndirectLightPass>,
    pub(crate) exposure: Slot<ExposurePass>,
}

impl KeptPasses {
    /// Gets ready for a graph with another configuration.
    ///
    /// A pass that is not part of it is dropped, since it would miss what changes until it
    /// is switched on again.
    pub(crate) fn prepare(&self, config: &RenderPipelineConfig) {
        if !config.features.indirect_light {
            *self.indirect_light.lock().expect("probes lock poisoned") = None;
        }
        let mut exposure = self.exposure.lock().expect("exposure lock poisoned");
        if !config.features.auto_exposure {
            *exposure = None;
        } else if let Some(pass) = exposure.as_mut() {
            pass.set_settings(config.output.auto_exposure);
        }
    }
}

impl std::fmt::Debug for KeptPasses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeptPasses").finish_non_exhaustive()
    }
}
