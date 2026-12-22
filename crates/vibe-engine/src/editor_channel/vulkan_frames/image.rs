//! Identical Vulkan images over dedicated, exportable allocations, wrapped by wgpu.

use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd};

use ash::vk;
use wgpu::hal::{api::Vulkan, vulkan};

use super::super::{VulkanGpuId, FRAME_FORMAT};
use super::socket::Allocation;

const HANDLE: vk::ExternalMemoryHandleTypeFlags = vk::ExternalMemoryHandleTypeFlags::OPAQUE_FD;
const FORMAT: vk::Format = vk::Format::R8G8B8A8_SRGB;
const FLAGS: vk::ImageCreateFlags = vk::ImageCreateFlags::MUTABLE_FORMAT;
const USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::COLOR_ATTACHMENT.as_raw()
        | vk::ImageUsageFlags::SAMPLED.as_raw()
        | vk::ImageUsageFlags::TRANSFER_SRC.as_raw()
        | vk::ImageUsageFlags::TRANSFER_DST.as_raw(),
);
const VIEW_FORMATS: [wgpu::TextureFormat; 1] = [wgpu::TextureFormat::Rgba8Unorm];

/// The physical device and driver must both match, and the actual image format must support
/// opaque FD memory. The device extension is enabled by wgpu when the driver supports it.
pub(in crate::editor_channel) fn gpu_id(
    device: &wgpu::Device,
    export: bool,
) -> Option<VulkanGpuId> {
    // SAFETY: the HAL guard keeps the actual Vulkan device alive and we only query properties.
    let hal = unsafe { device.as_hal::<Vulkan>() }?;
    if hal.shared_instance().instance_api_version() < vk::API_VERSION_1_1
        || !hal
            .enabled_device_extensions()
            .contains(&ash::khr::external_memory_fd::NAME)
    {
        return None;
    }
    let instance = hal.shared_instance().raw_instance();
    let physical = hal.raw_physical_device();
    let mut ids = vk::PhysicalDeviceIDProperties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut ids);
    // SAFETY: the physical device belongs to this instance; pNext and output live through call.
    unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
    if ids.device_uuid == [0; 16] || ids.driver_uuid == [0; 16] || !supports(&hal, export) {
        return None;
    }
    Some(VulkanGpuId {
        device: ids.device_uuid,
        driver: ids.driver_uuid,
    })
}

fn supports(hal: &vulkan::Device, export: bool) -> bool {
    let mut external = vk::PhysicalDeviceExternalImageFormatInfo::default().handle_type(HANDLE);
    let info = vk::PhysicalDeviceImageFormatInfo2::default()
        .format(FORMAT)
        .ty(vk::ImageType::TYPE_2D)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(USAGE)
        .flags(FLAGS)
        .push_next(&mut external);
    let mut external_properties = vk::ExternalImageFormatProperties::default();
    let mut properties = vk::ImageFormatProperties2::default().push_next(&mut external_properties);
    // SAFETY: the physical device and instance match and the chained structures are initialized.
    let result = unsafe {
        hal.shared_instance()
            .raw_instance()
            .get_physical_device_image_format_properties2(
                hal.raw_physical_device(),
                &info,
                &mut properties,
            )
    };
    let required = if export {
        vk::ExternalMemoryFeatureFlags::EXPORTABLE
    } else {
        vk::ExternalMemoryFeatureFlags::IMPORTABLE
    };
    result.is_ok()
        && external_properties
            .external_memory_properties
            .external_memory_features
            .contains(required)
}

/// Owns the Vulkan objects until wgpu takes them. Destruction order matters on every error path.
struct Image {
    device: ash::Device,
    image: vk::Image,
    memory: Option<vk::DeviceMemory>,
    requirements: vk::MemoryRequirements,
}

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: this guard owns objects that have not been submitted to the GPU or handed
        // to wgpu. Vulkan requires destroying the image before its bound allocation.
        unsafe {
            if self.image != vk::Image::null() {
                self.device.destroy_image(self.image, None);
            }
            if let Some(memory) = self.memory {
                self.device.free_memory(memory, None);
            }
        }
    }
}

