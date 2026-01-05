//! Menu widgets - menubars, dropdown menus, and context menus.
//!
//! This module provides three main types:
//! - `MenuItem`: Individual menu entries (actions, separators, submenus)
//! - `Menu`: A vertical list of menu items (dropdown/context menu)
//! - `MenuBar`: A horizontal bar of menu titles

pub mod bar;
pub mod controller;
pub mod dropdown;
pub mod item;
pub mod layout;
pub mod render;

// Re-export public types for convenience
pub use bar::MenuBar;
pub use dropdown::Menu;
pub use item::{MenuEvent, MenuItem, MenuItemKind};
