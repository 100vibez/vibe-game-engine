//! UI construction and layout.
//!
//! This module handles building the editor's UI structure:
//! - Main layout (toolbar, panels, viewport)
//! - Widget creation and configuration
//! - Theme application

use vibe_ui::layout::{Dimension, LayoutStyle};
use vibe_ui::prelude::*;
use vibe_ui::theme::Color;
use vibe_ui::widgets::dock_container::DockContainer;
use vibe_ui::widgets::menu::{Menu, MenuBar, MenuItem};
use vibe_ui::widgets::TabControl;

use crate::layout::panel_registry::panels;
use crate::layout::LayoutPreset;
use crate::panels::{AssetBrowser, ConsolePanel};

use super::EditorApp;

/// Editor color theme.
struct EditorColors {
    panel_bg: Color,
    header_bg: Color,
    border: Color,
    toolbar_bg: Color,
    button_bg: Color,
    button_text: Color,
    tool_active_bg: Color,
    splitter_color: Color,
    splitter_hover: Color,
}

impl EditorColors {
    fn new() -> Self {
        Self {
            panel_bg: Color::from_hex("#252526").expect("valid hex"),
            header_bg: Color::from_hex("#333333").expect("valid hex"),
            border: Color::from_hex("#3c3c3c").expect("valid hex"),
            toolbar_bg: Color::from_hex("#2d2d2d").expect("valid hex"),
            button_bg: Color::from_hex("#3c3c3c").expect("valid hex"),
            button_text: Color::WHITE,
            tool_active_bg: Color::from_hex("#0078d4").expect("valid hex"),
            splitter_color: Color::from_hex("#3c3c3c").expect("valid hex"), // Match border color
            splitter_hover: Color::from_hex("#0078d4").expect("valid hex"),
        }
    }
}

impl EditorApp {
    /// Builds the complete editor UI.
    ///
    /// This creates the entire UI structure including:
    /// - Top toolbar with file operations, tool buttons, and play controls
    /// - `DockContainer` with hierarchy, assets, viewport, console, inspector panels
    /// - Bottom status bar
    pub(crate) fn build_ui(&mut self) {
        let colors = EditorColors::new();

        // Root container - full window
        let root = self.ui.add_widget(
            Container::new().with_name("Root").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .width(Dimension::percent(1.0))
                    .height(Dimension::percent(1.0)),
            ),
        );
        self.ui.set_root(root);

        // Application menu bar (File, Edit, Window, Help)
        let menu_bar = self.build_menu_bar();
        let menu_bar_handle = self.ui.add_child(root, menu_bar);
        self.menu_bar = Some(menu_bar_handle);

        // Top toolbar
        self.build_toolbar(root, &colors);

        // Create panel widgets
        let hierarchy = self.build_hierarchy_panel(&colors);
        let asset_browser_panel = self.build_asset_browser_panel(&colors);
        let viewport_panel = self.build_viewport_panel();
        let console_container = self.build_console_panel(&colors);
        let inspector = self.build_inspector_panel(&colors);

        // Create DockContainer with layout from LayoutManager
        let dock_layout = self.layout_manager.current_layout().clone();
        let mut dock_container = DockContainer::new()
            .with_dock_layout(dock_layout)
            .with_splitter_color(colors.splitter_color)
            .with_splitter_hover_color(colors.splitter_hover)
            .with_layout_style(
                LayoutStyle::new()
                    .flex()
                    .flex_grow(1.0)
                    .width(Dimension::percent(1.0)),
            );

        // Register panels with DockContainer
        dock_container.set_panel_widget(panels::HIERARCHY, hierarchy);
        dock_container.set_panel_widget(panels::ASSETS, asset_browser_panel);
        dock_container.set_panel_widget(panels::VIEWPORT, viewport_panel);
        dock_container.set_panel_widget(panels::CONSOLE, console_container);
        dock_container.set_panel_widget(panels::INSPECTOR, inspector);

