//! GPU context and surface management.

use std::sync::Arc;
use wgpu::{
    Adapter, Device, Instance, Queue, Surface, SurfaceConfiguration, SurfaceTexture, TextureFormat,
};
use winit::window::Window;

use crate::backends::missing_adapter;
use crate::error::{RenderError, SurfaceError};
use crate::rays::{RayDevice, RayPreference};
use crate::work::WorkCounter;

mod present_mode;
use present_mode::choose_present_mode;

/// Manages the GPU resources and rendering surface.
///
/// This struct holds the wgpu instance, adapter, device, queue, surface, and surface configuration.
/// It provides methods for initialization, window resize handling, and accessing the surface for rendering.
pub struct RenderContext {
    /// The wgpu instance.
    pub instance: Instance,
    /// The graphics adapter.
    pub adapter: Adapter,
    /// The graphics device.
    pub device: Device,
    /// The command queue.
    pub queue: Queue,
    /// The window surface, or `None` when rendering offscreen.
    pub surface: Option<Surface<'static>>,
    /// The surface configuration. Offscreen contexts use it for size and format.
    pub surface_config: SurfaceConfiguration,
    /// Counts the work of the renderer in every frame.
    pub work: WorkCounter,
    /// A ray device selected at device creation, if requested.
    ray_device: Option<RayDevice>,
}
vibe_core::resource!(RenderContext);

impl RenderContext {
    /// Creates a new render context for the given window.
    ///
    /// # Arguments
    ///
    /// * `window` - The window to create the rendering context for.
    ///
    /// # Returns
    ///
    /// A new `RenderContext` instance or a `RenderError` if initialization fails.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// use vibe_renderer::RenderContext;
    /// use std::sync::Arc;
    /// use winit::window::Window;
    ///
    /// async fn example(window: Arc<Window>) -> Result<(), vibe_renderer::RenderError> {
    ///     let context = RenderContext::new_from_arc(window).await?;
    ///     Ok(())
    /// }
    /// ```
    /// Creates a new render context from an `Arc<Window>`.
    pub async fn new_from_arc(window: Arc<Window>) -> Result<Self, RenderError> {
        Self::new(&window).await
    }

    pub async fn new(window: &Window) -> Result<Self, RenderError> {
        Self::new_with_rays(window, None).await
    }

