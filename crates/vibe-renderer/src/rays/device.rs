//! Backend selection, including devices supplied by a caller and freshly requested devices.

use std::sync::{Arc, OnceLock};

use wgpu::{Adapter, Device, Instance, Queue, RequestAdapterOptions};

use super::{hardware, pipeline::RayPipelines, RayBackend, RayError, RayPreference};
use crate::RenderContext;

/// An ordinary render device with a checked ray backend. The backend is private so a caller
/// cannot construct a hardware token without the startup probe.
#[derive(Debug)]
pub struct RayDevice {
    pub(super) device: Device,
    pub(super) queue: Queue,
    backend: RayBackend,
    reason: Option<String>,
    pipelines: OnceLock<Arc<RayPipelines>>,
}

impl RayDevice {
    /// Request a render device with the specified preference. Auto retries the ordinary device
    /// request on a fresh adapter if an experimental device could not be made.
    pub async fn request(
        instance: &Instance,
        options: &RequestAdapterOptions<'_, '_>,
        preference: RayPreference,
    ) -> Result<(Adapter, Self), RayError> {
        let adapter = instance
            .request_adapter(options)
            .await
            .map_err(|e| match e {
                wgpu::RequestAdapterError::NotFound { .. } => RayError::NoAdapter(e.to_string()),
                _ => RayError::Device(e.to_string()),
            })?;
        if preference == RayPreference::Software {
            let device = base(&adapter, "software forced".into()).await?;
            return Ok((adapter, device));
        }
        let desc = match hardware::descriptor(&adapter) {
            Ok(desc) => desc,
            Err(error) if preference == RayPreference::Hardware => return Err(error),
            Err(error) => {
                let device = base(&adapter, error.to_string()).await?;
                return Ok((adapter, device));
            }
        };
        match adapter.request_device(&desc).await {
            Ok((device, queue)) => match Self::select(device, queue, RayPreference::Hardware).await
            {
                Ok(selected) => Ok((adapter, selected)),
                Err(error) if preference == RayPreference::Auto => {
                    // A failed probe may have lost the experimental device. Request an
                    // ordinary device before handing any work to the software backend.
                    fresh_base(instance, options, error.to_string()).await
                }
                Err(error) => Err(error),
            },
            Err(error) if preference == RayPreference::Hardware => {
                Err(RayError::Hardware(format!("device request: {error}")))
            }
            Err(error) => {
                fresh_base(
                    instance,
                    options,
                    format!("ray device request failed: {error}"),
                )
                .await
            }
        }
    }

    /// Check the ray capability of an already-created render device. A caller-supplied device
    /// cannot acquire an experimental feature it was not created with.
    pub async fn select(
        device: Device,
        queue: Queue,
        preference: RayPreference,
    ) -> Result<Self, RayError> {
        if preference == RayPreference::Software {
            return Ok(Self::software(device, queue, "software forced".into()));
        }
        match hardware::check(&device, &queue).await {
            Ok(()) => {
                log::info!("Ray backend: hardware (startup check passed)");
                Ok(Self {
                    device,
                    queue,
                    backend: RayBackend::Hardware,
                    reason: None,
                    pipelines: OnceLock::new(),
                })
            }
            Err(error) if preference == RayPreference::Hardware => Err(error),
            Err(error) => Ok(Self::software(device, queue, error.to_string())),
        }
    }

    fn software(device: Device, queue: Queue, reason: String) -> Self {
        log::info!("Ray backend: software ({reason})");
        Self {
            device,
            queue,
            backend: RayBackend::Software,
            reason: Some(reason),
            pipelines: OnceLock::new(),
        }
    }

    pub(super) fn pipelines(&self) -> Arc<RayPipelines> {
        Arc::clone(
            self.pipelines
                .get_or_init(|| Arc::new(RayPipelines::new(&self.device, self.backend))),
        )
    }

    /// The device whose ray backend was selected.
    #[must_use]
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// The queue of the selected device.
    #[must_use]
    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    /// The backend that passed device selection.
    #[must_use]
    pub fn backend(&self) -> RayBackend {
        self.backend
    }

    /// Why the software backend was selected, if it was.
    #[must_use]
    pub fn software_reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }
}

async fn base(adapter: &Adapter, reason: String) -> Result<RayDevice, RayError> {
    let (device, queue) = RenderContext::request_device(adapter)
        .await
        .map_err(|e| RayError::Device(e.to_string()))?;
    Ok(RayDevice::software(device, queue, reason))
}

async fn fresh_base(
    instance: &Instance,
    options: &RequestAdapterOptions<'_, '_>,
    reason: String,
) -> Result<(Adapter, RayDevice), RayError> {
    let adapter = instance
        .request_adapter(options)
        .await
        .map_err(|e| RayError::Device(e.to_string()))?;
    let device = base(&adapter, reason).await?;
    Ok((adapter, device))
}
