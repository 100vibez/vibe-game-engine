//! Shared Vulkan frame store (ADR-0169), on Linux only.

mod image;
mod ownership;
mod receiver;
mod sender;
mod socket;

pub(super) use image::gpu_id;
pub(super) use receiver::VulkanReceiver;
pub(super) use sender::VulkanSender;
pub(super) use socket::Service;

/// Up to three unshown frames, the shown frame, and one still read by the editor's GPU.
const SLOTS: usize = 5;
