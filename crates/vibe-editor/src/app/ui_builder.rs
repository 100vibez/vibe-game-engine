//! UI construction and layout.
//!
//! This module handles building the editor's UI structure:
//! - Main layout (toolbar, panels, viewport)
//! - Widget creation and configuration
//! - Theme application

use vibe_ui::layout::{Dimension, LayoutStyle};
use vibe_ui::prelude::*;
use vibe_ui::theme::Color;
use vibe_ui::widgets::menu::{Menu, MenuBar, MenuItem};
use vibe_ui::widgets::split_panel::SplitPanel;

use crate::panels::{AssetBrowser, ConsolePanel};

use super::EditorApp;

impl EditorApp {
    /// Builds the complete editor UI.
    ///
    /// This creates the entire UI structure including:
    /// - Top toolbar with file operations, tool buttons, and play controls
    /// - Left hierarchy panel with entity tree
    /// - Center viewport and console
    /// - Right inspector panel with property grid
    /// - Bottom status bar
    pub(crate) fn build_ui(&mut self) {
        // Colors matching professional editors
        let panel_bg = Color::from_hex("#252526").unwrap();
        let header_bg = Color::from_hex("#333333").unwrap();
        let border_color = Color::from_hex("#3c3c3c").unwrap();
        let toolbar_bg = Color::from_hex("#2d2d2d").unwrap();

        // Root container - full window
        let root = self.ui.add_widget(
            Container::new().with_name("Root").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .width(Dimension::Percent(1.0))
                    .height(Dimension::Percent(1.0)),
            ),
        );
        self.ui.set_root(root);

        // Application menu bar (File, Edit, Window, Help)
        let menu_bar = self.build_menu_bar();
        let menu_bar_handle = self.ui.add_child(root, menu_bar);
        self.menu_bar = Some(menu_bar_handle);

