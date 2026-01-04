//! Resource handles for the render graph.
//!
//! This module provides type-safe handles for GPU resources within the render graph.
//! Handles use generation counters to detect use-after-free scenarios and provide
//! safer resource management.
//!
//! # Handle Types
//!
//! - [`ResourceHandle`]: Generic base handle with index and generation
//! - [`TextureHandle`]: Handle to a texture resource in the graph
//! - [`BufferHandle`]: Handle to a buffer resource in the graph
//!
//! # Generation Counters
//!
//! Each handle contains a generation counter that is incremented when a resource
//! slot is reused. This allows detection of stale handles that reference freed
//! resources.
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::graph::{TextureHandle, BufferHandle};
//!
//! // Handles are created by the resource registry
//! let texture: TextureHandle = registry.create_texture(desc);
//! let buffer: BufferHandle = registry.create_buffer(desc);
//!
//! // Handles can be compared and hashed
//! assert_eq!(texture, texture);
//! ```

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// A generation counter for resource handles.
///
/// Generation counters are used to detect stale handles that reference
/// resources that have been freed and their slots reused.
pub type Generation = u32;

/// Base resource handle with index and generation counter.
///
/// This is a generic handle type that serves as the foundation for
/// type-specific handles like [`TextureHandle`] and [`BufferHandle`].
///
/// # Layout
///
/// The handle stores:
/// - `index`: A u32 index into the resource storage
/// - `generation`: A u32 generation counter for validity checking
///
/// # Type Safety
///
/// The phantom type parameter `T` ensures that handles for different
/// resource types cannot be mixed up at compile time.
#[derive(Clone, Copy)]
pub struct ResourceHandle<T> {
    /// Index into the resource storage.
    index: u32,
    /// Generation counter for validity checking.
    generation: Generation,
    /// Phantom type marker.
    _marker: PhantomData<T>,
}

impl<T> ResourceHandle<T> {
    /// Creates a new resource handle with the given index and generation.
    ///
    /// # Arguments
    ///
    /// * `index` - The index into the resource storage
    /// * `generation` - The generation counter
    ///
    /// # Returns
    ///
    /// A new `ResourceHandle` with the specified values.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let handle: ResourceHandle<TextureMarker> = ResourceHandle::new(0, 1);
    /// assert_eq!(handle.index(), 0);
    /// assert_eq!(handle.generation(), 1);
    /// ```
    #[inline]
    #[must_use]
    pub const fn new(index: u32, generation: Generation) -> Self {
        Self {
            index,
            generation,
            _marker: PhantomData,
        }
    }

    /// Returns the index of this handle.
    ///
    /// The index is used to look up the resource in storage.
    #[inline]
    #[must_use]
    pub const fn index(&self) -> u32 {
        self.index
    }

    /// Returns the generation of this handle.
    ///
    /// The generation is used to validate that the handle still refers
    /// to a valid resource and hasn't been freed.
    #[inline]
    #[must_use]
    pub const fn generation(&self) -> Generation {
        self.generation
    }

    /// Checks if this handle matches the expected generation.
    ///
    /// # Arguments
    ///
    /// * `expected` - The expected generation counter
    ///
    /// # Returns
    ///
    /// `true` if the generations match, `false` otherwise.
    #[inline]
    #[must_use]
    pub const fn is_valid(&self, expected: Generation) -> bool {
        self.generation == expected
    }
}

impl<T> fmt::Debug for ResourceHandle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResourceHandle")
            .field("index", &self.index)
            .field("generation", &self.generation)
            .finish()
    }
}

impl<T> PartialEq for ResourceHandle<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

impl<T> Eq for ResourceHandle<T> {}

impl<T> Hash for ResourceHandle<T> {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.generation.hash(state);
    }
}

impl<T> Default for ResourceHandle<T> {
    /// Creates an invalid handle with index 0 and generation 0.
    ///
    /// This handle should be considered invalid and not used to
    /// access resources.
    fn default() -> Self {
        Self::new(0, 0)
    }
}