impl Image {
    fn new(hal: &vulkan::Device, size: (u32, u32)) -> Result<Self, String> {
        let mut external = vk::ExternalMemoryImageCreateInfo::default().handle_types(HANDLE);
        let info = vk::ImageCreateInfo::default()
            .flags(FLAGS)
            .image_type(vk::ImageType::TYPE_2D)
            .format(FORMAT)
            .extent(vk::Extent3D {
                width: size.0,
                height: size.1,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(USAGE)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .push_next(&mut external);
        let device = hal.raw_device().clone();
        // SAFETY: the device supports the external image format, info is fully initialized, and
        // the resulting image is owned by this guard.
        let image = unsafe { device.create_image(&info, None) }.map_err(error)?;
        // SAFETY: image was created on device and has not been destroyed.
        let requirements = unsafe { device.get_image_memory_requirements(image) };
        Ok(Self {
            device,
            image,
            memory: None,
            requirements,
        })
    }

    fn bind(&mut self, memory: vk::DeviceMemory) -> Result<(), String> {
        self.memory = Some(memory);
        // SAFETY: memory was allocated for this dedicated image using its requirements.
        unsafe { self.device.bind_image_memory(self.image, memory, 0) }.map_err(error)
    }

    fn wrap(mut self, hal: &vulkan::Device, size: (u32, u32)) -> vulkan::Texture {
        let desc = wgpu::hal::TextureDescriptor {
            label: Some("shared Vulkan frame"),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FRAME_FORMAT,
            usage: wgpu::TextureUses::COLOR_TARGET
                | wgpu::TextureUses::RESOURCE
                | wgpu::TextureUses::COPY_SRC
                | wgpu::TextureUses::COPY_DST,
            memory_flags: wgpu::hal::MemoryFlags::empty(),
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2),
            view_formats: VIEW_FORMATS.to_vec(),
        };
        let memory = self.memory.take().expect("bound memory");
        let image = std::mem::replace(&mut self.image, vk::Image::null());
        // SAFETY: both objects were made on hal's device with the descriptor's dimensions,
        // usage and mutable format. Ownership of the image and dedicated memory moves to HAL.
        unsafe {
            hal.texture_from_raw(image, &desc, None, vulkan::TextureMemory::Dedicated(memory))
        }
    }
}

fn error(error: vk::Result) -> String {
    format!("Vulkan shared frame: {error}")
}

fn validate_size(device: &wgpu::Device, size: (u32, u32)) -> Result<(), String> {
    let max = device.limits().max_texture_dimension_2d;
    if !(1..=max).contains(&size.0) || !(1..=max).contains(&size.1) {
        return Err("the Vulkan frame size exceeds the device's limits".into());
    }
    Ok(())
}

fn extent(size: (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: size.0,
        height: size.1,
        depth_or_array_layers: 1,
    }
}

fn memory_type(hal: &vulkan::Device, bits: u32) -> Result<u32, String> {
    // SAFETY: this physical device belongs to the instance.
    let properties = unsafe {
        hal.shared_instance()
            .raw_instance()
            .get_physical_device_memory_properties(hal.raw_physical_device())
    };
    let compatible = (0..properties.memory_type_count).filter(|index| bits & (1 << index) != 0);
    compatible
        .clone()
        .find(|index| {
            properties.memory_types[*index as usize]
                .property_flags
                .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
        })
        .or_else(|| compatible.into_iter().next())
        .ok_or("no compatible Vulkan memory type".into())
}

pub(in crate::editor_channel) fn export(
    device: &wgpu::Device,
    size: (u32, u32),
) -> Result<(wgpu::Texture, Allocation, OwnedFd), String> {
    validate_size(device, size)?;
    // SAFETY: the Vulkan guard protects the device during allocation and wrapping.
    let hal = unsafe { device.as_hal::<Vulkan>() }.ok_or("the game does not draw with Vulkan")?;
    let mut image = Image::new(&hal, size)?;
    let allocation = Allocation {
        size: image.requirements.size,
        memory_type: memory_type(&hal, image.requirements.memory_type_bits)?,
    };
    let mut export = vk::ExportMemoryAllocateInfo::default().handle_types(HANDLE);
    let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image.image);
    let info = vk::MemoryAllocateInfo::default()
        .allocation_size(allocation.size)
        .memory_type_index(allocation.memory_type)
        .push_next(&mut export)
        .push_next(&mut dedicated);
    // SAFETY: allocation meets the queried requirements and the pNext structures remain live.
    let memory = unsafe { image.device.allocate_memory(&info, None) }.map_err(error)?;
    image.bind(memory)?;
    let extension = ash::khr::external_memory_fd::Device::new(
        hal.shared_instance().raw_instance(),
        &image.device,
    );
    let info = vk::MemoryGetFdInfoKHR::default()
        .memory(memory)
        .handle_type(HANDLE);
    // SAFETY: memory was created for export with OPAQUE_FD and the extension is enabled.
    let fd = unsafe { extension.get_memory_fd(&info) }.map_err(error)?;
    // SAFETY: Vulkan returns a newly owned descriptor on success.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let texture = image.wrap(&hal, size);
    drop(hal);
    Ok((wgpu_texture(device, texture, size, false), allocation, fd))
}

