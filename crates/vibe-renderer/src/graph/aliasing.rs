//! Resource aliasing for memory optimization.
//!
//! This module provides resource aliasing capabilities for the render graph,
//! allowing multiple transient resources with non-overlapping lifetimes to
//! share the same physical GPU memory.
//!
//! # Overview
//!
//! Resource aliasing is a key optimization in modern rendering. When two
//! resources are never used at the same time, they can share the same
//! physical memory, reducing VRAM usage significantly.
//!
//! # Compatibility Checking
//!
//! Two resources can be aliased if:
//! 1. They have non-overlapping lifetimes
//! 2. They are compatible in format, size, and usage
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::graph::aliasing::{AliasingOptimizer, TextureCompatibility};
//!
//! let optimizer = AliasingOptimizer::new(&lifetimes);
//!
//! // Check if two textures can share memory
//! if optimizer.can_alias_textures(handle_a, handle_b, &descriptors) {
//!     // Textures can share the same physical resource
//! }
//!
//! // Compute optimal aliasing
//! let aliasing = optimizer.compute_texture_aliasing(&descriptors);
//! ```

use std::collections::HashMap;

use wgpu::{BufferUsages, TextureFormat, TextureUsages};

use super::compiler::ResourceLifetimes;
use super::handle::{BufferHandle, TextureHandle};
use super::resource::{BufferDesc, TextureDesc};

/// Compatibility checker for texture resources.
///
/// Determines whether two textures can share the same physical memory
/// based on their formats, sizes, and usage flags.
#[derive(Debug, Clone, Default)]
pub struct TextureCompatibility {
    /// Whether format must match exactly.
    pub require_exact_format: bool,
    /// Whether size must match exactly.
    pub require_exact_size: bool,
    /// Whether to allow size upgrades (larger texture for smaller allocation).
    pub allow_size_upgrade: bool,
}

impl TextureCompatibility {
    /// Creates compatibility settings for exact matching.
    ///
    /// Both textures must have identical format, size, and usage.
    #[must_use]
    pub fn exact() -> Self {
        Self {
            require_exact_format: true,
            require_exact_size: true,
            allow_size_upgrade: false,
        }
    }

    /// Creates compatibility settings for flexible matching.
    ///
    /// Allows reusing larger textures for smaller allocations and
    /// compatible format substitutions.
    #[must_use]
    pub fn flexible() -> Self {
        Self {
            require_exact_format: true, // Format must still match for aliasing
            require_exact_size: false,
            allow_size_upgrade: true,
        }
    }

    /// Checks if two texture descriptors are compatible for aliasing.
    ///
    /// # Arguments
    ///
    /// * `a` - First texture descriptor
    /// * `b` - Second texture descriptor
    ///
    /// # Returns
    ///
    /// `true` if the textures can share physical memory.
    #[must_use]
    pub fn are_compatible(&self, a: &TextureDesc<'_>, b: &TextureDesc<'_>) -> bool {
        // Format must match (different formats have different memory layouts)
        if self.require_exact_format && a.format != b.format {
            return false;
        }

        // Check format compatibility (for non-exact matching)
        if !self.require_exact_format && !formats_compatible(a.format, b.format) {
            return false;
        }

        // Size checking
        if self.require_exact_size {
            if a.width != b.width || a.height != b.height {
                return false;
            }
        } else if self.allow_size_upgrade {
            // At least one should be able to contain the other
            let a_can_contain_b = a.width >= b.width && a.height >= b.height;
            let b_can_contain_a = b.width >= a.width && b.height >= a.height;
            if !a_can_contain_b && !b_can_contain_a {
                return false;
            }
        } else {
            return false;
        }

        // Sample count must match
        if a.sample_count != b.sample_count {
            return false;
        }

        // Mip levels must be compatible (larger can contain smaller)
        if a.mip_level_count < b.mip_level_count && b.mip_level_count < a.mip_level_count {
            return false;
        }

        // Usage flags - the shared resource must support both usages
        // This is checked during allocation, not here

        true
    }
}

/// Compatibility checker for buffer resources.
#[derive(Debug, Clone, Default)]
pub struct BufferCompatibility {
    /// Whether to allow size upgrades (larger buffer for smaller allocation).
    pub allow_size_upgrade: bool,
    /// Maximum size ratio for upgrades (e.g., 2.0 means up to 2x larger).
    pub max_size_ratio: f64,
}

impl BufferCompatibility {
    /// Creates compatibility settings for exact matching.
    #[must_use]
    pub fn exact() -> Self {
        Self {
            allow_size_upgrade: false,
            max_size_ratio: 1.0,
        }
    }

