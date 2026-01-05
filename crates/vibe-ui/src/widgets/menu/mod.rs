//! Menu widgets - menubars, dropdown menus, and context menus.
//!
//! This module provides three main types:
//! - `MenuItem`: Individual menu entries (actions, separators, submenus)
//! - `Menu`: A vertical list of menu items (dropdown/context menu)
//! - `MenuBar`: A horizontal bar of menu titles

mod bar;
mod controller;
mod dropdown;
mod item;
mod layout;
mod render;

// Re-export public types
pub use bar::MenuBar;
pub use controller::MenuEvent;
pub use dropdown::Menu;
pub use item::{MenuItem, MenuItemKind};