pub(in crate::editor_channel) fn import(
    device: &wgpu::Device,
    size: (u32, u32),
    allocation: Allocation,
    fd: OwnedFd,
) -> Result<wgpu::Texture, String> {
    validate_size(device, size)?;
    // SAFETY: the Vulkan guard protects the device during allocation and wrapping.
    let hal = unsafe { device.as_hal::<Vulkan>() }.ok_or("the editor does not draw with Vulkan")?;
    let mut image = Image::new(&hal, size)?;
    if image.requirements.size != allocation.size
        || allocation.memory_type >= 32
        || image.requirements.memory_type_bits & (1 << allocation.memory_type) == 0
    {
        return Err("the shared Vulkan allocation does not match the image".into());
    }
    let mut import = vk::ImportMemoryFdInfoKHR::default()
        .handle_type(HANDLE)
        .fd(fd.as_raw_fd());
    let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image.image);
    let info = vk::MemoryAllocateInfo::default()
        .allocation_size(allocation.size)
        .memory_type_index(allocation.memory_type)
        .push_next(&mut import)
        .push_next(&mut dedicated);
    // SAFETY: the authenticated game exported this dedicated OPAQUE_FD allocation on the same
    // device and driver; image parameters and memory type/size match. Ownership of fd transfers
    // only when vkAllocateMemory succeeds.
    let memory = unsafe { image.device.allocate_memory(&info, None) }.map_err(error)?;
    let _ = fd.into_raw_fd();
    image.bind(memory)?;
    let texture = image.wrap(&hal, size);
    drop(hal);
    Ok(wgpu_texture(device, texture, size, true))
}

fn wgpu_texture(
    device: &wgpu::Device,
    raw: vulkan::Texture,
    size: (u32, u32),
    imported: bool,
) -> wgpu::Texture {
    let desc = wgpu::TextureDescriptor {
        label: Some("shared Vulkan frame"),
        size: extent(size),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FRAME_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &VIEW_FORMATS,
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2),
    };
    let state = if imported {
        wgpu::TextureUses::RESOURCE
    } else {
        wgpu::TextureUses::UNINITIALIZED
    };
    // SAFETY: HAL image matches desc, owns its dedicated allocation, and was created on device.
    // Import happens only on receipt of Frame after the producer completed its release in the
    // RESOURCE layout. New producer images start undefined; wgpu initializes them on use,
    // and render/setup.rs hands over a slot only after successful drawing.
    unsafe { device.create_texture_from_hal::<Vulkan>(raw, &desc, state, imported) }
}