    /// Creates compatibility settings for flexible matching.
    #[must_use]
    pub fn flexible() -> Self {
        Self {
            allow_size_upgrade: true,
            max_size_ratio: 2.0,
        }
    }

    /// Checks if two buffer descriptors are compatible for aliasing.
    #[must_use]
    pub fn are_compatible(&self, a: &BufferDesc<'_>, b: &BufferDesc<'_>) -> bool {
        if self.allow_size_upgrade {
            let (larger, smaller) = if a.size >= b.size {
                (a.size, b.size)
            } else {
                (b.size, a.size)
            };

            // Check size ratio
            if smaller > 0 && (larger as f64 / smaller as f64) > self.max_size_ratio {
                return false;
            }
        } else if a.size != b.size {
            return false;
        }

        // Usage flags - the shared resource must support both usages
        // Combined usage is checked during allocation

        true
    }
}

/// Optimizer for computing resource aliasing.
///
/// This analyzes resource lifetimes and descriptors to determine which
/// resources can share physical memory.
#[derive(Debug)]
pub struct AliasingOptimizer<'a> {
    /// Resource lifetimes from graph compilation.
    lifetimes: &'a ResourceLifetimes,
    /// Texture compatibility settings.
    texture_compat: TextureCompatibility,
    /// Buffer compatibility settings.
    buffer_compat: BufferCompatibility,
}

impl<'a> AliasingOptimizer<'a> {
    /// Creates a new aliasing optimizer with default settings.
    ///
    /// # Arguments
    ///
    /// * `lifetimes` - Resource lifetimes from compiled graph
    #[must_use]
    pub fn new(lifetimes: &'a ResourceLifetimes) -> Self {
        Self {
            lifetimes,
            texture_compat: TextureCompatibility::flexible(),
            buffer_compat: BufferCompatibility::flexible(),
        }
    }

    /// Creates an optimizer with exact compatibility requirements.
    #[must_use]
    pub fn exact(lifetimes: &'a ResourceLifetimes) -> Self {
        Self {
            lifetimes,
            texture_compat: TextureCompatibility::exact(),
            buffer_compat: BufferCompatibility::exact(),
        }
    }

    /// Sets texture compatibility settings.
    #[must_use]
    pub fn with_texture_compat(mut self, compat: TextureCompatibility) -> Self {
        self.texture_compat = compat;
        self
    }

    /// Sets buffer compatibility settings.
    #[must_use]
    pub fn with_buffer_compat(mut self, compat: BufferCompatibility) -> Self {
        self.buffer_compat = compat;
        self
    }

    /// Checks if two textures can be aliased.
    ///
    /// Textures can be aliased if:
    /// 1. Their lifetimes don't overlap
    /// 2. Their descriptors are compatible
    ///
    /// # Arguments
    ///
    /// * `a` - First texture handle
    /// * `b` - Second texture handle
    /// * `descs` - Map of handles to descriptors
    ///
    /// # Returns
    ///
    /// `true` if the textures can share physical memory.
    #[must_use]
    pub fn can_alias_textures(
        &self,
        a: TextureHandle,
        b: TextureHandle,
        descs: &HashMap<TextureHandle, TextureDesc<'_>>,
    ) -> bool {
        // Check lifetimes don't overlap
        if self.lifetimes.textures_overlap(a, b) {
            return false;
        }

        // Check descriptor compatibility
        if let (Some(desc_a), Some(desc_b)) = (descs.get(&a), descs.get(&b)) {
            self.texture_compat.are_compatible(desc_a, desc_b)
        } else {
            false
        }
    }

    /// Checks if two buffers can be aliased.
    #[must_use]
    pub fn can_alias_buffers(
        &self,
        a: BufferHandle,
        b: BufferHandle,
        descs: &HashMap<BufferHandle, BufferDesc<'_>>,
    ) -> bool {
        // Check lifetimes don't overlap
        if self.lifetimes.buffers_overlap(a, b) {
            return false;
        }

        // Check descriptor compatibility
        if let (Some(desc_a), Some(desc_b)) = (descs.get(&a), descs.get(&b)) {
            self.buffer_compat.are_compatible(desc_a, desc_b)
        } else {
            false
        }
    }

