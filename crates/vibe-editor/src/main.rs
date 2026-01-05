//! Vibe Editor - Visual scene editor for Vibe Game Engine.

// Editor uses patterns similar to renderer and UI code
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_arguments,
    clippy::similar_names,
    // Editor defines types/functions for future use (inspector, commands, etc.)
    dead_code,
    // Editor uses nested functions for recursive tree building
    clippy::items_after_statements,
    // Path debug formatting is useful in log messages
    clippy::uninlined_format_args,
    // Editor functions often take by value for API consistency
    clippy::needless_pass_by_value,
    // Small Copy types by reference is common in editor APIs
    clippy::trivially_copy_pass_by_ref,
    // Explicit match for early returns is clearer in editor code
    clippy::manual_let_else,
    // FNV hash constants are well-known values
    clippy::unreadable_literal,
    // Debug formatting in logs is intentional for paths
    clippy::use_debug,
    // Long functions are acceptable for complex editor logic
    clippy::too_many_lines,
    // Match arms with same body are clearer when explicitly listed
    clippy::match_same_arms,
    // Struct booleans are common in editor state
    clippy::struct_excessive_bools,
    // Method self not always used is common in trait impls
    clippy::unused_self,
    // Field names like viewport_bounds are clear
    clippy::struct_field_names,
    // Default::default() is fine for wgpu types
    clippy::default_trait_access,
    // Clone assignment is fine for editor code simplicity
    clippy::assigning_clones,
    // Wildcard patterns are intentional for extensibility
    clippy::match_wildcard_for_single_variants,
    // Debug format in log macros is intentional for paths
    clippy::unnecessary_debug_formatting,
    // Vec creation with push is clearer in some cases
    clippy::vec_init_then_push,
    // to_* methods can take &self when used as filters
    clippy::wrong_self_convention,
    // Builder-style initialization is common
    clippy::field_reassign_with_default,
    // Closures improve readability for map operations
    clippy::redundant_closure_for_method_calls
)]

mod app;
mod commands;
mod context_menu;
mod entity_renderer;
mod gizmo;
mod grid;
pub mod layout;
mod panels;
mod picking;
pub mod preferences;
mod state;
pub mod thumbnails;
mod viewport;

use app::EditorApp;

fn main() {
    // Initialize logging
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp(None)
        .init();

    log::info!("Starting Vibe Editor");

    // Run the editor
    if let Err(e) = EditorApp::run() {
        log::error!("Editor error: {e}");
        std::process::exit(1);
    }
}