    /// Create a windowed context, optionally selecting the checked ray backend at startup.
    pub async fn new_with_rays(
        window: &Window,
        preference: Option<RayPreference>,
    ) -> Result<Self, RenderError> {
        let instance = Self::instance()?;

        // Create the surface from the window
        // SAFETY: The surface must not outlive the window. In our case, the RenderContext
        // is designed to be stored in the ECS World and will be dropped when the window closes.
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::from_display_and_window(
                window, window,
            )?)
        };
        let surface = match surface {
            Ok(surface) => surface,
            // Without a driver of a supported API no surface can be made either.
            Err(error) => return Err(missing_adapter(&instance).await.unwrap_or(error.into())),
        };

        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        };
        let (adapter, device, queue, ray_device) =
            request_render_device(&instance, &options, preference).await?;

        // Get the surface capabilities and choose the best format
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| **f == TextureFormat::Bgra8UnormSrgb)
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        // Get the window size
        let size = window.inner_size();

        // Configure the surface. Frames wait for the vertical blank until `set_vsync` says
        // otherwise.
        let surface_config = SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode: choose_present_mode(true, &surface_caps.present_modes).mode,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };

        surface.configure(&device, &surface_config);

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface: Some(surface),
            surface_config,
            work: WorkCounter::new(),
            ray_device,
        })
    }

    /// Creates a render context without a window, for offscreen rendering.
    ///
    /// There is no surface to present to, so [`Self::get_current_texture`]
    /// returns an error. Callers render into their own texture instead.
    pub async fn new_headless(width: u32, height: u32) -> Result<Self, RenderError> {
        Self::new_headless_with_rays(width, height, None).await
    }

    /// Create an offscreen context, optionally selecting the checked ray backend at startup.
    pub async fn new_headless_with_rays(
        width: u32,
        height: u32,
        preference: Option<RayPreference>,
    ) -> Result<Self, RenderError> {
        let instance = Self::instance()?;
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let (adapter, device, queue, ray_device) =
            request_render_device(&instance, &options, preference).await?;
        let gpu = (instance, adapter, device, queue);
        let mut context = Self::on_device(gpu, TextureFormat::Bgra8UnormSrgb, (width, height));
        context.ray_device = ray_device;
        Ok(context)
    }

    /// Backend checked at device initialization. An ordinary or externally supplied device
    /// has no ray token unless it was created by the ray selection API.
    pub fn ray_device(&self) -> Option<&RayDevice> {
        self.ray_device.as_ref()
    }

    /// Creates a render context without a window, on a device that the caller has already.
    ///
    /// The renderer draws into textures of the caller on this device, of the given format,
    /// width and height. The instance has to be one of [`Self::instance`], so that the
    /// device is of an API that the engine draws with. The device has to be one of
    /// [`Self::request_device`], or have at least its limits.
    #[must_use]
    pub fn on_device(
        (instance, adapter, device, queue): (Instance, Adapter, Device, Queue),
        format: TextureFormat,
        (width, height): (u32, u32),
    ) -> Self {
        let surface_config = SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };

        Self {
            instance,
            adapter,
            device,
            queue,
            surface: None,
            surface_config,
            work: WorkCounter::new(),
            ray_device: None,
        }
    }

    /// Turns waiting for the display's vertical blank on or off, and configures the surface
    /// again with the present mode that follows (REQ-RND-034).
    ///
    /// With `vsync` true the surface uses `Fifo`. With `vsync` false it uses `Immediate` or
    /// `Mailbox` if the surface offers one of them; otherwise it keeps `Fifo` and writes a
    /// warning that names the modes it offers. The mode is kept when the surface is
    /// configured again, as on a resize. Without a surface this does nothing.
    pub fn set_vsync(&mut self, vsync: bool) {
        let Some(surface) = &self.surface else {
            return;
        };
        let offered = surface.get_capabilities(&self.adapter).present_modes;
        let choice = choose_present_mode(vsync, &offered);
        if let Some(warning) = &choice.warning {
            log::warn!("{warning}");
        }
        log::info!("Surface present mode: {:?}", choice.mode);
        self.surface_config.present_mode = choice.mode;
        surface.configure(&self.device, &self.surface_config);
    }

    /// Handles window resize by reconfiguring the surface.
    ///
    /// Only the size changes: the present mode chosen by [`Self::set_vsync`] is kept.
    ///
    /// # Arguments
    ///
    /// * `width` - The new width in pixels.
    /// * `height` - The new height in pixels.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use vibe_renderer::RenderContext;
    /// # async fn example(mut context: RenderContext) {
    /// context.resize(1920, 1080);
    /// # }
    /// ```
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.surface_config.width = width;
            self.surface_config.height = height;
            if let Some(surface) = &self.surface {
                surface.configure(&self.device, &self.surface_config);
            }
        }
    }

    /// Returns the surface texture format.
    ///
    /// # Returns
    ///
    /// The `TextureFormat` of the rendering surface.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use vibe_renderer::RenderContext;
    /// # async fn example(context: RenderContext) {
    /// let format = context.surface_format();
    /// println!("Surface format: {:?}", format);
    /// # }
    /// ```
    pub fn surface_format(&self) -> TextureFormat {
        self.surface_config.format
    }

    /// Gets the current surface texture for rendering.
    ///
    /// # Returns
    ///
    /// The current `SurfaceTexture` or a `SurfaceError` if the texture cannot be acquired.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use vibe_renderer::RenderContext;
    /// # async fn example(context: RenderContext) -> Result<(), vibe_renderer::SurfaceError> {
    /// let surface_texture = context.get_current_texture()?;
    /// // Use the surface texture for rendering...
    /// context.queue.present(surface_texture);
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_current_texture(&self) -> Result<SurfaceTexture, SurfaceError> {
        use wgpu::CurrentSurfaceTexture as Current;
        let surface = self.surface.as_ref().ok_or(SurfaceError::Lost)?;
        match surface.get_current_texture() {
            Current::Success(texture) | Current::Suboptimal(texture) => Ok(texture),
            Current::Timeout => Err(SurfaceError::Timeout),
            Current::Occluded => Err(SurfaceError::Occluded),
            Current::Outdated => Err(SurfaceError::Outdated),
            Current::Lost => Err(SurfaceError::Lost),
            Current::Validation => Err(SurfaceError::Validation),
        }
    }

    /// Requests a device that the renderer can draw with: it has the limits that the passes
    /// need, and compressed textures, GPU timers, unclipped depth and textures of whole
    /// numbers with 16 bits where the adapter has them.
    ///
    /// # Errors
    ///
    /// When the adapter cannot give such a device.
    pub async fn request_device(adapter: &Adapter) -> Result<(Device, Queue), RenderError> {
        Ok(adapter
            .request_device(&Self::device_descriptor(adapter))
            .await?)
    }

    /// The device features and limits of ordinary raster rendering. Rays may add their
    /// optional feature and limits to this descriptor.
    pub(crate) fn device_descriptor(adapter: &Adapter) -> wgpu::DeviceDescriptor<'static> {
        // The PBR pipeline uses 7 bind groups:
        // - Group 0: Camera
        // - Group 1: Lighting
        // - Group 2: Table of objects
        // - Group 3: Shadow
        // - Group 4: Material textures
        // - Group 5: Image-based light (BRDF table, irradiance map, prefiltered map)
        // - Group 6: Fog
        let required_limits = wgpu::Limits {
            max_bind_groups: 8, // Default is 4, the PBR pipeline needs 7
            max_storage_buffers_per_shader_stage: 16, // TRIAL
            max_storage_buffer_binding_size: 1 << 28, // TRIAL
            ..wgpu::Limits::default()
        };

        wgpu::DeviceDescriptor {
            label: Some("Vibe Render Device"),
            // Compressed textures are used where the GPU can read them, GPU timers where
            // it has them (REQ-RND-014), unclipped depth for what throws a shadow from far
            // away (REQ-RND-018), and textures of whole numbers with 16 bits for normal
            // maps that have them (REQ-ASSET-031).
            required_features: adapter.features()
                & (wgpu::Features::TEXTURE_COMPRESSION_BC
                    | wgpu::Features::DEPTH_CLIP_CONTROL
                    | fine_numbers(adapter)
                    | crate::timing::GPU_TIMER_FEATURES),
            required_limits,
            memory_hints: Default::default(),
            trace: Default::default(),
            experimental_features: Default::default(),
            default_queue: Default::default(),
        }
    }
}

