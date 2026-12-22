//! Vulkan layout and queue-family ownership handoff. GPU completion on the sending side, then
//! the channel message, precedes the receiving side's acquire (ADR-0169).

use ash::vk;
use wgpu::hal::api::Vulkan;

/// Transfer the image between the local queue family and EXTERNAL. Both wgpu trackers use
/// RESOURCE (SHADER_READ_ONLY_OPTIMAL) at the boundary. The tracked transition also keeps the
/// image alive for the entire submission, which includes the raw ownership-only barrier.
pub(super) fn transfer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    release: bool,
) -> Result<wgpu::SubmissionIndex, String> {
    // wgpu requires separate command encoders for its tracked and raw APIs. Submit both
    // together, with the layout transition before the release (or after the acquire).
    let mut tracked = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    tracked.transition_resources(
        std::iter::empty(),
        std::iter::once(wgpu::TextureTransition {
            texture,
            selector: None,
            state: wgpu::TextureUses::RESOURCE,
        }),
    );
    let tracked = tracked.finish();
    let ownership = ownership_command(device, texture, release)?;
    let commands = if release {
        [tracked, ownership]
    } else {
        [ownership, tracked]
    };
    queue
        .submit(commands)
        .ok_or("Vulkan ownership transfer was not submitted".into())
}

fn ownership_command(
    device: &wgpu::Device,
    texture: &wgpu::Texture,
    release: bool,
) -> Result<wgpu::CommandBuffer, String> {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    // SAFETY: the guards protect the Vulkan device and texture. The encoder records into
    // wgpu's own command buffer and we neither submit nor destroy raw objects ourselves.
    // For release the tracked transition precedes this command; for acquire the remote
    // release completed and the local tracker already has RESOURCE. Both layouts match.
    unsafe {
        let hal = device.as_hal::<Vulkan>().ok_or("not a Vulkan device")?;
        let image = texture.as_hal::<Vulkan>().ok_or("not a Vulkan texture")?;
        let barrier = barrier(hal.queue_family_index(), image.raw_handle(), release);
        encoder.as_hal_mut::<Vulkan, _, _>(|raw| {
            let raw = raw.ok_or("not a Vulkan encoder")?;
            hal.raw_device().cmd_pipeline_barrier(
                raw.raw_handle(),
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier],
            );
            Ok::<_, String>(())
        })?;
    }
    Ok(encoder.finish())
}

fn barrier(family: u32, image: vk::Image, release: bool) -> vk::ImageMemoryBarrier<'static> {
    let access = vk::AccessFlags::MEMORY_WRITE | vk::AccessFlags::MEMORY_READ;
    let (src, dst, src_access, dst_access) = if release {
        (
            family,
            vk::QUEUE_FAMILY_EXTERNAL,
            access,
            vk::AccessFlags::empty(),
        )
    } else {
        (
            vk::QUEUE_FAMILY_EXTERNAL,
            family,
            vk::AccessFlags::empty(),
            access,
        )
    };
    vk::ImageMemoryBarrier::default()
        .src_access_mask(src_access)
        .dst_access_mask(dst_access)
        .old_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
        .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
        .src_queue_family_index(src)
        .dst_queue_family_index(dst)
        .image(image)
        .subresource_range(
            vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
        )
}
