//! The editor's integration tests, built as one test program so that the editor, egui and
//! wgpu are linked once for all of them. Each module was a test program of its own; the
//! files keep their places, so the paths that requirements name stay valid.
//!
//! The window test (`window.rs`) is a program of its own: it needs the main thread.

mod support;

#[path = "assets/main.rs"]
mod assets;
mod autosave;
mod autosave_rounds;
mod build_again;
mod build_game;
mod console;
mod dialogs;
mod environment;
mod file_menu;
#[path = "game_components/main.rs"]
mod game_components;
mod glow_of_lamp;
#[path = "hierarchy/main.rs"]
mod hierarchy;
mod identity_views;
mod import_progress;
#[path = "inspector/main.rs"]
mod inspector;
mod inspector_components;
mod inspector_physics;
mod layout;
mod menus;
mod model_thumbnails;
mod new_project_game;
mod new_scene;
mod notifications;
mod picture_sun;
#[path = "play_game/main.rs"]
mod play_game;
mod play_guidance;
mod play_mode;
mod project_browser;
mod project_settings;
mod save_dialogs;
mod save_failures;
mod scene_format;
mod scene_tab_look;
mod scene_tabs;
#[path = "session/main.rs"]
mod session;
mod shell;
mod status;
mod theme;
mod theme_widgets;
mod top_bar;
mod viewport;
mod viewport_renderer;
#[path = "viewport_tools/main.rs"]
mod viewport_tools;