/// The feature of textures of whole numbers with 16 bits, if the adapter has it and can mix
/// the pixels of such a texture, as a normal map needs (REQ-ASSET-031). A driver may have the
/// formats without that; the engine then keeps such maps as floats.
fn fine_numbers(adapter: &Adapter) -> wgpu::Features {
    let numbers = wgpu::Features::TEXTURE_FORMAT_16BIT_NORM;
    // The format is asked about only where the feature is: a browser has neither.
    let mixes = adapter.features().contains(numbers)
        && adapter
            .get_texture_format_features(wgpu::TextureFormat::Rg16Unorm)
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE);
    if mixes {
        numbers
    } else {
        wgpu::Features::empty()
    }
}

async fn request_render_device(
    instance: &Instance,
    options: &wgpu::RequestAdapterOptions<'_, '_>,
    preference: Option<RayPreference>,
) -> Result<(Adapter, Device, Queue, Option<RayDevice>), RenderError> {
    if let Some(preference) = preference {
        let (adapter, ray_device) = RayDevice::request(instance, options, preference).await?;
        return Ok((
            adapter,
            ray_device.device().clone(),
            ray_device.queue().clone(),
            Some(ray_device),
        ));
    }
    let adapter = instance.request_adapter(options).await?;
    let (device, queue) = RenderContext::request_device(&adapter).await?;
    Ok((adapter, device, queue, None))
}