    /// Computes texture aliasing using a greedy algorithm.
    ///
    /// Returns a mapping from texture handles to physical slot indices.
    /// Textures with the same slot index share physical memory.
    ///
    /// # Arguments
    ///
    /// * `descs` - Map of handles to descriptors
    ///
    /// # Returns
    ///
    /// A mapping from texture handle to physical slot index.
    #[must_use]
    pub fn compute_texture_aliasing(
        &self,
        descs: &HashMap<TextureHandle, TextureDesc<'_>>,
    ) -> HashMap<TextureHandle, u32> {
        let mut slots: HashMap<TextureHandle, u32> = HashMap::new();
        let mut slot_lifetimes: Vec<(usize, usize)> = Vec::new(); // (first, last) for each slot
        let mut slot_descs: Vec<TextureDesc<'static>> = Vec::new();

        // Sort textures by first use (earlier first) to get deterministic results
        let mut handles: Vec<_> = descs.keys().copied().collect();
        handles.sort_by_key(|h| {
            self.lifetimes
                .texture_lifetimes
                .get(h)
                .map(|l| l.0)
                .unwrap_or(0)
        });

        for handle in handles {
            let desc = match descs.get(&handle) {
                Some(d) => d,
                None => continue,
            };

            let lifetime = match self.lifetimes.texture_lifetimes.get(&handle) {
                Some(l) => *l,
                None => continue,
            };

            // Try to find an existing slot
            let mut found_slot = None;
            for (slot_idx, (slot_first, slot_last)) in slot_lifetimes.iter().enumerate() {
                // Check lifetime overlap
                if lifetime.0 > *slot_last || lifetime.1 < *slot_first {
                    // No overlap, check compatibility
                    if self
                        .texture_compat
                        .are_compatible(&slot_descs[slot_idx], desc)
                    {
                        found_slot = Some(slot_idx);
                        break;
                    }
                }
            }

            if let Some(slot_idx) = found_slot {
                // Use existing slot
                slots.insert(handle, slot_idx as u32);
                // Extend slot lifetime
                slot_lifetimes[slot_idx].0 = slot_lifetimes[slot_idx].0.min(lifetime.0);
                slot_lifetimes[slot_idx].1 = slot_lifetimes[slot_idx].1.max(lifetime.1);
            } else {
                // Create new slot
                let slot_idx = slot_lifetimes.len();
                slots.insert(handle, slot_idx as u32);
                slot_lifetimes.push(lifetime);
                slot_descs.push(desc.clone().into_static());
            }
        }

        slots
    }

    /// Computes buffer aliasing using a greedy algorithm.
    #[must_use]
    pub fn compute_buffer_aliasing(
        &self,
        descs: &HashMap<BufferHandle, BufferDesc<'_>>,
    ) -> HashMap<BufferHandle, u32> {
        let mut slots: HashMap<BufferHandle, u32> = HashMap::new();
        let mut slot_lifetimes: Vec<(usize, usize)> = Vec::new();
        let mut slot_descs: Vec<BufferDesc<'static>> = Vec::new();

        // Sort buffers by first use
        let mut handles: Vec<_> = descs.keys().copied().collect();
        handles.sort_by_key(|h| {
            self.lifetimes
                .buffer_lifetimes
                .get(h)
                .map(|l| l.0)
                .unwrap_or(0)
        });

        for handle in handles {
            let desc = match descs.get(&handle) {
                Some(d) => d,
                None => continue,
            };

            let lifetime = match self.lifetimes.buffer_lifetimes.get(&handle) {
                Some(l) => *l,
                None => continue,
            };

            // Try to find an existing slot
            let mut found_slot = None;
            for (slot_idx, (slot_first, slot_last)) in slot_lifetimes.iter().enumerate() {
                if lifetime.0 > *slot_last || lifetime.1 < *slot_first {
                    if self
                        .buffer_compat
                        .are_compatible(&slot_descs[slot_idx], desc)
                    {
                        found_slot = Some(slot_idx);
                        break;
                    }
                }
            }

            if let Some(slot_idx) = found_slot {
                slots.insert(handle, slot_idx as u32);
                slot_lifetimes[slot_idx].0 = slot_lifetimes[slot_idx].0.min(lifetime.0);
                slot_lifetimes[slot_idx].1 = slot_lifetimes[slot_idx].1.max(lifetime.1);
            } else {
                let slot_idx = slot_lifetimes.len();
                slots.insert(handle, slot_idx as u32);
                slot_lifetimes.push(lifetime);
                slot_descs.push(desc.clone().into_static());
            }
        }

        slots
    }
}

/// Checks if two texture formats are compatible for aliasing.
///
/// Some formats have the same memory layout and can be reinterpreted.
fn formats_compatible(a: TextureFormat, b: TextureFormat) -> bool {
    // For now, require exact format match
    // Future: could allow compatible format pairs (e.g., Rgba8Unorm and Rgba8Uint)
    a == b
}