/// Marker type for texture resources.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureMarker;

/// Marker type for buffer resources.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BufferMarker;

/// Handle to a texture resource in the render graph.
///
/// This is a type-safe handle that can only reference texture resources.
/// It wraps a [`ResourceHandle`] with the [`TextureMarker`] type.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::graph::TextureHandle;
///
/// // Create a texture handle (typically done by the registry)
/// let handle = TextureHandle::new(0, 1);
///
/// // Access handle properties
/// println!("Texture at index {} (gen {})", handle.index(), handle.generation());
/// ```
pub type TextureHandle = ResourceHandle<TextureMarker>;

/// Handle to a buffer resource in the render graph.
///
/// This is a type-safe handle that can only reference buffer resources.
/// It wraps a [`ResourceHandle`] with the [`BufferMarker`] type.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::graph::BufferHandle;
///
/// // Create a buffer handle (typically done by the registry)
/// let handle = BufferHandle::new(0, 1);
///
/// // Access handle properties
/// println!("Buffer at index {} (gen {})", handle.index(), handle.generation());
/// ```
pub type BufferHandle = ResourceHandle<BufferMarker>;

/// Handle to a sampler resource in the render graph.
///
/// This is a type-safe handle that can only reference sampler resources.
/// Samplers are immutable after creation and describe how textures are sampled.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::graph::SamplerHandle;
///
/// let handle = SamplerHandle::new(0, 1);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SamplerMarker;

/// Handle to a sampler resource in the render graph.
pub type SamplerHandle = ResourceHandle<SamplerMarker>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handle_creation() {
        let handle: TextureHandle = TextureHandle::new(5, 3);
        assert_eq!(handle.index(), 5);
        assert_eq!(handle.generation(), 3);
    }

    #[test]
    fn test_handle_validity() {
        let handle: TextureHandle = TextureHandle::new(0, 5);
        assert!(handle.is_valid(5));
        assert!(!handle.is_valid(4));
        assert!(!handle.is_valid(6));
    }

    #[test]
    fn test_handle_equality() {
        let h1: TextureHandle = TextureHandle::new(1, 2);
        let h2: TextureHandle = TextureHandle::new(1, 2);
        let h3: TextureHandle = TextureHandle::new(1, 3);
        let h4: TextureHandle = TextureHandle::new(2, 2);

        assert_eq!(h1, h2);
        assert_ne!(h1, h3);
        assert_ne!(h1, h4);
    }

    #[test]
    fn test_handle_hash() {
        use std::collections::HashSet;

        let mut set = HashSet::new();
        let h1: TextureHandle = TextureHandle::new(1, 1);
        let h2: TextureHandle = TextureHandle::new(1, 1);
        let h3: TextureHandle = TextureHandle::new(2, 1);

        set.insert(h1);
        assert!(set.contains(&h2));
        assert!(!set.contains(&h3));
    }

    #[test]
    fn test_handle_default() {
        let handle: TextureHandle = TextureHandle::default();
        assert_eq!(handle.index(), 0);
        assert_eq!(handle.generation(), 0);
    }

    #[test]
    fn test_buffer_handle() {
        let handle: BufferHandle = BufferHandle::new(10, 5);
        assert_eq!(handle.index(), 10);
        assert_eq!(handle.generation(), 5);
    }

    #[test]
    fn test_sampler_handle() {
        let handle: SamplerHandle = SamplerHandle::new(2, 1);
        assert_eq!(handle.index(), 2);
        assert_eq!(handle.generation(), 1);
    }

    #[test]
    fn test_handle_debug() {
        let handle: TextureHandle = TextureHandle::new(42, 7);
        let debug_str = format!("{:?}", handle);
        assert!(debug_str.contains("42"));
        assert!(debug_str.contains("7"));
    }
}
