//! # Vibe UI
//!
//! A retained-mode GUI framework built on top of `vibe-renderer`.
//!
//! ## Overview
//!
//! `vibe-ui` provides a complete widget system for building editor interfaces
//! and game UI. It renders directly via wgpu, enabling seamless integration
//! with 3D viewports.
//!
//! ## Architecture
//!
//! - **Retained Mode**: Widgets maintain state between frames
//! - **Layout Engine**: CSS Flexbox/Grid via `taffy`
//! - **Text Rendering**: GPU-accelerated via `glyphon`
//! - **Event System**: Capture/bubble propagation model
//!
//! ## Example
//!
//! ```ignore
//! use vibe_ui::prelude::*;
//!
//! let mut ui = UiContext::new(device, queue, surface_format);
//!
//! // Create a button
//! let button = ui.add_widget(Button::new("Click Me"));
//!
//! // Handle events
//! if ui.widget::<Button>(button).was_clicked() {
//!     println!("Button clicked!");
//! }
//!
//! // Render
//! ui.layout(window_size);
//! ui.render(&mut render_pass);
//! ```

// UI code commonly uses these patterns that clippy warns about
#![allow(
    clippy::cast_precision_loss,         // layout math often involves int -> float
    clippy::cast_possible_truncation,    // f64 -> f32 from taffy
    clippy::cast_sign_loss,              // coordinates can be safely cast
    clippy::cast_possible_wrap,          // screen size u32 -> i32 is safe
    clippy::too_many_arguments,          // widget draw functions need many params
    clippy::too_many_lines,              // complex widget methods are often long
    clippy::similar_names,               // x, y, w, h, etc.
    clippy::doc_markdown,                // taffy, wgpu, etc.
    clippy::struct_excessive_bools,      // UI widgets often have many bool state flags
    clippy::return_self_not_must_use,    // builder patterns in widgets
    clippy::unused_self,                 // trait methods require &self even when not used
    clippy::self_only_used_in_recursion, // recursive tree traversal methods
    clippy::default_trait_access,        // Default::default() is fine for wgpu types
    clippy::match_same_arms              // UI event handling often has similar arms
)]

pub mod context;
pub mod draw;
pub mod event;
pub mod handle;
pub mod layout;
pub mod theme;
pub mod widget;

pub mod render;
pub mod widgets;

// Re-exports
pub use context::UiContext;
pub use draw::{DrawCommand, DrawList};
pub use event::{CursorIcon, EventResponse, UiEvent};
pub use handle::WidgetHandle;
pub use layout::LayoutStyle;
pub use theme::Theme;
pub use widget::{Widget, WidgetBase};

/// Prelude module for convenient imports.
pub mod prelude {
    pub use crate::context::UiContext;
    pub use crate::draw::{DrawCommand, DrawList};
    pub use crate::event::{
        ButtonState, CursorIcon, EventResponse, Modifiers, MouseButton, UiEvent,
    };
    pub use crate::handle::WidgetHandle;
    pub use crate::layout::LayoutStyle;
    pub use crate::theme::Theme;
    pub use crate::widget::{Widget, WidgetBase};

    // Widgets
    pub use crate::widgets::button::Button;
    pub use crate::widgets::container::Container;
    pub use crate::widgets::panel::Panel;
    pub use crate::widgets::propertygrid::{
        Property, PropertyEvent, PropertyGrid, PropertySection, PropertyValue,
    };
    pub use crate::widgets::scrollview::ScrollView;
    pub use crate::widgets::text::Text;
    pub use crate::widgets::textbox::TextBox;
    pub use crate::widgets::tree::{Tree, TreeEvent, TreeNode, TreeNodeId};

    // Layout widgets
    pub use crate::widgets::split_panel::{SplitDirection, SplitPanel, SplitRatioChangedEvent};
    pub use crate::widgets::tab_control::{Tab, TabChangedEvent, TabClosedEvent, TabControl};

    // Docking widgets
    pub use crate::widgets::dock_container::{
        DockContainer, DockLayout, DockNode, DockSide, DockSplitDirection, DropZone,
        FloatingBounds, FloatingPanel, PanelId,
    };

    // Re-export commonly used types
    pub use glam::{Vec2, Vec4};
}