/// Computes combined texture usage for aliased textures.
///
/// The shared physical resource must support all usages.
#[must_use]
pub fn combine_texture_usages(usages: &[TextureUsages]) -> TextureUsages {
    usages
        .iter()
        .fold(TextureUsages::empty(), |acc, &u| acc | u)
}

/// Computes combined buffer usage for aliased buffers.
#[must_use]
pub fn combine_buffer_usages(usages: &[BufferUsages]) -> BufferUsages {
    usages.iter().fold(BufferUsages::empty(), |acc, &u| acc | u)
}

/// Statistics about resource aliasing.
#[derive(Debug, Clone, Default)]
pub struct AliasingStats {
    /// Number of virtual texture resources.
    pub virtual_textures: usize,
    /// Number of physical texture slots.
    pub physical_textures: usize,
    /// Number of virtual buffer resources.
    pub virtual_buffers: usize,
    /// Number of physical buffer slots.
    pub physical_buffers: usize,
}

impl AliasingStats {
    /// Computes texture memory savings ratio.
    ///
    /// Returns the ratio of physical to virtual resources (lower is better).
    #[must_use]
    pub fn texture_ratio(&self) -> f32 {
        if self.virtual_textures == 0 {
            1.0
        } else {
            self.physical_textures as f32 / self.virtual_textures as f32
        }
    }

    /// Computes buffer memory savings ratio.
    #[must_use]
    pub fn buffer_ratio(&self) -> f32 {
        if self.virtual_buffers == 0 {
            1.0
        } else {
            self.physical_buffers as f32 / self.virtual_buffers as f32
        }
    }

    /// Computes texture savings percentage.
    ///
    /// Returns the percentage of textures saved through aliasing.
    #[must_use]
    pub fn texture_savings_percent(&self) -> f32 {
        (1.0 - self.texture_ratio()) * 100.0
    }

    /// Computes buffer savings percentage.
    #[must_use]
    pub fn buffer_savings_percent(&self) -> f32 {
        (1.0 - self.buffer_ratio()) * 100.0
    }
}

// Extension trait for converting descriptors to static lifetime
trait IntoStatic {
    type Static;
    fn into_static(self) -> Self::Static;
}

impl IntoStatic for TextureDesc<'_> {
    type Static = TextureDesc<'static>;

    fn into_static(self) -> Self::Static {
        TextureDesc {
            label: None, // Drop the label since it has lifetime
            width: self.width,
            height: self.height,
            depth_or_array_layers: self.depth_or_array_layers,
            format: self.format,
            usage: self.usage,
            mip_level_count: self.mip_level_count,
            sample_count: self.sample_count,
            dimension: self.dimension,
        }
    }
}

