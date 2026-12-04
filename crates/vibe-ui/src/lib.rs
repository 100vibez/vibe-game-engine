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
//! - **Event System**: an event goes to the widget under the cursor, or to the focused
//!   widget for the keyboard. It is not passed on to a parent
//!
//! ## Example
//!
//! ```
//! use vibe_ui::prelude::*;
//! use vibe_ui::widget::Size;
//!
//! let mut ui = UiContext::new();
//! let button = ui.add_widget(Button::new("Click Me"));
//! ui.set_root(button);
//!
//! // Each frame: lay out for the size of the window, then fill the list of draw commands.
//! ui.layout(Size::new(1280.0, 720.0));
//! ui.draw();
//! assert!(!ui.draw_list().is_empty());
//! ```
//!
//! The context opens no window and owns no GPU device. The host passes window events to
//! [`UiContext::handle_event`] and draws the list with the types of [`render`].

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
