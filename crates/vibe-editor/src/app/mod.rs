//! Editor application and main loop.
//!
//! This module contains the main `EditorApp` struct and its implementation.
//! The implementation is split across several submodules for maintainability:
//!
//! - `context_menus`: Context menu handling
//! - `event_handler`: Key code conversion and event helpers
//! - `input`: Mouse and keyboard input handling, camera navigation
//! - `menus`: Application menu bar event handling
//! - `panel_sync`: Panel synchronization (hierarchy tree, inspector, etc.)
//! - `playmode`: Play/pause/stop controls and status bar
//! - `prefs`: Preferences saving and loading
//! - `render_state`: GPU render state management
//! - `renderer`: 3D viewport rendering helpers
//! - `scene_ops`: Scene/entity operations and command history
//! - `tools`: Gizmo/tool state and viewport picking
//! - `ui_builder`: UI construction
//! - `windowing`: Window lifecycle and `ApplicationHandler` impl

// Submodules
mod context_menus;
pub mod event_handler;
mod input;
mod menus;
pub mod panel_sync;
mod playmode;
mod prefs;
pub mod render_state;
pub mod renderer;
mod scene_ops;
mod tools;
pub mod ui_builder;
mod windowing;

// Re-export RenderState for use in this module
use render_state::RenderState;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec2;
use uuid::Uuid;
use winit::{
    event::Modifiers as WinitModifiers,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

use vibe_ui::prelude::*;

use crate::commands::CommandHistory;
use crate::context_menu::ContextMenuState;
use crate::gizmo::GizmoMode;
use crate::layout::LayoutManager;
use crate::preferences::EditorPreferences;
use crate::state::EditorState;
use crate::thumbnails::ThumbnailCache;
use crate::viewport::Viewport3D;

/// The main editor application.
pub struct EditorApp {
    /// Window handle.
    pub(crate) window: Option<Arc<Window>>,

    /// wgpu instance.
    instance: wgpu::Instance,

    /// Render state (created after window).
    pub(crate) render_state: Option<RenderState>,

    /// UI context.
    pub(crate) ui: UiContext,

    /// Separate draw list for menu overlay (rendered on top of everything).
    pub(crate) overlay_draw_list: vibe_ui::draw::DrawList,

    /// Editor state (scene, selection, etc.).
    pub(crate) state: EditorState,

    /// 3D viewport.
    pub(crate) viewport: Option<Viewport3D>,

    /// Current mouse position.
    pub(crate) mouse_position: Vec2,

    /// Last mouse position (for delta calculation).
    pub(crate) last_mouse_position: Vec2,

    /// Whether the left mouse button is held (for Alt+LMB orbit).
    pub(crate) left_mouse_held: bool,

    /// Whether the right mouse button is held (for Alt+RMB zoom).
    pub(crate) right_mouse_held: bool,

    /// Whether the middle mouse button is held (for Alt+MMB pan).
    pub(crate) middle_mouse_held: bool,

    /// Whether the mouse is currently in the viewport area.
    pub(crate) mouse_in_viewport: bool,

    /// Handle to the hierarchy tree widget.
    pub(crate) hierarchy_tree: Option<WidgetHandle>,

    /// Handle to the property grid widget in the inspector.
    pub(crate) property_grid: Option<WidgetHandle>,

    /// Handle to the inspector content container (for dynamic updates).
    pub(crate) inspector_content: Option<WidgetHandle>,

    /// Mapping from `TreeNodeId` to entity Uuid (for selection sync).
    pub(crate) tree_node_to_entity: HashMap<u64, Uuid>,

    /// Currently displayed entity in the inspector.
    pub(crate) inspected_entity: Option<Uuid>,

    /// Window scale factor (for HiDPI/Retina displays).
    pub(crate) scale_factor: f64,

    /// Current gizmo mode (Select, Translate, Rotate, Scale).
    pub(crate) gizmo_mode: GizmoMode,

    /// Handle to the Select tool button widget.
    pub(crate) select_tool_button: Option<WidgetHandle>,

    /// Handle to the Move tool button widget.
    pub(crate) move_tool_button: Option<WidgetHandle>,

    /// Handle to the Rotate tool button widget.
    pub(crate) rotate_tool_button: Option<WidgetHandle>,

    /// Handle to the Scale tool button widget.
    pub(crate) scale_tool_button: Option<WidgetHandle>,

    /// Handle to the tool mode indicator text widget in the viewport.
    pub(crate) tool_mode_text: Option<WidgetHandle>,

    /// Handle to the console panel widget.
    pub(crate) console_panel: Option<WidgetHandle>,

    /// Handle to the console panel container (for visibility toggle).
    pub(crate) console_panel_container: Option<WidgetHandle>,

    /// Whether the console panel is visible.
    pub(crate) show_console: bool,

    /// Handle to the asset browser widget.
    pub(crate) asset_browser: Option<WidgetHandle>,

    /// Thumbnail cache for asset browser image previews.
    pub(crate) thumbnail_cache: ThumbnailCache,

    /// Handle to the play button widget.
    pub(crate) play_button: Option<WidgetHandle>,

    /// Handle to the pause button widget.
    pub(crate) pause_button: Option<WidgetHandle>,

    /// Handle to the stop button widget.
    pub(crate) stop_button: Option<WidgetHandle>,

    /// Handle to the play state indicator text widget.
    pub(crate) play_state_text: Option<WidgetHandle>,

    // Status bar widget handles
    /// Handle to the status bar selection text widget.
    pub(crate) status_selection_text: Option<WidgetHandle>,

    /// Handle to the status bar entity count text widget.
    pub(crate) status_entity_count_text: Option<WidgetHandle>,

    /// Handle to the status bar camera position text widget.
    pub(crate) status_camera_text: Option<WidgetHandle>,

    /// Handle to the status bar frame time/FPS text widget.
    pub(crate) status_fps_text: Option<WidgetHandle>,

    /// Last frame time for FPS calculation.
    pub(crate) last_frame_time: Option<Instant>,

    /// Smoothed frame time in milliseconds (exponential moving average).
    pub(crate) smoothed_frame_time_ms: f32,

    /// Command history for undo/redo support.
    pub(crate) command_history: CommandHistory,

    /// Current keyboard modifier state (Ctrl, Shift, Alt, etc.).
    pub(crate) keyboard_modifiers: WinitModifiers,

    /// Context menu state.
    pub(crate) context_menu: ContextMenuState,

    /// Handle to the context menu widget (if open).
    pub(crate) context_menu_widget: Option<WidgetHandle>,

    /// Handle to the application menu bar.
    pub(crate) menu_bar: Option<WidgetHandle>,

    /// Editor preferences (persisted between sessions).
    pub(crate) preferences: EditorPreferences,

    /// Whether exit has been requested (e.g., from File > Exit menu).
    pub(crate) exit_requested: bool,

    /// Last autosave time (for checking autosave interval).
    pub(crate) last_autosave_time: Option<Instant>,

    /// Layout manager for dock panel configuration.
    pub(crate) layout_manager: LayoutManager,

    /// Handle to the dock container widget.
    pub(crate) dock_container: Option<WidgetHandle>,
}

impl EditorApp {
    /// Creates a new editor application.
    pub fn new() -> Self {
        // Load preferences from disk (or use defaults)
        let preferences = EditorPreferences::load();
        log::info!(
            "Loaded preferences: {}x{} window, {} recent files",
            preferences.window_width,
            preferences.window_height,
            preferences.recent_files.len()
        );

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        Self {
            window: None,
            instance,
            render_state: None,
            ui: UiContext::new(),
            overlay_draw_list: vibe_ui::draw::DrawList::new(),
            state: EditorState::new(),
            viewport: None,
            mouse_position: Vec2::ZERO,
            last_mouse_position: Vec2::ZERO,
            left_mouse_held: false,
            right_mouse_held: false,
            middle_mouse_held: false,
            mouse_in_viewport: false,
            hierarchy_tree: None,
            property_grid: None,
            inspector_content: None,
            tree_node_to_entity: HashMap::new(),
            inspected_entity: None,
            scale_factor: 1.0,
            gizmo_mode: GizmoMode::Translate, // Default to translate mode
            select_tool_button: None,
            move_tool_button: None,
            rotate_tool_button: None,
            scale_tool_button: None,
            tool_mode_text: None,
            console_panel: None,
            console_panel_container: None,
            show_console: true, // Console visible by default
            asset_browser: None,
            thumbnail_cache: ThumbnailCache::new(),
            play_button: None,
            pause_button: None,
            stop_button: None,
            play_state_text: None,
            status_selection_text: None,
            status_entity_count_text: None,
            status_camera_text: None,
            status_fps_text: None,
            last_frame_time: None,
            smoothed_frame_time_ms: 16.67, // Start with ~60 FPS estimate
            command_history: CommandHistory::new(100),
            keyboard_modifiers: WinitModifiers::default(),
            context_menu: ContextMenuState::new(),
            context_menu_widget: None,
            menu_bar: None,
            exit_requested: false,
            last_autosave_time: None,
            layout_manager: Self::create_layout_manager(&preferences),
            preferences,
            dock_container: None,
        }
    }

    /// Creates a `LayoutManager` from saved preferences.
    fn create_layout_manager(preferences: &EditorPreferences) -> LayoutManager {
        // If there's a saved custom layout, use it
        if let Some(layout) = &preferences.dock_layout {
            log::info!("Loaded custom dock layout from preferences");
            LayoutManager::with_layout(layout.clone())
        } else if let Some(preset) = preferences.layout_preset {
            log::info!("Loaded layout preset {preset:?} from preferences");
            LayoutManager::with_preset(preset)
        } else {
            log::info!("Using default layout");
            LayoutManager::new()
        }
    }

    /// Runs the editor application.
    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let event_loop = EventLoop::new()?;
        event_loop.set_control_flow(ControlFlow::Poll);

        let mut app = EditorApp::new();
        event_loop.run_app(&mut app)?;

        Ok(())
    }

    /// Initializes the render state after window creation.
    pub(crate) fn init_render_state(&mut self, window: Arc<Window>) {
        let size = window.inner_size();

        // Create surface
        let surface = self
            .instance
            .create_surface(window.clone())
            .expect("Failed to create surface");

        // Request adapter
        let adapter =
            pollster::block_on(self.instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            }))
            .expect("Failed to find GPU adapter");

        log::info!("Using GPU: {}", adapter.get_info().name);

        // Create device and queue
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Editor Device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: Default::default(),
            trace: Default::default(),
            experimental_features: Default::default(),
        }))
        .expect("Failed to create device");

        let device = Arc::new(device);
        let queue = Arc::new(queue);

        // Configure surface
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(surface_caps.formats[0]);

        // Prefer Opaque alpha mode - don't let desktop show through
        let alpha_mode = if surface_caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::Opaque)
        {
            wgpu::CompositeAlphaMode::Opaque
        } else {
            surface_caps.alpha_modes[0]
        };

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        // Create 3D viewport
        let viewport = Viewport3D::new(&device, &queue, surface_format, size.width, size.height);

        // Create UI pipeline
        let ui_pipeline = vibe_ui::render::UiPipeline::new(&device, surface_format);

        // Create text renderer
        let text_renderer = vibe_ui::render::TextRenderer::new(&device, &queue, surface_format);

        // Create grid renderer for main surface rendering
        let grid_renderer = crate::grid::GridRenderer::new(&device, surface_format);

        // Create entity renderer for scene entities
        let entity_renderer = crate::entity_renderer::EntityRenderer::new(&device, surface_format);

        // Create gizmo renderer for transform gizmos
        let gizmo_renderer = crate::gizmo::GizmoRenderer::new(&device, surface_format);

        // Create depth texture for 3D rendering
        let (depth_texture, depth_view) =
            RenderState::create_depth_texture(&device, size.width, size.height);

        self.render_state = Some(RenderState {
            surface,
            device,
            queue,
            config,
            ui_pipeline,
            text_renderer,
            grid_renderer,
            entity_renderer,
            gizmo_renderer,
            depth_texture,
            depth_view,
        });
        self.viewport = Some(viewport);

        // Build initial UI
        self.build_ui();
    }

    /// Finds the viewport widget and returns its bounds.
    pub(crate) fn find_viewport_bounds(&self) -> Option<vibe_ui::widget::Rect> {
        // Try DockContainer's panel_bounds first (preferred method)
        if let Some(dock_handle) = self.dock_container {
            if let Some(dock) = self
                .ui
                .get::<vibe_ui::widgets::dock_container::DockContainer>(dock_handle)
            {
                if let Some(bounds) = dock.panel_bounds("viewport") {
                    if bounds.width > 0.0 && bounds.height > 0.0 {
                        log::debug!(
                            "Viewport bounds from DockContainer: x={}, y={}, w={}, h={}",
                            bounds.x,
                            bounds.y,
                            bounds.width,
                            bounds.height
                        );
                        return Some(bounds);
                    }
                    log::warn!("DockContainer returned zero-size viewport bounds: {bounds:?}");
                } else {
                    log::warn!("DockContainer.panel_bounds('viewport') returned None");
                }
            } else {
                log::warn!("Could not get DockContainer from handle");
            }
        } else {
            log::warn!("No dock_container handle set");
        }

        // Fallback: recursively search for widget named "Viewport"
        let root = self.ui.root();
        let result = self.find_widget_by_name_recursive(root, "Viewport");
        if result.is_none() {
            log::warn!("Viewport widget not found in widget tree (fallback search)");
        } else if let Some(rect) = &result {
            if rect.width == 0.0 || rect.height == 0.0 {
                log::warn!("Viewport has zero dimensions (fallback): {rect:?}");
            } else {
                log::debug!(
                    "Viewport bounds from fallback search: x={}, y={}, w={}, h={}",
                    rect.x,
                    rect.y,
                    rect.width,
                    rect.height
                );
            }
        }
        result
    }

    /// Recursively searches for a widget by name and returns its rect.
    fn find_widget_by_name_recursive(
        &self,
        handle: vibe_ui::handle::WidgetHandle,
        name: &str,
    ) -> Option<vibe_ui::widget::Rect> {
        if let Some(widget) = self.ui.widget(handle) {
            let base = widget.base();
            if base.name == name {
                return Some(base.rect);
            }
            for &child in &base.children {
                if let Some(rect) = self.find_widget_by_name_recursive(child, name) {
                    return Some(rect);
                }
            }
        }
        None
    }
}

impl Default for EditorApp {
    fn default() -> Self {
        Self::new()
    }
}