impl IntoStatic for BufferDesc<'_> {
    type Static = BufferDesc<'static>;

    fn into_static(self) -> Self::Static {
        BufferDesc {
            label: None,
            size: self.size,
            usage: self.usage,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_texture_compatibility_exact() {
        let compat = TextureCompatibility::exact();

        let desc1 = TextureDesc::hdr_target(1920, 1080);
        let desc2 = TextureDesc::hdr_target(1920, 1080);
        let desc3 = TextureDesc::hdr_target(1280, 720);

        assert!(compat.are_compatible(&desc1, &desc2));
        assert!(!compat.are_compatible(&desc1, &desc3));
    }

    #[test]
    fn test_texture_compatibility_flexible() {
        let compat = TextureCompatibility::flexible();

        let desc1 = TextureDesc::hdr_target(1920, 1080);
        let desc2 = TextureDesc::hdr_target(1920, 1080);
        let desc3 = TextureDesc::hdr_target(1280, 720);

        assert!(compat.are_compatible(&desc1, &desc2));
        // Different sizes can be compatible if one contains the other
        assert!(compat.are_compatible(&desc1, &desc3));
    }

    #[test]
    fn test_texture_compatibility_format_mismatch() {
        let compat = TextureCompatibility::flexible();

        let desc1 = TextureDesc::hdr_target(1920, 1080); // Rgba16Float
        let desc2 = TextureDesc::depth_buffer(1920, 1080); // Depth32Float

        assert!(!compat.are_compatible(&desc1, &desc2));
    }

    #[test]
    fn test_buffer_compatibility_exact() {
        let compat = BufferCompatibility::exact();

        let desc1 = BufferDesc::uniform(256);
        let desc2 = BufferDesc::uniform(256);
        let desc3 = BufferDesc::uniform(512);

        assert!(compat.are_compatible(&desc1, &desc2));
        assert!(!compat.are_compatible(&desc1, &desc3));
    }

    #[test]
    fn test_buffer_compatibility_flexible() {
        let compat = BufferCompatibility::flexible();

        let desc1 = BufferDesc::uniform(256);
        let desc2 = BufferDesc::uniform(512);
        let desc3 = BufferDesc::uniform(1024);

        // Within 2x ratio
        assert!(compat.are_compatible(&desc1, &desc2));
        // Beyond 2x ratio
        assert!(!compat.are_compatible(&desc1, &desc3));
    }

    #[test]
    fn test_aliasing_optimizer_no_overlap() {
        let mut lifetimes = ResourceLifetimes::default();
        let a = TextureHandle::new(0, 1);
        let b = TextureHandle::new(1, 1);

        // Non-overlapping lifetimes
        lifetimes.record_texture_use(a, 0);
        lifetimes.record_texture_use(a, 1);
        lifetimes.record_texture_use(b, 2);
        lifetimes.record_texture_use(b, 3);

        let optimizer = AliasingOptimizer::new(&lifetimes);

        let mut descs = HashMap::new();
        descs.insert(a, TextureDesc::hdr_target(1920, 1080));
        descs.insert(b, TextureDesc::hdr_target(1920, 1080));

        assert!(optimizer.can_alias_textures(a, b, &descs));
    }

    #[test]
    fn test_aliasing_optimizer_overlap() {
        let mut lifetimes = ResourceLifetimes::default();
        let a = TextureHandle::new(0, 1);
        let b = TextureHandle::new(1, 1);

        // Overlapping lifetimes
        lifetimes.record_texture_use(a, 0);
        lifetimes.record_texture_use(a, 2);
        lifetimes.record_texture_use(b, 1);
        lifetimes.record_texture_use(b, 3);

        let optimizer = AliasingOptimizer::new(&lifetimes);

        let mut descs = HashMap::new();
        descs.insert(a, TextureDesc::hdr_target(1920, 1080));
        descs.insert(b, TextureDesc::hdr_target(1920, 1080));

        assert!(!optimizer.can_alias_textures(a, b, &descs));
    }

    #[test]
    fn test_compute_texture_aliasing() {
        let mut lifetimes = ResourceLifetimes::default();
        let a = TextureHandle::new(0, 1);
        let b = TextureHandle::new(1, 1);
        let c = TextureHandle::new(2, 1);

        // a: [0, 1], b: [2, 3], c: [0, 3]
        lifetimes.record_texture_use(a, 0);
        lifetimes.record_texture_use(a, 1);
        lifetimes.record_texture_use(b, 2);
        lifetimes.record_texture_use(b, 3);
        lifetimes.record_texture_use(c, 0);
        lifetimes.record_texture_use(c, 3);

        let optimizer = AliasingOptimizer::new(&lifetimes);

        let mut descs = HashMap::new();
        descs.insert(a, TextureDesc::hdr_target(1920, 1080));
        descs.insert(b, TextureDesc::hdr_target(1920, 1080));
        descs.insert(c, TextureDesc::hdr_target(1920, 1080));

        let aliasing = optimizer.compute_texture_aliasing(&descs);

        // a and b can share a slot (non-overlapping)
        // c needs its own slot (overlaps with both a and b)
        assert_eq!(aliasing.get(&a), aliasing.get(&b)); // Same slot
        assert_ne!(aliasing.get(&a), aliasing.get(&c)); // Different slot
    }

    #[test]
    fn test_combine_usages() {
        let usages = vec![
            TextureUsages::RENDER_ATTACHMENT,
            TextureUsages::TEXTURE_BINDING,
        ];

        let combined = combine_texture_usages(&usages);
        assert!(combined.contains(TextureUsages::RENDER_ATTACHMENT));
        assert!(combined.contains(TextureUsages::TEXTURE_BINDING));
    }

    #[test]
    fn test_aliasing_stats() {
        let stats = AliasingStats {
            virtual_textures: 10,
            physical_textures: 5,
            virtual_buffers: 8,
            physical_buffers: 4,
        };

        assert_eq!(stats.texture_ratio(), 0.5);
        assert_eq!(stats.buffer_ratio(), 0.5);
        assert_eq!(stats.texture_savings_percent(), 50.0);
        assert_eq!(stats.buffer_savings_percent(), 50.0);
    }
}