        // Top toolbar - compact, professional
        let toolbar = self.ui.add_child(
            root,
            Panel::new()
                .with_name("Toolbar")
                .with_background(toolbar_bg)
                .with_border(border_color)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::Percent(1.0))
                        .height_px(32.0)
                        .padding_horizontal_px(8.0)
                        .padding_vertical_px(4.0)
                        .gap_px(6.0)
                        .items_center(),
                ),
        );

        // Consistent button styling for professional appearance
        // All buttons share the same base colors, sizes, and text styling
        let button_bg = Color::from_hex("#3c3c3c").unwrap(); // Standard button background
        let button_text = Color::WHITE; // Consistent text color for all buttons
        let tool_active_bg = Color::from_hex("#0078d4").unwrap(); // Accent blue for active tool
        let button_height = 22.0; // Consistent height for all toolbar buttons

        // Scene name indicator (file operations moved to menu bar)
        self.ui.add_child(
            toolbar,
            Text::new("Scene: (none)").with_color(Color::from_hex("#858585").unwrap()),
        );

        // Separator before tool mode buttons
        self.ui
            .add_child(toolbar, Text::new("|").with_color(border_color));

        // Tool mode button group (Select, Move, Rotate, Scale)
        // All use consistent base styling; only active tool is highlighted
        let tool_group = self.ui.add_child(
            toolbar,
            Container::new()
                .with_name("ToolGroup")
                .with_layout(LayoutStyle::new().flex().row().gap_px(4.0).items_center()),
        );

        // Select tool (Q) - Selection only, no gizmo
        let select_tool_button = self.ui.add_child(
            tool_group,
            Button::new("Sel")
                .with_layout(LayoutStyle::new().width_px(40.0).height_px(button_height))
                .with_background(button_bg)
                .with_text_color(button_text),
        );
        self.select_tool_button = Some(select_tool_button);

        // Move tool (W) - Translate gizmo (default active tool)
        let move_tool_button = self.ui.add_child(
            tool_group,
            Button::new("Move")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(tool_active_bg) // Active by default
                .with_text_color(button_text),
        );
        self.move_tool_button = Some(move_tool_button);

        // Rotate tool (E) - Rotation gizmo
        let rotate_tool_button = self.ui.add_child(
            tool_group,
            Button::new("Rot")
                .with_layout(LayoutStyle::new().width_px(40.0).height_px(button_height))
                .with_background(button_bg)
                .with_text_color(button_text),
        );
        self.rotate_tool_button = Some(rotate_tool_button);

        // Scale tool (R) - Scale gizmo
        let scale_tool_button = self.ui.add_child(
            tool_group,
            Button::new("Scl")
                .with_layout(LayoutStyle::new().width_px(40.0).height_px(button_height))
                .with_background(button_bg)
                .with_text_color(button_text),
        );
        self.scale_tool_button = Some(scale_tool_button);

        // Separator before play controls
        self.ui
            .add_child(toolbar, Text::new("|").with_color(border_color));

        // Play mode button group
        // All buttons use consistent styling; play button turns green when active
        let play_group = self.ui.add_child(
            toolbar,
            Container::new()
                .with_name("PlayGroup")
                .with_layout(LayoutStyle::new().flex().row().gap_px(4.0).items_center()),
        );

        let play_button = self.ui.add_child(
            play_group,
            Button::new("Play")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(button_bg)
                .with_text_color(button_text),
        );
        self.play_button = Some(play_button);

        let pause_button = self.ui.add_child(
            play_group,
            Button::new("Pause")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(button_bg)
                .with_text_color(button_text),
        );
        self.pause_button = Some(pause_button);

        let stop_button = self.ui.add_child(
            play_group,
            Button::new("Stop")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(button_bg)
                .with_text_color(button_text),
        );
        self.stop_button = Some(stop_button);

        // Separator before play state
        self.ui
            .add_child(toolbar, Text::new("|").with_color(border_color));

        // Play state indicator - the key fix for E-002
        let play_state_text = self.ui.add_child(
            toolbar,
            Text::new("[Edit Mode]")
                .with_color(Color::from_hex("#858585").unwrap())
                .with_layout(
                    LayoutStyle::new()
                        .width_px(80.0) // Wide enough for "[Edit Mode]"
                        .height_px(22.0),
                ),
        );
        self.play_state_text = Some(play_state_text);

        // =========================================================================
        // Main content area using SplitPanels for resizable layout
        // =========================================================================
        // Layout structure:
        //   MainSplit (horizontal, 20%)
        //   ├── First: LeftSplit (vertical, 50%)
        //   │   ├── First: HierarchyPanel
        //   │   └── Second: AssetBrowserPanel
        //   └── Second: RightSplit (horizontal, 78%)
        //       ├── First: CenterSplit (vertical, 80%)
        //       │   ├── First: ViewportPanel
        //       │   └── Second: ConsolePanel
        //       └── Second: InspectorPanel
        // =========================================================================

        // --- Create Hierarchy Panel (standalone, managed by SplitPanel) ---
        let hierarchy = self.ui.add_widget(
            Panel::new()
                .with_name("HierarchyPanel")
                .with_background(panel_bg)
                .with_border(border_color)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width(Dimension::Percent(1.0))
                        .height(Dimension::Percent(1.0)),
                ),
        );

        let _hierarchy_header = self.ui.add_child(
            hierarchy,
            Panel::new()
                .with_name("HierarchyHeader")
                .with_background(header_bg)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::Percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .items_center(),
                ),
        );
        self.ui.add_child(_hierarchy_header, Text::new("Hierarchy"));

        let hierarchy_content = self.ui.add_child(
            hierarchy,
            Container::new().with_name("HierarchyContent").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .flex_grow(1.0)
                    .width(Dimension::Percent(1.0))
                    .padding_px(4.0),
            ),
        );

        let tree = self.ui.add_child(
            hierarchy_content,
            Tree::new()
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0)),
                )
                .with_row_height(20.0)
                .with_indent(14.0),
        );
        self.hierarchy_tree = Some(tree);
        self.sync_hierarchy_tree();

        // --- Create Asset Browser Panel (standalone, managed by SplitPanel) ---
        let asset_browser_panel = self.ui.add_widget(
            Panel::new()
                .with_name("AssetBrowserPanel")
                .with_background(panel_bg)
                .with_border(border_color)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width(Dimension::Percent(1.0))
                        .height(Dimension::Percent(1.0)),
                ),
        );

        let _asset_browser_header = self.ui.add_child(
            asset_browser_panel,
            Panel::new()
                .with_name("AssetBrowserHeader")
                .with_background(header_bg)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::Percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .items_center(),
                ),
        );
        self.ui
            .add_child(_asset_browser_header, Text::new("Assets"));

        let asset_browser_content = self.ui.add_child(
            asset_browser_panel,
            Container::new()
                .with_name("AssetBrowserContent")
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0))
                        .padding_px(4.0),
                ),
        );

        let asset_browser = self.ui.add_child(
            asset_browser_content,
            AssetBrowser::new(".")
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0)),
                )
                .with_row_height(20.0),
        );
        self.asset_browser = Some(asset_browser);

        // --- Create Viewport Panel (standalone, managed by SplitPanel) ---
        let viewport_panel = self.ui.add_widget(
            Container::new().with_name("Viewport").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .width(Dimension::Percent(1.0))
                    .height(Dimension::Percent(1.0)),
            ),
        );

        let tool_mode_text = self.ui.add_child(
            viewport_panel,
            Text::new("Move (W)")
                .with_color(Color::from_hex("#ffffff").unwrap())
                .with_layout(LayoutStyle::new().padding_px(8.0)),
        );
        self.tool_mode_text = Some(tool_mode_text);

        // --- Create Console Panel (standalone, managed by SplitPanel) ---
        let console_container = self.ui.add_widget(
            Panel::new()
                .with_name("ConsoleContainer")
                .with_background(panel_bg)
                .with_border(border_color)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width(Dimension::Percent(1.0))
                        .height(Dimension::Percent(1.0)),
                ),
        );
        self.console_panel_container = Some(console_container);

        let _console_header = self.ui.add_child(
            console_container,
            Panel::new()
                .with_name("ConsoleHeader")
                .with_background(header_bg)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::Percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .items_center(),
                ),
        );
        self.ui.add_child(_console_header, Text::new("Console"));

        let console_content = self.ui.add_child(
            console_container,
            Container::new().with_name("ConsoleContent").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .flex_grow(1.0)
                    .width(Dimension::Percent(1.0)),
            ),
        );

        let console_panel = self.ui.add_child(
            console_content,
            ConsolePanel::new()
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0)),
                )
                .with_row_height(18.0)
                .with_max_messages(1000),
        );
        self.console_panel = Some(console_panel);

        if let Some(cp) = self.ui.get_mut::<ConsolePanel>(console_panel) {
            cp.info("Vibe Editor initialized");
            cp.debug("Console panel ready - drag splitters to resize!");
        }

        // --- Create Inspector Panel (standalone, managed by SplitPanel) ---
        let inspector = self.ui.add_widget(
            Panel::new()
                .with_name("InspectorPanel")
                .with_background(panel_bg)
                .with_border(border_color)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width(Dimension::Percent(1.0))
                        .height(Dimension::Percent(1.0)),
                ),
        );

        let _inspector_header = self.ui.add_child(
            inspector,
            Panel::new()
                .with_name("InspectorHeader")
                .with_background(header_bg)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::Percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .items_center(),
                ),
        );
        self.ui.add_child(_inspector_header, Text::new("Inspector"));

        let inspector_content = self.ui.add_child(
            inspector,
            Container::new().with_name("InspectorContent").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .flex_grow(1.0)
                    .width(Dimension::Percent(1.0))
                    .padding_px(4.0),
            ),
        );
        self.inspector_content = Some(inspector_content);

        let property_grid = self.ui.add_child(
            inspector_content,
            PropertyGrid::new()
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0))
                        .min_height(Dimension::Length(100.0)),
                )
                .with_row_height(22.0)
                .with_header_height(26.0)
                .with_label_ratio(0.35)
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

        // =========================================================================
        // Build SplitPanel hierarchy (innermost first, then compose outward)
        // =========================================================================

        // Left split: Hierarchy | Assets (vertical)
        let left_split = self.ui.add_widget(
            SplitPanel::vertical()
                .with_ratio(0.5)
                .with_first(hierarchy)
                .with_second(asset_browser_panel)
                .with_splitter_color(border_color)
                .with_splitter_hover_color(Color::from_hex("#0078d4").unwrap()),
        );

        // Center split: Viewport | Console (vertical)
        let center_split = self.ui.add_widget(
            SplitPanel::vertical()
                .with_ratio(0.75)
                .with_first(viewport_panel)
                .with_second(console_container)
                .with_splitter_color(border_color)
                .with_splitter_hover_color(Color::from_hex("#0078d4").unwrap()),
        );

        // Right split: Center | Inspector (horizontal)
        let right_split = self.ui.add_widget(
            SplitPanel::horizontal()
                .with_ratio(0.78)
                .with_first(center_split)
                .with_second(inspector)
                .with_splitter_color(border_color)
                .with_splitter_hover_color(Color::from_hex("#0078d4").unwrap()),
        );

        // Main split: Left | Right (horizontal)
        let _main_split = self.ui.add_child(
            root,
            SplitPanel::horizontal()
                .with_ratio(0.18)
                .with_first(left_split)
                .with_second(right_split)
                .with_splitter_color(border_color)
                .with_splitter_hover_color(Color::from_hex("#0078d4").unwrap())
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0)),
                ),
        );

        // Bottom panel - Status bar (24px height with muted background)
        let status = self.ui.add_child(
            root,
            Panel::new()
                .with_name("StatusBar")
                .with_background(Color::from_hex("#1e1e1e").unwrap()) // Muted background
                .with_border(border_color)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::Percent(1.0))
                        .height_px(24.0)
                        .padding_horizontal_px(8.0)
                        .gap_px(16.0)
                        .items_center(),
                ),
        );

        let status_text_color = Color::from_hex("#a0a0a0").unwrap(); // Muted text color
        let separator_color = Color::from_hex("#505050").unwrap(); // Separator color

        // Selection info text
        let status_selection_text = self.ui.add_child(
            status,
            Text::new("No selection")
                .with_color(status_text_color)
                .with_layout(LayoutStyle::new().width_px(180.0)),
        );
        self.status_selection_text = Some(status_selection_text);

        // Separator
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

        // Separator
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

        // Separator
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
        // Detect platform for shortcut display
        #[cfg(target_os = "macos")]
        let cmd = "Cmd";
        #[cfg(not(target_os = "macos"))]
        let cmd = "Ctrl";

        // File menu
        let file_menu = Menu::new().with_items(vec![
            MenuItem::action_with_shortcut("file.new", "New Scene", format!("{}+N", cmd)),
            MenuItem::action_with_shortcut("file.open", "Open...", format!("{}+O", cmd)),
            MenuItem::submenu(
                "file.recent",
                "Open Recent",
                self.build_recent_files_menu_items(),
            ),
            MenuItem::separator(),
            MenuItem::action_with_shortcut("file.save", "Save", format!("{}+S", cmd)),
            MenuItem::action_with_shortcut(
                "file.save_as",
                "Save As...",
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

        // Window menu
        let window_menu = Menu::new().with_items(vec![
            MenuItem::action_with_shortcut("window.console", "Console", "`"),
            MenuItem::action("window.inspector", "Inspector"),
            MenuItem::action("window.hierarchy", "Hierarchy"),
            MenuItem::action("window.assets", "Asset Browser"),
            MenuItem::separator(),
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
                    .width(Dimension::Percent(1.0))
                    .height_px(26.0),
            )
    }

    /// Builds the recent files submenu items.
    fn build_recent_files_menu_items(&self) -> Vec<MenuItem> {
        let recent_files = self.preferences.recent_files.get_recent();
        if recent_files.is_empty() {
            return vec![
                MenuItem::action("file.recent.none", "(No recent files)").with_enabled(false)
            ];
        }

        recent_files
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let display_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string_lossy().to_string());
                MenuItem::action(&format!("file.recent.{}", i), &display_name)
            })
            .collect()
    }
}
