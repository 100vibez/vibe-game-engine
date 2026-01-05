//! Widget handle system.
//!
//! Widgets are identified by unique handles rather than direct references,
//! enabling safe storage and retrieval from the widget tree.

use std::sync::atomic::{AtomicU64, Ordering};

/// A unique identifier for a widget instance.
///
/// Handles are lightweight (8 bytes) and can be freely copied and compared.
/// They remain valid for the lifetime of the widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetHandle(u64);

impl WidgetHandle {
    /// Creates a new unique handle.
    ///
    /// Each call generates a monotonically increasing ID.
    pub fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        Self(COUNTER.fetch_add(1, Ordering::Relaxed))
    }

    /// A sentinel value representing no widget.
    pub const NONE: Self = Self(0);

    /// Returns `true` if this handle is the `NONE` sentinel.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.0 == 0
    }

    /// Returns the raw ID value.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.0
    }
}

impl Default for WidgetHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for WidgetHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_none() {
            write!(f, "WidgetHandle(NONE)")
        } else {
            write!(f, "WidgetHandle({})", self.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_uniqueness() {
        let h1 = WidgetHandle::new();
        let h2 = WidgetHandle::new();
        let h3 = WidgetHandle::new();

        assert_ne!(h1, h2);
        assert_ne!(h2, h3);
        assert_ne!(h1, h3);
    }

    #[test]
    fn none_handle() {
        let none = WidgetHandle::NONE;
        assert!(none.is_none());
        assert_eq!(none.id(), 0);

        let valid = WidgetHandle::new();
        assert!(!valid.is_none());
        assert_ne!(valid.id(), 0);
    }
}