        let dock_handle = self.ui.add_child(root, dock_container);
        self.dock_container = Some(dock_handle);

        // Bottom status bar
        self.build_status_bar(root, &colors);
    }

    /// Builds the toolbar with tool buttons and play controls.
    fn build_toolbar(&mut self, root: WidgetHandle, colors: &EditorColors) {
        let button_height = 22.0;

        let toolbar = self.ui.add_child(
            root,
            Panel::new()
                .with_name("Toolbar")
                .with_background(colors.toolbar_bg)
                .with_border(colors.border)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::percent(1.0))
                        .height_px(34.0)
                        .padding_horizontal_px(12.0)
                        .padding_vertical_px(5.0)
                        .gap_px(12.0)
                        .items_center(),
                ),
        );

        // Tool mode button group
        let tool_group = self.ui.add_child(
            toolbar,
            Container::new()
                .with_name("ToolGroup")
                .with_layout(LayoutStyle::new().flex().row().gap_px(2.0).items_center()),
        );

        // Select tool (Q)
        let select_tool_button = self.ui.add_child(
            tool_group,
            Button::new("Sel")
                .with_layout(LayoutStyle::new().width_px(40.0).height_px(button_height))
                .with_background(colors.button_bg)
                .with_text_color(colors.button_text),
        );
        self.select_tool_button = Some(select_tool_button);

        // Move tool (W) - default active
        let move_tool_button = self.ui.add_child(
            tool_group,
            Button::new("Move")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(colors.tool_active_bg)
                .with_text_color(colors.button_text),
        );
        self.move_tool_button = Some(move_tool_button);

        // Rotate tool (E)
        let rotate_tool_button = self.ui.add_child(
            tool_group,
            Button::new("Rot")
                .with_layout(LayoutStyle::new().width_px(40.0).height_px(button_height))
                .with_background(colors.button_bg)
                .with_text_color(colors.button_text),
        );
        self.rotate_tool_button = Some(rotate_tool_button);

        // Scale tool (R)
        let scale_tool_button = self.ui.add_child(
            tool_group,
            Button::new("Scl")
                .with_layout(LayoutStyle::new().width_px(40.0).height_px(button_height))
                .with_background(colors.button_bg)
                .with_text_color(colors.button_text),
        );
        self.scale_tool_button = Some(scale_tool_button);

        // Play mode button group
        let play_group = self.ui.add_child(
            toolbar,
            Container::new()
                .with_name("PlayGroup")
                .with_layout(LayoutStyle::new().flex().row().gap_px(2.0).items_center()),
        );

        let play_button = self.ui.add_child(
            play_group,
            Button::new("Play")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(colors.button_bg)
                .with_text_color(colors.button_text),
        );
        self.play_button = Some(play_button);

        let pause_button = self.ui.add_child(
            play_group,
            Button::new("Pause")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(colors.button_bg)
                .with_text_color(colors.button_text),
        );
        self.pause_button = Some(pause_button);

        let stop_button = self.ui.add_child(
            play_group,
            Button::new("Stop")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(colors.button_bg)
                .with_text_color(colors.button_text),
        );
        self.stop_button = Some(stop_button);

        // Play state indicator
        let play_state_text = self.ui.add_child(
            toolbar,
            Text::new("[Edit Mode]").with_color(Color::from_hex("#707070").expect("valid hex")),
        );
        self.play_state_text = Some(play_state_text);
    }

    /// Builds the hierarchy panel.
    fn build_hierarchy_panel(&mut self, colors: &EditorColors) -> WidgetHandle {
        let hierarchy = self.ui.add_widget(
            Panel::new()
                .with_name("HierarchyPanel")
                .with_background(colors.panel_bg)
                .with_border(colors.border)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width(Dimension::percent(1.0))
                        .height(Dimension::percent(1.0)),
                ),
        );

        let header = self.ui.add_child(
            hierarchy,
            Panel::new()
                .with_name("HierarchyHeader")
                .with_background(colors.header_bg)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .items_center(),
                ),
        );
        self.ui.add_child(header, Text::new("Hierarchy"));

        let content = self.ui.add_child(
            hierarchy,
            Container::new().with_name("HierarchyContent").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .flex_grow(1.0)
                    .width(Dimension::percent(1.0))
                    .padding_px(4.0),
            ),
        );

        let tree = self.ui.add_child(
            content,
            Tree::new()
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::percent(1.0)),
                )
                .with_row_height(20.0)
                .with_indent(14.0),
        );
        self.hierarchy_tree = Some(tree);
        self.sync_hierarchy_tree();

        hierarchy
    }

    /// Builds the asset browser panel.
    fn build_asset_browser_panel(&mut self, colors: &EditorColors) -> WidgetHandle {
        let panel = self.ui.add_widget(
            Panel::new()
                .with_name("AssetBrowserPanel")
                .with_background(colors.panel_bg)
                .with_border(colors.border)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width(Dimension::percent(1.0))
                        .height(Dimension::percent(1.0)),
                ),
        );

        let header = self.ui.add_child(
            panel,
            Panel::new()
                .with_name("AssetBrowserHeader")
                .with_background(colors.header_bg)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .items_center(),
                ),
        );
        self.ui.add_child(header, Text::new("Assets"));

        let content = self.ui.add_child(
            panel,
            Container::new()
                .with_name("AssetBrowserContent")
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::percent(1.0))
                        .padding_px(4.0),
                ),
        );

        let asset_browser = self.ui.add_child(
            content,
            AssetBrowser::new(".")
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::percent(1.0)),
                )
                .with_row_height(20.0),
        );
        self.asset_browser = Some(asset_browser);

        panel
    }

    /// Builds the viewport panel.
    ///
    /// The viewport panel consists of:
    /// - A tab bar at the top (28px height) for switching between open scenes
    /// - A content container below (flex-grow: 1.0) for the 3D viewport
    fn build_viewport_panel(&mut self) -> WidgetHandle {
        // Outer container - Column layout for tab bar + viewport content
        let panel = self.ui.add_widget(
            Container::new().with_name("Viewport").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .width(Dimension::percent(1.0))
                    .height(Dimension::percent(1.0)),
            ),
        );

        // Scene tab bar - for switching between multiple open scenes
        // Using a distinct color (#3d3d50) so tab bar is visible even with no tabs
        let tab_bar_bg = Color::from_hex("#3d3d50").expect("valid hex color");
        let scene_tabs = self.ui.add_child(
            panel,
            TabControl::new()
                .with_name("SceneTabBar")
                .with_tab_height(28.0)
                .with_tab_bar_background(tab_bar_bg)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .width(Dimension::percent(1.0))
                        .height_px(28.0),
                ),
        );
        self.scene_tabs = Some(scene_tabs);

        // Viewport content container - holds the 3D viewport and overlays
        let viewport_content = self.ui.add_child(
            panel,
            Container::new().with_name("ViewportContent").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .flex_grow(1.0)
                    .width(Dimension::percent(1.0)),
            ),
        );

        // Tool mode indicator (simple text overlay)
        let tool_mode_text = self.ui.add_child(
            viewport_content,
            Text::new("Move (W)")
                .with_color(Color::new(1.0, 1.0, 1.0, 0.8))
                .with_layout(LayoutStyle::new().margin_px(8.0)),
        );
        self.tool_mode_text = Some(tool_mode_text);

        panel
    }

    /// Builds the console panel.
    fn build_console_panel(&mut self, colors: &EditorColors) -> WidgetHandle {
        let container = self.ui.add_widget(
            Panel::new()
                .with_name("ConsoleContainer")
                .with_background(colors.panel_bg)
                .with_border(colors.border)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width(Dimension::percent(1.0))
                        .height(Dimension::percent(1.0)),
                ),
        );
        self.console_panel_container = Some(container);

        let header = self.ui.add_child(
            container,
            Panel::new()
                .with_name("ConsoleHeader")
                .with_background(colors.header_bg)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .items_center(),
                ),
        );
        self.ui.add_child(header, Text::new("Console"));

        let content = self.ui.add_child(
            container,
            Container::new().with_name("ConsoleContent").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .flex_grow(1.0)
                    .width(Dimension::percent(1.0)),
            ),
        );

        let console_panel = self.ui.add_child(
            content,
            ConsolePanel::new()
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::percent(1.0)),
                )
                .with_row_height(18.0)
                .with_max_messages(1000),
        );
        self.console_panel = Some(console_panel);

        if let Some(cp) = self.ui.get_mut::<ConsolePanel>(console_panel) {
            cp.info("Vibe Editor initialized");
            cp.debug("Using DockContainer layout - drag splitters to resize!");
        }

        container
    }

    /// Builds the inspector panel.
    fn build_inspector_panel(&mut self, colors: &EditorColors) -> WidgetHandle {
        let inspector = self.ui.add_widget(
            Panel::new()
                .with_name("InspectorPanel")
                .with_background(colors.panel_bg)
                .with_border(colors.border)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width(Dimension::percent(1.0))
                        .height(Dimension::percent(1.0)),
                ),
        );

        let header = self.ui.add_child(
            inspector,
            Panel::new()
                .with_name("InspectorHeader")
                .with_background(colors.header_bg)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .items_center(),
                ),
        );
        self.ui.add_child(header, Text::new("Inspector"));

        let content = self.ui.add_child(
            inspector,
            Container::new().with_name("InspectorContent").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .flex_grow(1.0)
                    .width(Dimension::percent(1.0))
                    .padding_px(4.0),
            ),
        );
        self.inspector_content = Some(content);

        // Muted blue-gray for section headers (less saturated than bright cyan)
        let header_color = Color::from_hex("#2d4a5e").expect("valid hex");

        let property_grid = self.ui.add_child(
            content,
            PropertyGrid::new()
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::percent(1.0))
                        .min_height(Dimension::length(100.0)),
                )
                .with_row_height(24.0)
                .with_header_height(26.0)
                .with_label_ratio(0.35)
                .with_header_color(header_color)
                .with_section(
                    PropertySection::new("No Selection")
                        .with_expanded(true)
                        .with_property(
                            Property::new(
                                "",
                                PropertyValue::String("Select an entity to inspect".to_string()),
                            )
                            .with_readonly(true),
                        ),
                ),
        );
        self.property_grid = Some(property_grid);

        inspector
    }

    /// Builds the status bar.
    fn build_status_bar(&mut self, root: WidgetHandle, colors: &EditorColors) {
        let status_text_color = Color::from_hex("#b0b0b0").expect("valid hex");
        let separator_color = Color::from_hex("#606060").expect("valid hex");

        let status = self.ui.add_child(
            root,
            Panel::new()
                .with_name("StatusBar")
                .with_background(Color::from_hex("#1e1e1e").expect("valid hex"))
                .with_border(colors.border)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .gap_px(16.0)
                        .items_center(),
                ),
        );

        // Selection info text
        let status_selection_text = self.ui.add_child(
            status,
            Text::new("No selection")
                .with_color(status_text_color)
                .with_layout(LayoutStyle::new().width_px(180.0)),
        );
        self.status_selection_text = Some(status_selection_text);

        self.ui
            .add_child(status, Text::new("|").with_color(separator_color));

        // Entity count text
        let status_entity_count_text = self.ui.add_child(
            status,
            Text::new("Entities: 0")
                .with_color(status_text_color)
                .with_layout(LayoutStyle::new().width_px(100.0)),
        );
        self.status_entity_count_text = Some(status_entity_count_text);

        self.ui
            .add_child(status, Text::new("|").with_color(separator_color));

        // Camera position text
        let status_camera_text = self.ui.add_child(
            status,
            Text::new("Cam: (0.0, 0.0, 0.0)")
                .with_color(status_text_color)
                .with_layout(LayoutStyle::new().width_px(180.0)),
        );
        self.status_camera_text = Some(status_camera_text);

        self.ui
            .add_child(status, Text::new("|").with_color(separator_color));

        // Frame time / FPS text
        let status_fps_text = self.ui.add_child(
            status,
            Text::new("16.7ms (60 FPS)")
                .with_color(status_text_color)
                .with_layout(LayoutStyle::new().width_px(120.0)),
        );
        self.status_fps_text = Some(status_fps_text);
    }

    /// Builds the application menu bar with File, Edit, Window, Help menus.
    fn build_menu_bar(&self) -> MenuBar {
        #[cfg(target_os = "macos")]
        let cmd = "Cmd";
        #[cfg(not(target_os = "macos"))]
        let cmd = "Ctrl";

        // File menu
        let file_menu = Menu::new().with_items(vec![
            // Project operations
            MenuItem::action_with_shortcut(
                "file.new_project",
                "New Project...",
                format!("{}+Shift+N", cmd),
            ),
            MenuItem::action_with_shortcut(
                "file.open_project",
                "Open Project...",
                format!("{}+Shift+O", cmd),
            ),
            MenuItem::action_with_shortcut(
                "file.save_project",
                "Save Project",
                format!("{}+Shift+P", cmd),
            ),
            MenuItem::separator(),
            // Scene operations
            MenuItem::action_with_shortcut("file.new", "New Scene", format!("{}+N", cmd)),
            MenuItem::action_with_shortcut("file.open", "Open Scene...", format!("{}+O", cmd)),
            MenuItem::submenu(
                "file.recent",
                "Open Recent",
                self.build_recent_files_menu_items(),
            ),
            MenuItem::separator(),
            MenuItem::action_with_shortcut("file.save", "Save Scene", format!("{}+S", cmd)),
            MenuItem::action_with_shortcut(
                "file.save_as",
                "Save Scene As...",
                format!("{}+Shift+S", cmd),
            ),
            MenuItem::separator(),
            MenuItem::action("file.exit", "Exit"),
        ]);

        // Edit menu
        let edit_menu = Menu::new().with_items(vec![
            MenuItem::action_with_shortcut("edit.undo", "Undo", format!("{}+Z", cmd)),
            MenuItem::action_with_shortcut("edit.redo", "Redo", format!("{}+Y", cmd)),
            MenuItem::separator(),
            MenuItem::submenu(
                "edit.create",
                "Create",
                vec![
                    MenuItem::action("edit.create.empty", "Empty Entity"),
                    MenuItem::action("edit.create.cube", "Cube"),
                    MenuItem::action("edit.create.sphere", "Sphere"),
                    MenuItem::action("edit.create.plane", "Plane"),
                ],
            ),
            MenuItem::separator(),
            MenuItem::action_with_shortcut("edit.copy", "Copy", format!("{}+C", cmd)),
            MenuItem::action_with_shortcut("edit.paste", "Paste", format!("{}+V", cmd)),
            MenuItem::action_with_shortcut("edit.duplicate", "Duplicate", format!("{}+D", cmd)),
            MenuItem::action_with_shortcut("edit.delete", "Delete", "Del"),
            MenuItem::separator(),
            MenuItem::action_with_shortcut("edit.select_all", "Select All", format!("{}+A", cmd)),
        ]);

        // Window menu with layout presets
        let window_menu = Menu::new().with_items(vec![
            MenuItem::action_with_shortcut("window.console", "Console", "`"),
            MenuItem::action("window.inspector", "Inspector"),
            MenuItem::action("window.hierarchy", "Hierarchy"),
            MenuItem::action("window.assets", "Asset Browser"),
            MenuItem::separator(),
            MenuItem::submenu(
                "window.layout",
                "Layout",
                vec![
                    MenuItem::action("window.layout.standard", "Standard"),
                    MenuItem::action("window.layout.wide", "Wide Viewport"),
                    MenuItem::action("window.layout.debug", "Debug"),
                ],
            ),
            MenuItem::action("window.reset", "Reset Layout"),
        ]);

        // Help menu
        let help_menu = Menu::new().with_items(vec![
            MenuItem::action("help.docs", "Documentation"),
            MenuItem::action("help.github", "GitHub Repository"),
            MenuItem::separator(),
            MenuItem::action("help.about", "About Vibe Editor"),
        ]);

        MenuBar::new()
            .with_menu("File", file_menu)
            .with_menu("Edit", edit_menu)
            .with_menu("Window", window_menu)
            .with_menu("Help", help_menu)
            .with_layout(
                LayoutStyle::new()
                    .flex()
                    .row()
                    .width(Dimension::percent(1.0))
                    .height_px(26.0),
            )
    }

    /// Rebuilds the dock layout from the current `LayoutManager` state.
    ///
    /// This is called when a layout preset is applied or the layout is reset.
    /// It updates the `DockContainer`'s layout without rebuilding the entire UI.
    pub(crate) fn rebuild_dock_layout(&mut self) {
        if let Some(dock_handle) = self.dock_container {
            if let Some(dock_container) = self.ui.get_mut::<DockContainer>(dock_handle) {
                let new_layout = self.layout_manager.current_layout().clone();
                dock_container.set_dock_layout(new_layout);
                log::debug!("DockContainer layout updated from LayoutManager");
            }
        }
    }

    /// Applies a layout preset and saves to preferences.
    pub(crate) fn apply_layout_preset(&mut self, preset: LayoutPreset) {
        self.layout_manager.apply_preset(preset);
        self.rebuild_dock_layout();
        self.save_layout_to_preferences();
        log::info!("Applied {} layout preset", preset.name());
    }

    /// Saves the current layout to preferences.
    pub(crate) fn save_layout_to_preferences(&mut self) {
        if let Some(preset) = self.layout_manager.current_preset() {
            // Using a preset - save the preset name
            self.session.preferences.set_layout_preset(preset);
        } else {
            // Custom layout - save the full layout
            let layout = self.layout_manager.current_layout().clone();
            self.session.preferences.set_dock_layout(layout);
        }

        if let Err(e) = self.session.save_preferences() {
            log::error!("Failed to save layout preferences: {}", e);
        } else {
            log::debug!("Layout preferences saved");
        }
    }

    /// Syncs the `DockContainer`'s layout back to the `LayoutManager`.
    ///
    /// This should be called before saving preferences to capture any
    /// changes made by dragging splitters.
    pub(crate) fn sync_dock_layout_to_manager(&mut self) {
        if let Some(dock_handle) = self.dock_container {
            if let Some(dock_container) = self.ui.get::<DockContainer>(dock_handle) {
                let current_layout = dock_container.dock_layout().clone();
                // Update the layout manager with the current dock layout
                self.layout_manager.set_layout(current_layout);
            }
        }
    }

    /// Syncs and saves the current layout (call on app close).
    #[allow(dead_code)] // Will be called from window close handler in Phase 2
    pub(crate) fn save_current_layout(&mut self) {
        self.sync_dock_layout_to_manager();
        self.save_layout_to_preferences();
    }

    /// Builds the recent files submenu items.
    fn build_recent_files_menu_items(&self) -> Vec<MenuItem> {
        let recent_files = self.session.preferences.recent_files.get_recent();
        if recent_files.is_empty() {
            return vec![
                MenuItem::action("file.recent.none", "(No recent files)").with_enabled(false)
            ];
        }

        recent_files
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let display_name = path.file_name().map_or_else(
                    || path.to_string_lossy().to_string(),
                    |n| n.to_string_lossy().to_string(),
                );
                MenuItem::action(format!("file.recent.{i}"), &display_name)
            })
            .collect()
    }
}
