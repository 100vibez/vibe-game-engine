//! Default layout presets for the editor.
//!
//! Provides pre-configured layouts that users can quickly switch between.

use serde::{Deserialize, Serialize};
use vibe_ui::widgets::dock_container::{DockLayout, DockNode, DockSplitDirection};

use super::panel_registry::panels;

/// Layout preset identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutPreset {
    /// Standard editor layout.
    Standard,
    /// Wide viewport layout (minimal side panels).
    WideViewport,
    /// Debug layout (large console).
    Debug,
}

impl LayoutPreset {
    /// Returns the display name for this preset.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            LayoutPreset::Standard => "Standard",
            LayoutPreset::WideViewport => "Wide Viewport",
            LayoutPreset::Debug => "Debug",
        }
    }

    /// Creates the `DockLayout` for this preset.
    #[must_use]
    pub fn create_layout(&self) -> DockLayout {
        match self {
            LayoutPreset::Standard => default_layout(),
            LayoutPreset::WideViewport => wide_viewport_layout(),
            LayoutPreset::Debug => debug_layout(),
        }
    }
}

/// Creates the standard editor layout.
///
/// Layout structure:
/// ```text
/// ┌──────────┬───────────────────────┬──────────┐
/// │          │                       │          │
/// │ Hierarchy│       Viewport        │ Inspector│
/// │          │                       │          │
/// ├──────────┤                       │          │
/// │          ├───────────────────────┤          │
/// │  Assets  │        Console        │          │
/// │          │                       │          │
/// └──────────┴───────────────────────┴──────────┘
/// ```
#[must_use]
pub fn default_layout() -> DockLayout {
    DockLayout {
        root: DockNode::Split {
            direction: DockSplitDirection::Horizontal,
            ratio: 0.18, // Left panel 18%
            first: Box::new(
                // Left: Hierarchy | Assets (vertical)
                DockNode::Split {
                    direction: DockSplitDirection::Vertical,
                    ratio: 0.5,
                    first: Box::new(DockNode::leaf(panels::HIERARCHY)),
                    second: Box::new(DockNode::leaf(panels::ASSETS)),
                },
            ),
            second: Box::new(
                // Right side: (Viewport + Console) | Inspector
                DockNode::Split {
                    direction: DockSplitDirection::Horizontal,
                    ratio: 0.78, // Center gets 78% of remaining
                    first: Box::new(
                        // Center: Viewport | Console (vertical)
                        DockNode::Split {
                            direction: DockSplitDirection::Vertical,
                            ratio: 0.75, // Viewport gets 75%
                            first: Box::new(DockNode::leaf(panels::VIEWPORT)),
                            second: Box::new(DockNode::leaf(panels::CONSOLE)),
                        },
                    ),
                    second: Box::new(DockNode::leaf(panels::INSPECTOR)),
                },
            ),
        },
        floating: vec![],
    }
}

/// Creates a wide viewport layout with minimal side panels.
///
/// Layout structure:
/// ```text
/// ┌──────────────────────────────────┬──────────┐
/// │                                  │          │
/// │           Viewport               │ Inspector│
/// │                                  │          │
/// ├──────────┬───────────────────────┤          │
/// │ Hierarchy│        Console        │          │
/// └──────────┴───────────────────────┴──────────┘
/// ```
#[must_use]
pub fn wide_viewport_layout() -> DockLayout {
    DockLayout {
        root: DockNode::Split {
            direction: DockSplitDirection::Horizontal,
            ratio: 0.82, // Left side (viewport + bottom) gets 82%
            first: Box::new(
                // Left: Viewport on top, (Hierarchy | Console) below
                DockNode::Split {
                    direction: DockSplitDirection::Vertical,
                    ratio: 0.75, // Viewport gets 75%
                    first: Box::new(DockNode::leaf(panels::VIEWPORT)),
                    second: Box::new(
                        // Bottom: Hierarchy | Console
                        DockNode::Split {
                            direction: DockSplitDirection::Horizontal,
                            ratio: 0.25, // Hierarchy gets 25%
                            first: Box::new(DockNode::stack(vec![
                                panels::HIERARCHY.into(),
                                panels::ASSETS.into(),
                            ])),
                            second: Box::new(DockNode::leaf(panels::CONSOLE)),
                        },
                    ),
                },
            ),
            second: Box::new(DockNode::leaf(panels::INSPECTOR)),
        },
        floating: vec![],
    }
}

/// Creates a debug-focused layout with large console.
///
/// Layout structure:
/// ```text
/// ┌──────────┬───────────────────────┬──────────┐
/// │          │       Viewport        │          │
/// │ Hierarchy│                       │ Inspector│
/// │          │                       │          │
/// └──────────┴───────────────────────┴──────────┘
/// ┌─────────────────────────────────────────────┐
/// │                   Console                   │
/// │                   (large)                   │
/// └─────────────────────────────────────────────┘
/// ```
#[must_use]
pub fn debug_layout() -> DockLayout {
    DockLayout {
        root: DockNode::Split {
            direction: DockSplitDirection::Vertical,
            ratio: 0.6, // Top area gets 60%
            first: Box::new(
                // Top: Hierarchy | Viewport | Inspector
                DockNode::Split {
                    direction: DockSplitDirection::Horizontal,
                    ratio: 0.15, // Hierarchy 15%
                    first: Box::new(DockNode::stack(vec![
                        panels::HIERARCHY.into(),
                        panels::ASSETS.into(),
                    ])),
                    second: Box::new(
                        // Viewport | Inspector
                        DockNode::Split {
                            direction: DockSplitDirection::Horizontal,
                            ratio: 0.75, // Viewport 75% of remainder
                            first: Box::new(DockNode::leaf(panels::VIEWPORT)),
                            second: Box::new(DockNode::leaf(panels::INSPECTOR)),
                        },
                    ),
                },
            ),
            second: Box::new(DockNode::leaf(panels::CONSOLE)),
        },
        floating: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layout_has_all_panels() {
        let layout = default_layout();
        let panel_ids = layout.root.panel_ids();
        assert!(panel_ids.contains(&panels::HIERARCHY.to_string()));
        assert!(panel_ids.contains(&panels::ASSETS.to_string()));
        assert!(panel_ids.contains(&panels::VIEWPORT.to_string()));
        assert!(panel_ids.contains(&panels::CONSOLE.to_string()));
        assert!(panel_ids.contains(&panels::INSPECTOR.to_string()));
    }

    #[test]
    fn wide_viewport_layout_has_all_panels() {
        let layout = wide_viewport_layout();
        let panel_ids = layout.root.panel_ids();
        assert!(panel_ids.contains(&panels::VIEWPORT.to_string()));
        assert!(panel_ids.contains(&panels::INSPECTOR.to_string()));
        assert!(panel_ids.contains(&panels::CONSOLE.to_string()));
    }

    #[test]
    fn debug_layout_has_all_panels() {
        let layout = debug_layout();
        let panel_ids = layout.root.panel_ids();
        assert!(panel_ids.contains(&panels::VIEWPORT.to_string()));
        assert!(panel_ids.contains(&panels::CONSOLE.to_string()));
    }

    #[test]
    fn layout_preset_names() {
        assert_eq!(LayoutPreset::Standard.name(), "Standard");
        assert_eq!(LayoutPreset::WideViewport.name(), "Wide Viewport");
        assert_eq!(LayoutPreset::Debug.name(), "Debug");
    }

    #[test]
    fn layout_preset_creates_layout() {
        let layout = LayoutPreset::Standard.create_layout();
        assert!(!layout.root.is_empty());
    }
}
