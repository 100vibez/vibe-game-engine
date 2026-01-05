//! Editor application and main loop.
//!
//! This module contains the main `EditorApp` struct and its implementation.
//! Helper modules are organized in submodules:
//!
//! - `event_handler`: Key code conversion and event helpers
//! - `panel_sync`: Panel synchronization trait definitions
//! - `render_state`: GPU render state management
//! - `renderer`: 3D viewport rendering helpers
//! - `ui_builder`: UI construction trait definitions

// Submodules
pub mod event_handler;
pub mod panel_sync;
pub mod render_state;
pub mod renderer;
pub mod ui_builder;

// Re-export RenderState for use in this module
use render_state::RenderState;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec2;
use uuid::Uuid;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{
        ElementState, Modifiers as WinitModifiers, MouseButton as WinitMouseButton, WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::PhysicalKey,
    window::{CursorIcon, Window, WindowId},
};

use vibe_ui::event::{ButtonState, Modifiers as UiModifiers, MouseButton};
use vibe_ui::prelude::*;
use vibe_ui::render::{TextRenderer, UiPipeline};

use crate::commands::{
    Command, CommandHistory, CreateEntityCommand, DeleteEntityCommand, PasteEntitiesCommand,
    RenameEntityCommand, TransformChangeCommand,
};
use crate::context_menu::{
    process_menu_action, ContextMenuEvent, ContextMenuKind, ContextMenuState,
    HierarchyContextTarget, ViewportContextTarget,
};
use crate::entity_renderer::EntityRenderer;
use crate::gizmo::{GizmoMode, GizmoRenderer};
use crate::grid::GridRenderer;
use crate::layout::{LayoutManager, LayoutPreset};
use crate::panels::{AssetBrowser, ConsolePanel, ConsolePanelEvent, LogLevel};
use crate::picking;
use crate::preferences::EditorPreferences;
use crate::state::{EditorState, PlayState};
use crate::thumbnails::ThumbnailCache;
use crate::viewport::Viewport3D;

/// The main editor application.
pub struct EditorApp {
    /// Window handle.
    window: Option<Arc<Window>>,

    /// wgpu instance.
    instance: wgpu::Instance,

    /// Render state (created after window).
    render_state: Option<RenderState>,

    /// UI context.
    ui: UiContext,

    /// Separate draw list for menu overlay (rendered on top of everything).
    overlay_draw_list: vibe_ui::draw::DrawList,

    /// Editor state (scene, selection, etc.).
    state: EditorState,

    /// 3D viewport.
    viewport: Option<Viewport3D>,

    /// Current mouse position.
    mouse_position: Vec2,

    /// Last mouse position (for delta calculation).
    last_mouse_position: Vec2,

    /// Whether the left mouse button is held (for Alt+LMB orbit).
    left_mouse_held: bool,

    /// Whether the right mouse button is held (for Alt+RMB zoom).
    right_mouse_held: bool,

    /// Whether the middle mouse button is held (for Alt+MMB pan).
    middle_mouse_held: bool,

    /// Whether the mouse is currently in the viewport area.
    mouse_in_viewport: bool,

    /// Handle to the hierarchy tree widget.
    hierarchy_tree: Option<WidgetHandle>,

    /// Handle to the property grid widget in the inspector.
    property_grid: Option<WidgetHandle>,

    /// Handle to the inspector content container (for dynamic updates).
    inspector_content: Option<WidgetHandle>,

    /// Mapping from TreeNodeId to entity Uuid (for selection sync).
    tree_node_to_entity: HashMap<u64, Uuid>,

    /// Currently displayed entity in the inspector.
    inspected_entity: Option<Uuid>,

    /// Window scale factor (for HiDPI/Retina displays).
    scale_factor: f64,

    /// Current gizmo mode (Select, Translate, Rotate, Scale).
    gizmo_mode: GizmoMode,

    /// Handle to the Select tool button widget.
    select_tool_button: Option<WidgetHandle>,

    /// Handle to the Move tool button widget.
    move_tool_button: Option<WidgetHandle>,

    /// Handle to the Rotate tool button widget.
    rotate_tool_button: Option<WidgetHandle>,

    /// Handle to the Scale tool button widget.
    scale_tool_button: Option<WidgetHandle>,

    /// Handle to the tool mode indicator text widget in the viewport.
    tool_mode_text: Option<WidgetHandle>,

    /// Handle to the console panel widget.
    console_panel: Option<WidgetHandle>,

    /// Handle to the console panel container (for visibility toggle).
    console_panel_container: Option<WidgetHandle>,

    /// Whether the console panel is visible.
    show_console: bool,

    /// Handle to the asset browser widget.
    asset_browser: Option<WidgetHandle>,

    /// Thumbnail cache for asset browser image previews.
    thumbnail_cache: ThumbnailCache,

    /// Handle to the play button widget.
    play_button: Option<WidgetHandle>,

    /// Handle to the pause button widget.
    pause_button: Option<WidgetHandle>,

    /// Handle to the stop button widget.
    stop_button: Option<WidgetHandle>,

    /// Handle to the play state indicator text widget.
    play_state_text: Option<WidgetHandle>,

    // Status bar widget handles
    /// Handle to the status bar selection text widget.
    status_selection_text: Option<WidgetHandle>,

    /// Handle to the status bar entity count text widget.
    status_entity_count_text: Option<WidgetHandle>,

    /// Handle to the status bar camera position text widget.
    status_camera_text: Option<WidgetHandle>,

    /// Handle to the status bar frame time/FPS text widget.
    status_fps_text: Option<WidgetHandle>,

    /// Last frame time for FPS calculation.
    last_frame_time: Option<Instant>,

    /// Smoothed frame time in milliseconds (exponential moving average).
    smoothed_frame_time_ms: f32,

    /// Command history for undo/redo support.
    command_history: CommandHistory,

    /// Current keyboard modifier state (Ctrl, Shift, Alt, etc.).
    keyboard_modifiers: WinitModifiers,

    /// Context menu state.
    context_menu: ContextMenuState,

    /// Handle to the context menu widget (if open).
    context_menu_widget: Option<WidgetHandle>,

    /// Handle to the application menu bar.
    menu_bar: Option<WidgetHandle>,

    /// Editor preferences (persisted between sessions).
    preferences: EditorPreferences,

    /// Whether exit has been requested (e.g., from File > Exit menu).
    exit_requested: bool,

    /// Last autosave time (for checking autosave interval).
    last_autosave_time: Option<Instant>,

    /// Layout manager for dock panel configuration.
    layout_manager: LayoutManager,

    /// Handle to the dock container widget.
    dock_container: Option<WidgetHandle>,

    /// Dialog manager for modal dialogs.
    dialog_manager: vibe_ui::widgets::DialogManager,

    /// Create Project dialog.
    create_project_dialog: crate::dialogs::CreateProjectDialog,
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
            dialog_manager: vibe_ui::widgets::DialogManager::new(),
            create_project_dialog: crate::dialogs::CreateProjectDialog::new(),
        }
    }

    /// Creates a LayoutManager from saved preferences.
    fn create_layout_manager(preferences: &EditorPreferences) -> LayoutManager {
        // If there's a saved custom layout, use it
        if let Some(layout) = &preferences.dock_layout {
            log::info!("Loaded custom dock layout from preferences");
            LayoutManager::with_layout(layout.clone())
        } else if let Some(preset) = preferences.layout_preset {
            log::info!("Loaded layout preset {:?} from preferences", preset);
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
    fn init_render_state(&mut self, window: Arc<Window>) {
        let size = window.inner_size();

        // Create surface
        let surface = self.instance.create_surface(window.clone()).unwrap();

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
            .find(|f| f.is_srgb())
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
        let ui_pipeline = UiPipeline::new(&device, surface_format);

        // Create text renderer
        let text_renderer = TextRenderer::new(&device, &queue, surface_format);

        // Create grid renderer for main surface rendering
        let grid_renderer = GridRenderer::new(&device, surface_format);

        // Create entity renderer for scene entities
        let entity_renderer = EntityRenderer::new(&device, surface_format);

        // Create gizmo renderer for transform gizmos
        let gizmo_renderer = GizmoRenderer::new(&device, surface_format);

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
    fn find_viewport_bounds(&self) -> Option<vibe_ui::widget::Rect> {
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
                    } else {
                        log::warn!(
                            "DockContainer returned zero-size viewport bounds: {:?}",
                            bounds
                        );
                    }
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
                log::warn!("Viewport has zero dimensions (fallback): {:?}", rect);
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

    // NOTE: build_ui() has been moved to ui_builder.rs
    // NOTE: sync_hierarchy_tree() and sync_inspector_panel() have been moved to panel_sync.rs

    /// Creates a ray from viewport screen position.
    fn create_viewport_ray(&self, screen_pos: Vec2) -> Option<(picking::Ray, f32)> {
        let viewport_bounds = self.find_viewport_bounds()?;

        // Check if position is inside viewport
        if screen_pos.x < viewport_bounds.x
            || screen_pos.x > viewport_bounds.x + viewport_bounds.width
            || screen_pos.y < viewport_bounds.y
            || screen_pos.y > viewport_bounds.y + viewport_bounds.height
        {
            return None;
        }

        // Calculate position relative to viewport
        let viewport_x = screen_pos.x - viewport_bounds.x;
        let viewport_y = screen_pos.y - viewport_bounds.y;

        // Get view-projection matrix
        let viewport = self.viewport.as_ref()?;
        let aspect = viewport_bounds.width / viewport_bounds.height.max(1.0);
        let view_proj = viewport.camera().view_projection_matrix(aspect);
        let camera_distance = viewport.camera().distance;

        let ray = picking::screen_to_ray(
            viewport_x,
            viewport_y,
            viewport_bounds.width,
            viewport_bounds.height,
            view_proj,
        );

        Some((ray, camera_distance))
    }

    /// Handles gizmo hover detection on mouse move.
    fn handle_gizmo_hover(&mut self, screen_pos: Vec2) {
        let (ray, camera_distance) = match self.create_viewport_ray(screen_pos) {
            Some(r) => r,
            None => return,
        };

        if let Some(render_state) = &mut self.render_state {
            let (axis, _point) = render_state.gizmo_renderer.pick_axis(&ray, camera_distance);
            render_state.gizmo_renderer.set_hovered_axis(axis);
        }
    }

    /// Attempts to start a gizmo drag. Returns true if drag started.
    fn try_start_gizmo_drag(&mut self, screen_pos: Vec2) -> bool {
        if self.gizmo_mode == GizmoMode::Select {
            return false;
        }

        let selection = self.state.selection();
        if selection.is_empty() {
            return false;
        }

        let (ray, camera_distance) = match self.create_viewport_ray(screen_pos) {
            Some(r) => r,
            None => return false,
        };

        // Get selected entity's transform
        let entity_id = selection[0];
        let scene = match self.state.scene() {
            Some(s) => s,
            None => return false,
        };
        let entity = match scene.get_entity(entity_id) {
            Some(e) => e,
            None => return false,
        };
        let entity_position = entity.transform.position;

        if let Some(render_state) = &mut self.render_state {
            let (axis, point) = render_state.gizmo_renderer.pick_axis(&ray, camera_distance);
            if axis != crate::gizmo::GizmoAxis::None {
                if let Some(hit_point) = point {
                    render_state.gizmo_renderer.start_drag(
                        axis,
                        entity_position,
                        entity.transform.rotation,
                        entity.transform.scale,
                        screen_pos,
                        hit_point,
                    );
                    return true;
                }
            }
        }

        false
    }

    /// Handles gizmo drag during mouse move.
    fn handle_gizmo_drag(&mut self, screen_pos: Vec2) {
        let (ray, _camera_distance) = match self.create_viewport_ray(screen_pos) {
            Some(r) => r,
            None => return,
        };

        // Get camera position for delta calculations
        let camera_pos = match &self.viewport {
            Some(v) => v.camera().position(),
            None => return,
        };

        // Get first selected entity ID
        let selection = self.state.selection();
        if selection.is_empty() {
            return;
        }
        let entity_id = selection[0];

        // Calculate transform delta based on gizmo mode
        let render_state = match &mut self.render_state {
            Some(rs) => rs,
            None => return,
        };

        if !render_state.gizmo_renderer.is_dragging() {
            return;
        }

        match self.gizmo_mode {
            GizmoMode::Translate => {
                if let Some(new_position) = render_state
                    .gizmo_renderer
                    .calculate_translate_delta(&ray, camera_pos)
                {
                    // Update entity position in scene
                    if let Some(scene) = self.state.scene_mut() {
                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                            entity.transform.position = new_position;
                        }
                    }
                    // Update gizmo position to follow entity
                    render_state
                        .gizmo_renderer
                        .set_transform(new_position, glam::Quat::IDENTITY);
                }
            }
            GizmoMode::Rotate => {
                if let Some(new_rotation) = render_state
                    .gizmo_renderer
                    .calculate_rotate_delta(&ray, camera_pos)
                {
                    // Update entity rotation in scene
                    if let Some(scene) = self.state.scene_mut() {
                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                            entity.transform.rotation = new_rotation;
                        }
                    }
                }
            }
            GizmoMode::Scale => {
                if let Some(new_scale) = render_state
                    .gizmo_renderer
                    .calculate_scale_delta(&ray, camera_pos)
                {
                    // Update entity scale in scene
                    if let Some(scene) = self.state.scene_mut() {
                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                            entity.transform.scale = new_scale;
                        }
                    }
                }
            }
            GizmoMode::Select => {}
        }
    }

    /// Ends gizmo drag operation and creates an undo/redo command.
    fn end_gizmo_drag(&mut self) {
        // Capture drag state before clearing it
        let drag_state = self
            .render_state
            .as_ref()
            .and_then(|rs| rs.gizmo_renderer.drag_state().cloned());

        let drag_state = match drag_state {
            Some(ds) => ds,
            None => return,
        };

        // Get the selected entity ID
        let selection = self.state.selection();
        if selection.is_empty() {
            if let Some(render_state) = &mut self.render_state {
                render_state.gizmo_renderer.end_drag();
            }
            return;
        }
        let entity_id = selection[0];

        // Get current (final) transform values from the scene
        let (entity_name, new_position, new_rotation, new_scale) = {
            let scene = match self.state.scene() {
                Some(s) => s,
                None => {
                    if let Some(render_state) = &mut self.render_state {
                        render_state.gizmo_renderer.end_drag();
                    }
                    return;
                }
            };
            let entity = match scene.get_entity(entity_id) {
                Some(e) => e,
                None => {
                    if let Some(render_state) = &mut self.render_state {
                        render_state.gizmo_renderer.end_drag();
                    }
                    return;
                }
            };
            (
                entity.name.clone(),
                entity.transform.position,
                entity.transform.rotation,
                entity.transform.scale,
            )
        };

        // End the drag in the renderer
        if let Some(render_state) = &mut self.render_state {
            render_state.gizmo_renderer.end_drag();
        }

        // Check if transform actually changed
        let position_changed =
            (drag_state.start_position - new_position).length_squared() > f32::EPSILON;
        let rotation_changed = drag_state.start_rotation != new_rotation;
        let scale_changed = (drag_state.start_scale - new_scale).length_squared() > f32::EPSILON;

        if position_changed || rotation_changed || scale_changed {
            // Create the transform change command
            let cmd = TransformChangeCommand::new(
                entity_id,
                &entity_name,
                drag_state.start_position.to_array(),
                [
                    drag_state.start_rotation.x,
                    drag_state.start_rotation.y,
                    drag_state.start_rotation.z,
                    drag_state.start_rotation.w,
                ],
                drag_state.start_scale.to_array(),
                new_position.to_array(),
                [
                    new_rotation.x,
                    new_rotation.y,
                    new_rotation.z,
                    new_rotation.w,
                ],
                new_scale.to_array(),
            );

            // Execute through command history (enables merging for rapid drags)
            if let Some(scene) = self.state.scene_mut() {
                self.command_history.execute(Box::new(cmd), scene);
                log::debug!(
                    "Created TransformChangeCommand for entity '{}' ({})",
                    entity_name,
                    entity_id
                );
            }
        } else {
            log::debug!("Gizmo drag ended with no transform change");
        }

        // Sync inspector to show updated values
        self.sync_inspector_panel();
    }

    /// Checks if gizmo is currently being dragged.
    fn is_gizmo_dragging(&self) -> bool {
        self.render_state
            .as_ref()
            .map(|rs| rs.gizmo_renderer.is_dragging())
            .unwrap_or(false)
    }

    /// Handles entity picking when the user clicks in the viewport.
    ///
    /// This converts the screen position to a ray and tests against scene entities.
    fn handle_viewport_pick(&mut self, screen_pos: Vec2) {
        // Get viewport bounds
        let viewport_bounds = match self.find_viewport_bounds() {
            Some(bounds) => bounds,
            None => return,
        };

        // Check if click is inside viewport
        if screen_pos.x < viewport_bounds.x
            || screen_pos.x > viewport_bounds.x + viewport_bounds.width
            || screen_pos.y < viewport_bounds.y
            || screen_pos.y > viewport_bounds.y + viewport_bounds.height
        {
            return;
        }

        // Get scene
        let scene = match self.state.scene() {
            Some(s) => s,
            None => {
                log::debug!("No scene loaded, clearing selection");
                self.state.clear_selection();
                return;
            }
        };

        // Calculate position relative to viewport
        let viewport_x = screen_pos.x - viewport_bounds.x;
        let viewport_y = screen_pos.y - viewport_bounds.y;

        // Get view-projection matrix
        let view_proj = match &self.viewport {
            Some(viewport) => {
                let aspect = viewport_bounds.width / viewport_bounds.height.max(1.0);
                viewport.camera().view_projection_matrix(aspect)
            }
            None => return,
        };

        // Convert screen position to ray
        let ray = picking::screen_to_ray(
            viewport_x,
            viewport_y,
            viewport_bounds.width,
            viewport_bounds.height,
            view_proj,
        );

        log::debug!(
            "Picking ray: origin={:?}, direction={:?}",
            ray.origin,
            ray.direction
        );

        // Pick entity
        match picking::pick_entity(&ray, scene) {
            Some(result) => {
                // Get entity name for logging
                let entity_name = scene
                    .get_entity(result.entity_id)
                    .map(|e| e.name.as_str())
                    .unwrap_or("Unknown");

                log::info!(
                    "Picked entity '{}' (id: {:?}) at distance {:.2}, hit point: {:?}",
                    entity_name,
                    result.entity_id,
                    result.distance,
                    result.hit_point
                );

                // Update selection
                self.state.set_selection(vec![result.entity_id]);
            }
            None => {
                log::debug!("No entity under cursor, clearing selection");
                self.state.clear_selection();
            }
        }
    }

    // NOTE: handle_tree_events, handle_property_events, handle_tool_button_events,
    //       and handle_console_events have been moved to panel_sync.rs

    /// Opens a context menu at the given screen position.
    fn open_context_menu(&mut self, position: Vec2) {
        // Don't open context menu if no scene is loaded
        if self.state.scene().is_none() {
            return;
        }

        // Close any existing context menu first
        self.close_context_menu();

        // Determine what we right-clicked on
        let kind = if self.mouse_in_viewport {
            // Right-click in viewport - check if there's an entity under cursor
            if let Some(entity_id) = self.state.selection().first().copied() {
                // Check if click is near the selected entity (simplified check)
                ContextMenuKind::Viewport(ViewportContextTarget::Entity(entity_id))
            } else {
                ContextMenuKind::Viewport(ViewportContextTarget::Empty)
            }
        } else {
            // Check if we're over the hierarchy panel
            if let Some(tree_handle) = self.hierarchy_tree {
                if let Some(tree) = self.ui.get::<Tree>(tree_handle) {
                    let tree_rect = tree.base().rect;
                    if tree_rect.contains(position) {
                        // Right-click on hierarchy panel
                        if let Some(entity_id) = self.state.selection().first().copied() {
                            return self.open_context_menu_with_kind(
                                position,
                                ContextMenuKind::Hierarchy(HierarchyContextTarget::Entity(
                                    entity_id,
                                )),
                            );
                        } else {
                            return self.open_context_menu_with_kind(
                                position,
                                ContextMenuKind::Hierarchy(HierarchyContextTarget::Empty),
                            );
                        }
                    }
                }
            }
            // Not over any special area
            return;
        };

        self.open_context_menu_with_kind(position, kind);
    }

    /// Opens a context menu with the specified kind.
    fn open_context_menu_with_kind(&mut self, position: Vec2, kind: ContextMenuKind) {
        self.context_menu.open(position, kind);

        // Create and add the menu widget
        let items = self.context_menu.items().to_vec();
        let item_count = items.len();
        if items.is_empty() {
            self.context_menu.close();
            return;
        }

        // Create a Menu widget at the click position
        use vibe_ui::layout::{Dimension, LayoutStyle, LengthPercentageAuto};
        use vibe_ui::widgets::menu::Menu;

        // Calculate menu size accounting for separators (8px) vs regular items (24px)
        let row_height = 24.0;
        let separator_height = 8.0;
        let menu_width = 180.0;
        let menu_height: f32 = items
            .iter()
            .map(|item| {
                if item.is_separator() {
                    separator_height
                } else {
                    row_height
                }
            })
            .sum();

        // Use absolute positioning with fixed size
        let layout = LayoutStyle::new()
            .absolute()
            .width(Dimension::Length(menu_width))
            .height(Dimension::Length(menu_height))
            .inset(
                LengthPercentageAuto::Length(position.y),
                LengthPercentageAuto::Auto,
                LengthPercentageAuto::Auto,
                LengthPercentageAuto::Length(position.x),
            );

        // Style the menu to match editor theme
        let menu_bg = vibe_ui::theme::Color::from_hex("#2d2d2d")
            .unwrap_or(vibe_ui::theme::Color::new(0.18, 0.18, 0.18, 1.0));
        let menu_hover = vibe_ui::theme::Color::from_hex("#094771")
            .unwrap_or(vibe_ui::theme::Color::new(0.04, 0.28, 0.44, 1.0));

        let mut menu = Menu::new()
            .with_items(items)
            .with_layout(layout)
            .with_background(menu_bg)
            .with_hover_color(menu_hover);
        menu.show();

        // Set the rect immediately so event handling works before layout pass
        use vibe_ui::widget::{Rect, Widget};
        menu.base_mut().rect = Rect::new(position.x, position.y, menu_width, menu_height);

        // Add the menu as a child of the root so it renders
        let root = self.ui.root();
        let handle = self.ui.add_child(root, menu);
        self.context_menu_widget = Some(handle);

        log::info!(
            "Context menu opened at {:?} with {} items",
            position,
            item_count
        );
    }

    /// Closes the current context menu if open.
    fn close_context_menu(&mut self) {
        if self.context_menu.is_open() {
            self.context_menu.close();
            if let Some(handle) = self.context_menu_widget.take() {
                self.ui.remove_widget(handle);
            }
            log::debug!("Context menu closed");
        }
    }

    /// Handles context menu item selection.
    fn handle_context_menu_selection(&mut self, item_id: &str) {
        let kind = self.context_menu.kind().clone();
        if let Some(event) = process_menu_action(item_id, &kind) {
            self.handle_context_menu_event(event);
        }
        self.close_context_menu();
    }

    /// Handles a context menu event.
    fn handle_context_menu_event(&mut self, event: ContextMenuEvent) {
        match event {
            ContextMenuEvent::CreateEmptyEntity => {
                log::info!("Creating empty entity");
                self.create_entity("New Entity");
            }
            ContextMenuEvent::CreateCube => {
                log::info!("Creating cube");
                self.create_entity("Cube");
            }
            ContextMenuEvent::CreatePlane => {
                log::info!("Creating plane");
                self.create_entity("Plane");
            }
            ContextMenuEvent::CreateSphere => {
                log::info!("Creating sphere");
                self.create_entity("Sphere");
            }
            ContextMenuEvent::DuplicateEntity(id) => {
                log::info!("Duplicating entity: {:?}", id);
                // TODO: Implement duplicate
            }
            ContextMenuEvent::DeleteEntity(id) => {
                log::info!("Deleting entity: {:?}", id);
                self.delete_selected_entity();
            }
            ContextMenuEvent::CopyEntity(_id) => {
                // Copy all selected entities (not just the one right-clicked)
                self.copy_selected_entities();
            }
            ContextMenuEvent::PasteEntity => {
                self.paste_entities();
            }
            ContextMenuEvent::FocusOnEntity(id) => {
                log::info!("Focusing on entity: {:?}", id);
                self.focus_on_entity(id);
            }
            ContextMenuEvent::OpenInExplorer(path) => {
                log::info!("Opening in explorer: {:?}", path);
                #[cfg(target_os = "macos")]
                {
                    let _ = std::process::Command::new("open")
                        .arg("-R")
                        .arg(&path)
                        .spawn();
                }
                #[cfg(target_os = "windows")]
                {
                    let _ = std::process::Command::new("explorer")
                        .arg("/select,")
                        .arg(&path)
                        .spawn();
                }
                #[cfg(target_os = "linux")]
                {
                    let _ = std::process::Command::new("xdg-open")
                        .arg(path.parent().unwrap_or(&path))
                        .spawn();
                }
            }
            ContextMenuEvent::RenameAsset(_path) => {
                log::info!("Rename asset not implemented yet");
            }
            ContextMenuEvent::DeleteAsset(_path) => {
                log::info!("Delete asset not implemented yet");
            }
            ContextMenuEvent::RefreshAssets => {
                log::info!("Refreshing assets");
                if let Some(handle) = self.asset_browser {
                    if let Some(browser) = self.ui.get_mut::<AssetBrowser>(handle) {
                        browser.refresh();
                    }
                }
            }
        }
    }

    /// Focuses the viewport camera on the given entity.
    fn focus_on_entity(&mut self, entity_id: Uuid) {
        if let Some(scene) = self.state.scene() {
            if let Some(entity) = scene.get_entity(entity_id) {
                if let Some(viewport) = &mut self.viewport {
                    // Get entity position from transform
                    let position = entity.transform.position;
                    viewport.camera_mut().focus_on(position);
                    log::info!("Focused on entity at {:?}", position);
                }
            }
        }
    }

    /// Sets the current gizmo mode and updates the UI.
    fn set_gizmo_mode(&mut self, mode: GizmoMode) {
        if self.gizmo_mode == mode {
            return; // No change needed
        }

        self.gizmo_mode = mode;
        self.update_tool_button_highlighting();
        self.update_tool_mode_text();

        log::info!("Gizmo mode: {:?}", mode);
    }

    /// Updates the viewport overlay text to show the current tool mode.
    fn update_tool_mode_text(&mut self) {
        if let Some(handle) = self.tool_mode_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let mode_text = format!(
                    "{} ({})",
                    self.gizmo_mode.display_name(),
                    self.gizmo_mode.shortcut()
                );
                text.set_text(&mode_text);
            }
        }
    }

    /// Updates the tool button highlighting based on the current gizmo mode.
    fn update_tool_button_highlighting(&mut self) {
        use vibe_ui::theme::Color;

        let active_bg = Color::from_hex("#0078d4").unwrap(); // Accent blue
        let inactive_bg = Color::from_hex("#3c3c3c").unwrap(); // Dark gray

        // Update Select button
        if let Some(handle) = self.select_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.gizmo_mode == GizmoMode::Select {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }

        // Update Move button
        if let Some(handle) = self.move_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.gizmo_mode == GizmoMode::Translate {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }

        // Update Rotate button
        if let Some(handle) = self.rotate_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.gizmo_mode == GizmoMode::Rotate {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }

        // Update Scale button
        if let Some(handle) = self.scale_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.gizmo_mode == GizmoMode::Scale {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }
    }

    // -------------------------------------------------------------------------
    // Play mode functions
    // -------------------------------------------------------------------------

    /// Starts play mode.
    ///
    /// This saves the current scene and camera state, then enters play mode
    /// where game systems run but scene editing is disabled.
    fn play_scene(&mut self) {
        let camera = match &self.viewport {
            Some(viewport) => viewport.camera().clone(),
            None => return,
        };

        if self.state.play_scene(camera) {
            self.update_play_mode_ui();
            self.sync_hierarchy_tree();
        }
    }

    /// Pauses play mode.
    fn pause_scene(&mut self) {
        if self.state.pause_scene() {
            self.update_play_mode_ui();
        }
    }

    /// Resumes play mode from paused state.
    fn resume_scene(&mut self) {
        if self.state.resume_scene() {
            self.update_play_mode_ui();
        }
    }

    /// Stops play mode and restores the saved scene/camera state.
    fn stop_scene(&mut self) {
        if let Some(camera) = self.state.stop_scene() {
            // Restore camera state
            if let Some(viewport) = &mut self.viewport {
                *viewport.camera_mut() = camera;
            }
            self.update_play_mode_ui();
            self.sync_hierarchy_tree();
            self.inspected_entity = None; // Force inspector refresh
        }
    }

    /// Toggles between play and edit modes.
    fn toggle_play(&mut self) {
        if self.state.is_editing() {
            self.play_scene();
        } else {
            self.stop_scene();
        }
    }

    /// Toggles between playing and paused states.
    fn toggle_pause(&mut self) {
        match self.state.play_state() {
            PlayState::Playing => self.pause_scene(),
            PlayState::Paused => self.resume_scene(),
            PlayState::Editing => {}
        }
    }

    /// Updates the UI to reflect the current play state.
    ///
    /// This updates the play state indicator text and button styling.
    fn update_play_mode_ui(&mut self) {
        use vibe_ui::theme::Color;
        let play_state = self.state.play_state();

        // Standard button colors
        let button_bg = Color::from_hex("#3c3c3c").unwrap(); // Standard button background
        let play_active_bg = Color::from_hex("#4CAF50").unwrap(); // Green when playing

        // Update play state indicator text
        if let Some(handle) = self.play_state_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let (label, color) = match play_state {
                    PlayState::Editing => (
                        "[Edit Mode]",
                        Color::from_hex("#707070").unwrap(), // Muted gray
                    ),
                    PlayState::Playing => (
                        "[Playing]",
                        Color::from_hex("#4CAF50").unwrap(), // Green
                    ),
                    PlayState::Paused => (
                        "[Paused]",
                        Color::from_hex("#FF9800").unwrap(), // Orange
                    ),
                };
                text.set_text(label);
                text.color = Some(color);
            }
        }

        // Update play button background based on state
        // Green highlight when playing/paused, standard otherwise
        if let Some(handle) = self.play_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(match play_state {
                    PlayState::Playing | PlayState::Paused => play_active_bg,
                    PlayState::Editing => button_bg,
                });
            }
        }

        // Update pause button text based on state
        if let Some(handle) = self.pause_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                let label = match play_state {
                    PlayState::Playing => "Pause",
                    PlayState::Paused => "Resume",
                    _ => "Pause",
                };
                button.set_label(label);
            }
        }

        log::info!("Play mode UI updated: {:?}", self.state.play_state());
    }

    /// Handles play mode button clicks.
    fn handle_play_mode_buttons(&mut self) {
        // Check if play button was clicked
        if let Some(handle) = self.play_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    if self.state.is_editing() {
                        self.play_scene();
                    }
                }
            }
        }

        // Check if pause button was clicked
        if let Some(handle) = self.pause_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.toggle_pause();
                }
            }
        }

        // Check if stop button was clicked
        if let Some(handle) = self.stop_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    if self.state.is_play_mode() {
                        self.stop_scene();
                    }
                }
            }
        }
    }

    /// Handles events from the application menu bar.
    fn handle_menu_bar_events(&mut self) {
        use vibe_ui::widgets::menu::MenuBar;

        let menu_bar_handle = match self.menu_bar {
            Some(h) => h,
            None => return,
        };

        // Take events from the menu bar
        let events = if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
            menu_bar.take_events()
        } else {
            return;
        };

        for event in events {
            log::debug!("Menu item selected: {}", event.item_id);
            self.handle_menu_action(&event.item_id);
        }
    }

    /// Updates the Edit menu items based on undo/redo availability.
    fn update_edit_menu_state(&mut self) {
        use vibe_ui::widgets::menu::MenuBar;

        let menu_bar_handle = match self.menu_bar {
            Some(h) => h,
            None => return,
        };

        let can_undo = self.command_history.can_undo();
        let can_redo = self.command_history.can_redo();

        if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
            // Edit menu is at index 1 (File=0, Edit=1, Window=2, Help=3)
            if let Some((_, edit_menu)) = menu_bar.menus_mut().get_mut(1) {
                for item in edit_menu.items_mut() {
                    match item.id.as_str() {
                        "edit.undo" => item.enabled = can_undo,
                        "edit.redo" => item.enabled = can_redo,
                        _ => {}
                    }
                }
            }
        }
    }

    /// Handles a menu action by ID.
    fn handle_menu_action(&mut self, item_id: &str) {
        match item_id {
            // File menu
            "file.new_project" => self.show_create_project_dialog(),
            "file.new" => self.new_scene(),
            "file.open" => self.show_open_dialog(),
            "file.save" => self.save_scene(),
            "file.save_as" => self.show_save_as_dialog(),
            "file.exit" => {
                // Save preferences and request exit
                self.save_preferences();
                self.exit_requested = true;
                log::info!("Exit requested via menu");
            }

            // Edit menu
            "edit.undo" => {
                if self.undo() {
                    self.sync_hierarchy_tree();
                    self.sync_inspector_panel();
                }
            }
            "edit.redo" => {
                if self.redo() {
                    self.sync_hierarchy_tree();
                    self.sync_inspector_panel();
                }
            }
            "edit.copy" => self.copy_selected_entities(),
            "edit.paste" => self.paste_entities(),
            "edit.duplicate" => {
                // Duplicate is copy + paste
                self.copy_selected_entities();
                self.paste_entities();
            }
            "edit.delete" => self.delete_selected_entity(),
            "edit.select_all" => {
                // Select all entities in scene
                if let Some(scene) = self.state.scene() {
                    let all_ids: Vec<_> = scene.entities.iter().map(|e| e.id).collect();
                    self.state.set_selection(all_ids);
                    self.sync_hierarchy_tree();
                    self.sync_inspector_panel();
                    log::info!("Selected all entities");
                }
            }

            // Create submenu
            "edit.create.empty" => {
                self.create_entity("New Entity");
                self.sync_hierarchy_tree();
            }
            "edit.create.cube" => {
                self.create_entity("Cube");
                self.sync_hierarchy_tree();
            }
            "edit.create.sphere" => {
                self.create_entity("Sphere");
                self.sync_hierarchy_tree();
            }
            "edit.create.plane" => {
                self.create_entity("Plane");
                self.sync_hierarchy_tree();
            }

            // Window menu
            "window.console" => self.toggle_console(),
            "window.inspector" => log::info!("Toggle Inspector not implemented yet"),
            "window.hierarchy" => log::info!("Toggle Hierarchy not implemented yet"),
            "window.assets" => log::info!("Toggle Asset Browser not implemented yet"),
            "window.reset" => {
                self.layout_manager.reset_to_default();
                self.rebuild_dock_layout();
                self.save_layout_to_preferences();
                log::info!("Layout reset to default");
            }

            // Layout presets
            "window.layout.standard" => {
                self.apply_layout_preset(LayoutPreset::Standard);
            }
            "window.layout.wide" => {
                self.apply_layout_preset(LayoutPreset::WideViewport);
            }
            "window.layout.debug" => {
                self.apply_layout_preset(LayoutPreset::Debug);
            }

            // Help menu
            "help.docs" => {
                let _ = open::that("https://github.com/paxsonsa/vibe-game-engine#readme");
            }
            "help.github" => {
                let _ = open::that("https://github.com/paxsonsa/vibe-game-engine");
            }
            "help.about" => {
                self.log_to_console(
                    LogLevel::Info,
                    "Vibe Editor - A visual scene editor for Vibe Game Engine",
                );
            }

            // Recent files (file.recent.0, file.recent.1, etc.)
            id if id.starts_with("file.recent.") => {
                if let Some(index_str) = id.strip_prefix("file.recent.") {
                    if let Ok(index) = index_str.parse::<usize>() {
                        let recent_files = self.preferences.recent_files.get_recent();
                        if let Some(path) = recent_files.get(index) {
                            let path_str = path.to_string_lossy().to_string();
                            self.open_scene(&path_str);
                        }
                    }
                }
            }

            _ => log::warn!("Unknown menu action: {}", item_id),
        }
    }

    /// Checks if a point is inside the viewport bounds.
    fn is_point_in_viewport(&self, point: Vec2) -> bool {
        if let Some(bounds) = self.find_viewport_bounds() {
            point.x >= bounds.x
                && point.x <= bounds.x + bounds.width
                && point.y >= bounds.y
                && point.y <= bounds.y + bounds.height
        } else {
            false
        }
    }

    /// Checks if Alt key is held.
    fn is_alt_held(&self) -> bool {
        self.keyboard_modifiers.state().alt_key()
    }

    /// Checks if camera navigation is active (Alt + any mouse button in viewport).
    fn is_camera_navigating(&self) -> bool {
        self.mouse_in_viewport
            && self.is_alt_held()
            && (self.left_mouse_held || self.middle_mouse_held || self.right_mouse_held)
    }

    /// Handles camera input from mouse movement.
    ///
    /// Camera controls (Unity/Unreal style):
    /// - Alt+LMB: Orbit around target
    /// - Alt+MMB: Pan camera
    /// - Alt+RMB: Zoom in/out
    /// - Scroll wheel: Zoom (no modifier needed)
    fn handle_camera_input(&mut self, delta: Vec2) {
        // Only process camera input if Alt is held
        if !self.is_alt_held() {
            return;
        }

        // Sensitivity values
        const ORBIT_SENSITIVITY: f32 = 0.01;
        const PAN_SENSITIVITY: f32 = 0.05;
        const ZOOM_SENSITIVITY: f32 = 0.02;

        if let Some(viewport) = &mut self.viewport {
            if self.left_mouse_held {
                // Orbit: Alt + LMB drag
                viewport
                    .camera_mut()
                    .orbit(delta.x, -delta.y, ORBIT_SENSITIVITY);
            } else if self.middle_mouse_held {
                // Pan: Alt + MMB drag
                viewport
                    .camera_mut()
                    .pan(-delta.x, delta.y, PAN_SENSITIVITY);
            } else if self.right_mouse_held {
                // Zoom: Alt + RMB drag (vertical movement)
                viewport.camera_mut().zoom(delta.y, ZOOM_SENSITIVITY);
            }
        }
    }

    /// Handles camera zoom from scroll wheel.
    fn handle_camera_zoom(&mut self, delta: f32) {
        const ZOOM_SENSITIVITY: f32 = 0.1;

        if let Some(viewport) = &mut self.viewport {
            viewport.camera_mut().zoom(delta, ZOOM_SENSITIVITY);
        }
    }

    /// Sets the window cursor icon.
    ///
    /// This provides visual feedback during camera navigation and gizmo operations.
    fn set_cursor(&self, cursor: CursorIcon) {
        if let Some(window) = &self.window {
            window.set_cursor(cursor);
        }
    }

    /// Updates the cursor icon based on current interaction state.
    ///
    /// Called when mouse button state changes or gizmo drag state changes.
    fn update_cursor(&self) {
        let cursor = if self.is_gizmo_dragging() {
            // Show move cursor during gizmo drag
            CursorIcon::Move
        } else if self.is_camera_navigating() {
            // Camera navigation active (Alt + mouse button)
            if self.left_mouse_held {
                // Alt+LMB orbit - show grab cursor
                CursorIcon::Grab
            } else if self.middle_mouse_held {
                // Alt+MMB pan - show grabbing cursor
                CursorIcon::Grabbing
            } else if self.right_mouse_held {
                // Alt+RMB zoom - show zoom cursor (NS resize for vertical)
                CursorIcon::NsResize
            } else {
                CursorIcon::Default
            }
        } else {
            // Check UI cursor (for SplitPanel splitters, etc.)
            match self.ui.cursor() {
                vibe_ui::CursorIcon::ResizeHorizontal => CursorIcon::EwResize,
                vibe_ui::CursorIcon::ResizeVertical => CursorIcon::NsResize,
                vibe_ui::CursorIcon::Text => CursorIcon::Text,
                vibe_ui::CursorIcon::Pointer => CursorIcon::Pointer,
                vibe_ui::CursorIcon::Move => CursorIcon::Move,
                vibe_ui::CursorIcon::Grab => CursorIcon::Grab,
                vibe_ui::CursorIcon::Grabbing => CursorIcon::Grabbing,
                vibe_ui::CursorIcon::NotAllowed => CursorIcon::NotAllowed,
                vibe_ui::CursorIcon::Crosshair => CursorIcon::Crosshair,
                vibe_ui::CursorIcon::Default => CursorIcon::Default,
            }
        };
        self.set_cursor(cursor);
    }

    /// Focuses the camera on the selected entity or origin.
    fn focus_camera_on_selection(&mut self) {
        let focus_position = if !self.state.selection().is_empty() {
            // Try to get the position of the first selected entity
            if let Some(scene) = self.state.scene() {
                let first_selected = self.state.selection()[0];
                if let Some(entity) = scene.entities.iter().find(|e| e.id == first_selected) {
                    entity.transform.position
                } else {
                    glam::Vec3::ZERO
                }
            } else {
                glam::Vec3::ZERO
            }
        } else {
            glam::Vec3::ZERO
        };

        if let Some(viewport) = &mut self.viewport {
            viewport.camera_mut().focus_on(focus_position);
        }
    }

    /// Resets the camera to the default position.
    fn reset_camera(&mut self) {
        if let Some(viewport) = &mut self.viewport {
            viewport.camera_mut().reset();
        }
    }

    /// Toggles the console panel visibility.
    fn toggle_console(&mut self) {
        self.show_console = !self.show_console;
        log::info!(
            "Console {}",
            if self.show_console { "shown" } else { "hidden" }
        );

        // Update console container visibility
        if let Some(container) = self.console_panel_container {
            if let Some(widget) = self.ui.widget_mut(container) {
                widget.base_mut().visible = self.show_console;
            }
        }

        // Request redraw
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Updates the status bar with current information.
    ///
    /// This should be called each frame to display:
    /// - Selection info (number of selected entities)
    /// - Total entity count in the scene
    /// - Camera position
    /// - Frame time and FPS
    fn update_status_bar(&mut self) {
        // Calculate frame time
        let now = Instant::now();
        if let Some(last_time) = self.last_frame_time {
            let frame_time_ms = last_time.elapsed().as_secs_f32() * 1000.0;
            // Exponential moving average for smooth FPS display
            self.smoothed_frame_time_ms = self.smoothed_frame_time_ms * 0.9 + frame_time_ms * 0.1;
        }
        self.last_frame_time = Some(now);

        // Update selection info
        if let Some(handle) = self.status_selection_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let selection_count = self.state.selection().len();
                let selection_text = if selection_count == 0 {
                    "No selection".to_string()
                } else if selection_count == 1 {
                    // Get the name of the selected entity
                    if let Some(scene) = self.state.scene() {
                        if let Some(entity_id) = self.state.selection().first() {
                            if let Some(entity) = scene.get_entity(*entity_id) {
                                format!("Selected: {}", entity.name)
                            } else {
                                "1 entity selected".to_string()
                            }
                        } else {
                            "1 entity selected".to_string()
                        }
                    } else {
                        "1 entity selected".to_string()
                    }
                } else {
                    format!("{} entities selected", selection_count)
                };
                text.set_text(&selection_text);
            }
        }

        // Update entity count
        if let Some(handle) = self.status_entity_count_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let entity_count = self.state.scene().map(|s| s.entities.len()).unwrap_or(0);
                text.set_text(&format!("Entities: {}", entity_count));
            }
        }

        // Update camera position
        if let Some(handle) = self.status_camera_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                if let Some(viewport) = &self.viewport {
                    let pos = viewport.camera().position();
                    text.set_text(&format!("Cam: ({:.1}, {:.1}, {:.1})", pos.x, pos.y, pos.z));
                }
            }
        }

        // Update frame time / FPS
        if let Some(handle) = self.status_fps_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let fps = if self.smoothed_frame_time_ms > 0.0 {
                    1000.0 / self.smoothed_frame_time_ms
                } else {
                    0.0
                };
                text.set_text(&format!(
                    "{:.1}ms ({:.0} FPS)",
                    self.smoothed_frame_time_ms, fps
                ));
            }
        }
    }

    /// Logs an info message to the console panel.
    fn log_to_console(&mut self, level: LogLevel, message: &str) {
        if let Some(console_handle) = self.console_panel {
            if let Some(console) = self.ui.get_mut::<ConsolePanel>(console_handle) {
                match level {
                    LogLevel::Debug => console.debug(message),
                    LogLevel::Info => console.info(message),
                    LogLevel::Warn => console.warn(message),
                    LogLevel::Error => console.error(message),
                }
            }
        }
    }

    /// Updates the window title based on scene name and dirty state.
    fn update_window_title(&self) {
        if let Some(window) = &self.window {
            let title = if let Some(scene) = self.state.scene() {
                let scene_name = &scene.name;
                let dirty_marker = if self.state.is_dirty() { "*" } else { "" };
                format!("Vibe Editor - {}{}", scene_name, dirty_marker)
            } else {
                "Vibe Editor".to_string()
            };
            window.set_title(&title);
        }
    }

    /// Creates a new empty scene.
    fn new_scene(&mut self) {
        self.state.new_scene();
        self.command_history.clear();
        log::info!("Created new scene");
        self.log_to_console(LogLevel::Info, "Created new scene");
        // Sync hierarchy tree with new scene
        self.sync_hierarchy_tree();
        // Update window title
        self.update_window_title();
    }

    /// Opens a scene from a file path.
    fn open_scene(&mut self, path: &str) {
        match self.state.open_scene(path) {
            Ok(()) => {
                self.command_history.clear();
                let msg = format!("Opened scene: {}", path);
                log::info!("{}", msg);
                self.log_to_console(LogLevel::Info, &msg);
                // Sync hierarchy tree with new scene
                self.sync_hierarchy_tree();
                // Track recent file
                self.add_to_recent_files(path);
                // Update window title
                self.update_window_title();
            }
            Err(e) => {
                let msg = format!("Failed to open scene: {}", e);
                log::error!("{}", msg);
                self.log_to_console(LogLevel::Error, &msg);
            }
        }
    }

    /// Shows the Open Scene file dialog.
    fn show_open_dialog(&mut self) {
        use rfd::FileDialog;

        let dialog = FileDialog::new()
            .add_filter("Scene Files", &["json", "scene.json"])
            .add_filter("All Files", &["*"])
            .set_title("Open Scene");

        if let Some(path) = dialog.pick_file() {
            let path_str = path.to_string_lossy().to_string();
            self.open_scene(&path_str);
        }
    }

    /// Saves the current scene, showing Save As dialog if no path is set.
    fn save_scene(&mut self) {
        if self.state.scene_path().is_some() {
            // Save to existing path
            match self.state.save_scene() {
                Ok(()) => {
                    let path = self.state.scene_path().unwrap_or_default().to_string();
                    let msg = format!("Saved scene: {}", path);
                    log::info!("{}", msg);
                    self.log_to_console(LogLevel::Info, &msg);
                    // Track recent file
                    self.add_to_recent_files(&path);
                    // Update window title (clears dirty indicator)
                    self.update_window_title();
                    // Reset autosave timer
                    self.last_autosave_time = Some(Instant::now());
                }
                Err(e) => {
                    let msg = format!("Failed to save scene: {}", e);
                    log::error!("{}", msg);
                    self.log_to_console(LogLevel::Error, &msg);
                }
            }
        } else {
            // No path set, show Save As dialog
            self.show_save_as_dialog();
        }
    }

    /// Shows the Save As file dialog.
    fn show_save_as_dialog(&mut self) {
        use rfd::FileDialog;

        if self.state.scene().is_none() {
            self.log_to_console(LogLevel::Warn, "No scene to save");
            return;
        }

        let dialog = FileDialog::new()
            .add_filter("Scene Files", &["json"])
            .set_title("Save Scene As")
            .set_file_name("untitled.scene.json");

        if let Some(path) = dialog.save_file() {
            let path_str = path.to_string_lossy().to_string();
            match self.state.save_scene_as(path_str.clone()) {
                Ok(()) => {
                    let msg = format!("Saved scene: {}", path_str);
                    log::info!("{}", msg);
                    self.log_to_console(LogLevel::Info, &msg);
                    // Track recent file
                    self.add_to_recent_files(&path_str);
                    // Update window title (clears dirty indicator)
                    self.update_window_title();
                    // Reset autosave timer
                    self.last_autosave_time = Some(Instant::now());
                }
                Err(e) => {
                    let msg = format!("Failed to save scene: {}", e);
                    log::error!("{}", msg);
                    self.log_to_console(LogLevel::Error, &msg);
                }
            }
        }
    }

    /// Checks if autosave should be triggered and saves if needed.
    ///
    /// Autosave conditions:
    /// - Autosave is enabled in preferences
    /// - Scene is dirty (has unsaved changes)
    /// - Scene has a file path (not a new unsaved scene)
    /// - Enough time has passed since last autosave
    fn check_autosave(&mut self) {
        // Check if autosave is enabled
        if !self.preferences.auto_save {
            return;
        }

        // Check if scene is dirty
        if !self.state.is_dirty() {
            return;
        }

        // Check if scene has a file path (don't autosave new scenes)
        if self.state.scene_path().is_none() {
            return;
        }

        // Check if enough time has passed
        let now = Instant::now();
        let interval =
            std::time::Duration::from_secs(self.preferences.auto_save_interval_secs as u64);

        let should_save = match self.last_autosave_time {
            Some(last_time) => now.duration_since(last_time) >= interval,
            None => true, // Never saved, save now if dirty
        };

        if should_save {
            match self.state.save_scene() {
                Ok(()) => {
                    self.last_autosave_time = Some(now);
                    let path = self.state.scene_path().unwrap_or_default().to_string();
                    log::info!("Autosaved scene: {}", path);
                    self.log_to_console(LogLevel::Info, &format!("Autosaved: {}", path));
                    self.update_window_title();
                }
                Err(e) => {
                    log::error!("Autosave failed: {}", e);
                    self.log_to_console(LogLevel::Error, &format!("Autosave failed: {}", e));
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Undo/Redo helper methods
    // -------------------------------------------------------------------------

    /// Undoes the last command.
    ///
    /// # Returns
    ///
    /// `true` if a command was undone.
    pub fn undo(&mut self) -> bool {
        if let Some(scene) = self.state.scene_mut() {
            if self.command_history.undo(scene) {
                self.state.mark_dirty();
                self.update_window_title();
                return true;
            }
        }
        false
    }

    /// Redoes the last undone command.
    ///
    /// # Returns
    ///
    /// `true` if a command was redone.
    pub fn redo(&mut self) -> bool {
        if let Some(scene) = self.state.scene_mut() {
            if self.command_history.redo(scene) {
                self.state.mark_dirty();
                self.update_window_title();
                return true;
            }
        }
        false
    }

    /// Executes a command and adds it to the history.
    ///
    /// # Arguments
    ///
    /// * `command` - The command to execute
    ///
    /// # Returns
    ///
    /// `true` if the command was executed successfully.
    pub fn execute_command(&mut self, command: Box<dyn Command>) -> bool {
        if let Some(scene) = self.state.scene_mut() {
            if self.command_history.execute(command, scene) {
                self.state.mark_dirty();
                self.update_window_title();
                return true;
            }
        }
        false
    }

    /// Returns whether there are commands that can be undone.
    pub fn can_undo(&self) -> bool {
        self.command_history.can_undo()
    }

    /// Returns whether there are commands that can be redone.
    pub fn can_redo(&self) -> bool {
        self.command_history.can_redo()
    }

    // -------------------------------------------------------------------------
    // Entity operations (wired to commands for undo/redo)
    // -------------------------------------------------------------------------

    /// Deletes the currently selected entities using the command system.
    ///
    /// This creates a `DeleteEntityCommand` for each selected entity and executes
    /// them through the command history, allowing the deletions to be undone.
    fn delete_selected_entity(&mut self) {
        // Get all selected entities
        let selection = self.state.selection().to_vec();
        if selection.is_empty() {
            log::debug!("No entity selected to delete");
            return;
        }

        let count = selection.len();
        let mut deleted_count = 0;

        // Delete each selected entity (in reverse order to handle parent-child relationships)
        for entity_id in selection.into_iter().rev() {
            // Get the entity name for the command description
            let entity_name = self
                .state
                .scene()
                .and_then(|s| s.get_entity(entity_id))
                .map(|e| e.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());

            // Create and execute the delete command
            let command = Box::new(DeleteEntityCommand::new(entity_id, &entity_name));
            if self.execute_command(command) {
                deleted_count += 1;
                log::info!("Deleted entity '{}' ({})", entity_name, entity_id);
            }
        }

        if deleted_count > 0 {
            // Clear selection since the entities are gone
            self.state.clear_selection();
            // Sync UI
            self.sync_hierarchy_tree();
            self.sync_inspector_panel();

            if count > 1 {
                log::info!("Deleted {} entities", deleted_count);
            }
        }
    }

    /// Creates a new empty entity using the command system.
    ///
    /// This creates a `CreateEntityCommand` and executes it through the command
    /// history, allowing the creation to be undone.
    fn create_entity(&mut self, name: &str) {
        // Check if we have an active scene
        if self.state.scene().is_none() {
            log::warn!(
                "Cannot create entity: no active scene. Create a new scene first (File > New)"
            );
            return;
        }

        let command = Box::new(CreateEntityCommand::new(name.to_string()));
        if self.execute_command(command) {
            // Sync UI
            self.sync_hierarchy_tree();
            log::info!("Created entity '{}'", name);
        } else {
            log::error!("Failed to execute create entity command");
        }
    }

    /// Renames an entity using the command system.
    ///
    /// This creates a `RenameEntityCommand` and executes it through the command
    /// history, allowing the rename to be undone.
    fn rename_entity(&mut self, entity_id: Uuid, old_name: String, new_name: String) {
        if old_name == new_name {
            return; // No change needed
        }

        let command = Box::new(RenameEntityCommand::new(
            entity_id,
            old_name.clone(),
            new_name.clone(),
        ));
        if self.execute_command(command) {
            // Sync UI
            self.sync_hierarchy_tree();
            log::info!("Renamed entity '{}' to '{}'", old_name, new_name);
        }
    }

    /// Copies the currently selected entities to the clipboard.
    fn copy_selected_entities(&mut self) {
        let selection = self.state.selection().to_vec();
        if selection.is_empty() {
            log::debug!("No entities selected to copy");
            return;
        }

        // Get entity data for all selected entities
        let Some(scene) = self.state.scene() else {
            log::warn!("No scene to copy from");
            return;
        };

        let entities: Vec<_> = selection
            .iter()
            .filter_map(|&id| scene.get_entity(id).cloned())
            .collect();

        if entities.is_empty() {
            log::warn!("Selected entities not found in scene");
            return;
        }

        // Store in clipboard
        self.context_menu.set_clipboard(entities.clone());

        if entities.len() == 1 {
            log::info!("Copied entity '{}'", entities[0].name);
        } else {
            log::info!("Copied {} entities", entities.len());
        }
    }

    /// Pastes entities from the clipboard.
    ///
    /// Creates new entities with new UUIDs and slightly offset positions.
    fn paste_entities(&mut self) {
        if !self.context_menu.has_clipboard() {
            log::debug!("Nothing to paste");
            return;
        }

        let clipboard = self.context_menu.clipboard().to_vec();

        // Create new entities with new UUIDs and offset positions
        let mut new_entities = Vec::new();
        let mut old_to_new_id: std::collections::HashMap<Uuid, Uuid> =
            std::collections::HashMap::new();

        // First pass: create new IDs for all entities
        for entity in &clipboard {
            let new_id = Uuid::new_v4();
            old_to_new_id.insert(entity.id, new_id);
        }

        // Second pass: create new entities with updated IDs and parents
        for entity in clipboard {
            let new_id = old_to_new_id[&entity.id];

            // Update parent reference if it was also copied
            let new_parent = entity
                .parent
                .and_then(|old_parent| old_to_new_id.get(&old_parent).copied());

            // Offset position slightly so the paste is visible
            let mut new_transform = entity.transform;
            new_transform.position.x += 1.0;
            new_transform.position.z += 1.0;

            let new_entity = vibe_scene::EntityData {
                id: new_id,
                name: format!("{} (Copy)", entity.name),
                parent: new_parent,
                transform: new_transform,
                components: entity.components.clone(),
                enabled: entity.enabled,
                tags: entity.tags.clone(),
            };

            new_entities.push(new_entity);
        }

        // Execute paste command
        let command = Box::new(PasteEntitiesCommand::new(new_entities.clone()));
        if self.execute_command(command) {
            // Select the pasted entities
            let new_ids: Vec<Uuid> = new_entities.iter().map(|e| e.id).collect();
            self.state.set_selection(new_ids.clone());

            // Sync UI
            self.sync_hierarchy_tree();
            self.sync_inspector_panel();

            if new_entities.len() == 1 {
                log::info!("Pasted entity '{}'", new_entities[0].name);
            } else {
                log::info!("Pasted {} entities", new_entities.len());
            }
        }
    }

    // -------------------------------------------------------------------------
    // Preferences
    // -------------------------------------------------------------------------

    /// Saves current preferences to disk.
    ///
    /// Updates window size and dock layout before saving.
    fn save_preferences(&mut self) {
        // Update window size from current window
        if let Some(window) = &self.window {
            let size = window.inner_size();
            // Convert physical to logical pixels
            let logical_width = (size.width as f64 / self.scale_factor) as u32;
            let logical_height = (size.height as f64 / self.scale_factor) as u32;
            self.preferences
                .update_window_size(logical_width, logical_height);
        }

        // Sync dock layout from DockContainer to LayoutManager and preferences
        self.sync_dock_layout_to_manager();
        if let Some(preset) = self.layout_manager.current_preset() {
            self.preferences.set_layout_preset(preset);
        } else {
            let layout = self.layout_manager.current_layout().clone();
            self.preferences.set_dock_layout(layout);
        }

        // Save to disk
        if let Err(e) = self.preferences.save() {
            log::error!("Failed to save preferences: {}", e);
        } else {
            log::info!("Preferences saved (including layout)");
        }
    }

    /// Adds a file to the recent files list and saves preferences.
    fn add_to_recent_files(&mut self, path: &str) {
        self.preferences.add_recent_file(path);
        // Save immediately so recent files persist even if editor crashes
        if let Err(e) = self.preferences.save() {
            log::warn!("Failed to save preferences after adding recent file: {}", e);
        }
    }

    /// Handles window resize.
    fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width == 0 || new_size.height == 0 {
            return;
        }

        if let Some(render_state) = &mut self.render_state {
            render_state.config.width = new_size.width;
            render_state.config.height = new_size.height;
            render_state
                .surface
                .configure(&render_state.device, &render_state.config);

            // Recreate depth texture
            let (depth_texture, depth_view) = RenderState::create_depth_texture(
                &render_state.device,
                new_size.width,
                new_size.height,
            );
            render_state.depth_texture = depth_texture;
            render_state.depth_view = depth_view;

            // Resize viewport
            if let Some(viewport) = &mut self.viewport {
                viewport.resize(&render_state.device, new_size.width, new_size.height);
            }
        }
    }

    // NOTE: render() has been moved to renderer.rs
}

impl ApplicationHandler for EditorApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        // Create window with saved size from preferences (or defaults)
        let window_attrs = Window::default_attributes()
            .with_title("Vibe Editor")
            .with_inner_size(LogicalSize::new(
                self.preferences.window_width as f64,
                self.preferences.window_height as f64,
            ));

        let window = Arc::new(event_loop.create_window(window_attrs).unwrap());
        self.window = Some(window.clone());

        // Get scale factor for HiDPI support
        self.scale_factor = window.scale_factor();
        log::info!("Window scale factor: {}", self.scale_factor);

        // Initialize render state
        self.init_render_state(window);

        log::info!("Editor window created");
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                log::info!("Close requested, saving preferences...");
                self.save_preferences();
                event_loop.exit();
            }

            WindowEvent::Resized(size) => {
                self.resize(size);
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                log::info!(
                    "Scale factor changed: {} -> {}",
                    self.scale_factor,
                    scale_factor
                );
                self.scale_factor = scale_factor;

                // Get new physical size from the window
                if let Some(window) = &self.window {
                    let new_size = window.inner_size();
                    self.resize(new_size);
                }
            }

            WindowEvent::RedrawRequested => {
                self.render();

                // Check if exit was requested (e.g., from menu)
                if self.exit_requested {
                    event_loop.exit();
                    return;
                }

                // Request another frame
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }

            WindowEvent::CursorMoved { position, .. } => {
                // Convert from physical pixels to logical pixels for UI
                let scale = self.scale_factor as f32;
                let new_position = Vec2::new(position.x as f32 / scale, position.y as f32 / scale);
                let delta = new_position - self.last_mouse_position;
                self.last_mouse_position = new_position;
                self.mouse_position = new_position;

                // Update whether mouse is in viewport
                self.mouse_in_viewport = self.is_point_in_viewport(new_position);

                // Handle gizmo drag if active
                if self.is_gizmo_dragging() {
                    self.handle_gizmo_drag(new_position);
                } else if self.mouse_in_viewport {
                    // Handle camera controls if Alt + mouse button is held
                    if self.is_camera_navigating() {
                        self.handle_camera_input(delta);
                    } else if !self.left_mouse_held {
                        // Update gizmo hover state (only when not dragging anything)
                        self.handle_gizmo_hover(new_position);
                    }
                }

                let event = UiEvent::MouseMove {
                    position: self.mouse_position,
                };

                // Handle dialog events first (dialogs are modal)
                if self.handle_create_project_event(&event) {
                    // Event consumed by Create Project dialog
                } else if !self.handle_dialog_event(&event) {
                    // Forward to context menu for submenu hover effects
                    self.forward_context_menu_event(&event);

                    // Handle menu events first (for hover effects on dropdown)
                    self.handle_menu_event(&event);
                    self.ui.handle_event(&event);
                }

                // Update cursor based on current state (gizmo, camera, or UI)
                self.update_cursor();
            }

            WindowEvent::MouseInput { state, button, .. } => {
                let ui_button = match button {
                    WinitMouseButton::Left => MouseButton::Left,
                    WinitMouseButton::Right => MouseButton::Right,
                    WinitMouseButton::Middle => MouseButton::Middle,
                    WinitMouseButton::Other(n) => MouseButton::Other(n as u8),
                    _ => MouseButton::Other(0),
                };
                let ui_state = match state {
                    ElementState::Pressed => ButtonState::Pressed,
                    ElementState::Released => ButtonState::Released,
                };

                // Track mouse button state for camera controls (Unity/Unreal style: Alt + mouse)
                match button {
                    WinitMouseButton::Left => {
                        if state == ElementState::Pressed {
                            self.left_mouse_held = true;
                            // Reset last mouse position when starting potential camera control
                            self.last_mouse_position = self.mouse_position;
                            // NOTE: Don't close context menu here - wait until after event forwarding
                            // so submenu item clicks can be processed first
                            // Update cursor for Alt+LMB orbit mode
                            self.update_cursor();
                        } else {
                            self.left_mouse_held = false;
                            // Restore default cursor
                            self.update_cursor();
                        }
                    }
                    WinitMouseButton::Right => {
                        if state == ElementState::Pressed {
                            self.right_mouse_held = true;
                            // Reset last mouse position when starting potential camera control
                            self.last_mouse_position = self.mouse_position;
                            // Update cursor for Alt+RMB zoom mode
                            self.update_cursor();
                        } else {
                            // On release, check if we should open context menu
                            // (only if mouse didn't move much and Alt wasn't used for camera zoom)
                            let mouse_delta =
                                (self.mouse_position - self.last_mouse_position).length();
                            let was_camera_navigation = mouse_delta > 5.0 && self.is_alt_held();
                            if !was_camera_navigation && mouse_delta < 5.0 {
                                self.open_context_menu(self.mouse_position);
                            }
                            self.right_mouse_held = false;
                            // Restore default cursor
                            self.update_cursor();
                        }
                    }
                    WinitMouseButton::Middle => {
                        self.middle_mouse_held = state == ElementState::Pressed;
                        if self.middle_mouse_held {
                            self.last_mouse_position = self.mouse_position;
                        }
                        // Update cursor for Alt+MMB pan mode
                        self.update_cursor();
                    }
                    _ => {}
                }

                // Convert winit modifiers to vibe_ui modifiers
                let mods = self.keyboard_modifiers.state();
                let ui_modifiers = UiModifiers {
                    shift: mods.shift_key(),
                    ctrl: mods.control_key(),
                    alt: mods.alt_key(),
                    logo: mods.super_key(),
                };

                let event = UiEvent::MouseButton {
                    button: ui_button,
                    state: ui_state,
                    position: self.mouse_position,
                    modifiers: ui_modifiers,
                };

                // Handle dialog events first (dialogs are modal and block everything)
                if self.handle_create_project_event(&event) {
                    // Event consumed by Create Project dialog - skip all other handling
                } else if self.handle_dialog_event(&event) {
                    // Event consumed by dialog - skip all other handling
                } else {
                    // Handle menu events (menus need to capture clicks outside their widget rect)
                    // Forward to context menu first for submenu handling
                    let context_menu_was_open = self.context_menu.is_open();
                    let context_menu_handled = self.forward_context_menu_event(&event);

                    if context_menu_handled {
                        // Context menu item clicked - process events immediately
                        self.handle_context_menu_events();
                        // Close context menu after processing the action
                        self.close_context_menu();
                    } else if context_menu_was_open
                        && ui_button == MouseButton::Left
                        && ui_state == ButtonState::Pressed
                    {
                        // User clicked outside context menu - close it
                        self.close_context_menu();
                    } else if !self.handle_menu_event(&event) {
                        self.ui.handle_event(&event);
                    }
                }

                // Handle gizmo and viewport interactions on left click
                // Skip if Alt is held (Alt+LMB is for camera orbit)
                if button == WinitMouseButton::Left && !self.is_alt_held() {
                    if state == ElementState::Pressed {
                        // Try to start gizmo drag first
                        if self.mouse_in_viewport && self.try_start_gizmo_drag(self.mouse_position)
                        {
                            // Gizmo drag started, update cursor
                            self.update_cursor();
                        } else if self.mouse_in_viewport {
                            // If gizmo drag didn't start, do entity picking
                            self.handle_viewport_pick(self.mouse_position);
                        }
                    } else {
                        // End gizmo drag on release
                        let was_dragging = self.is_gizmo_dragging();
                        self.end_gizmo_drag();
                        if was_dragging {
                            // Restore cursor after gizmo drag
                            self.update_cursor();
                        }
                    }
                }
            }

            WindowEvent::MouseWheel { delta, .. } => {
                let scroll_delta = match delta {
                    winit::event::MouseScrollDelta::LineDelta(x, y) => {
                        Vec2::new(x * 20.0, y * 20.0)
                    }
                    winit::event::MouseScrollDelta::PixelDelta(p) => {
                        Vec2::new(p.x as f32, p.y as f32)
                    }
                };

                // Handle camera zoom when mouse is in viewport
                if self.mouse_in_viewport {
                    self.handle_camera_zoom(scroll_delta.y);
                }

                let event = UiEvent::MouseWheel {
                    delta: scroll_delta,
                    position: self.mouse_position,
                };
                self.ui.handle_event(&event);
            }

            WindowEvent::ModifiersChanged(modifiers) => {
                self.keyboard_modifiers = modifiers;
            }

            WindowEvent::KeyboardInput { event, .. } => {
                let key = match event.physical_key {
                    PhysicalKey::Code(code) => event_handler::convert_key_code(code),
                    _ => vibe_ui::event::KeyCode::Unknown,
                };

                let modifiers = vibe_ui::event::Modifiers::default(); // TODO: Track modifiers

                // Handle keyboard shortcuts (skip if dialog is open - dialog handles its own keys)
                if event.state == ElementState::Pressed && !self.has_active_dialog() {
                    use winit::keyboard::KeyCode as WK;

                    // Check for modifier keys (Ctrl on Windows/Linux, Cmd on macOS)
                    #[cfg(target_os = "macos")]
                    let cmd_or_ctrl = self.keyboard_modifiers.state().super_key();
                    #[cfg(not(target_os = "macos"))]
                    let cmd_or_ctrl = self.keyboard_modifiers.state().control_key();

                    let shift_held = self.keyboard_modifiers.state().shift_key();

                    if let PhysicalKey::Code(code) = event.physical_key {
                        // Handle global shortcuts first (they work everywhere)
                        let handled = match code {
                            // Undo: Ctrl+Z / Cmd+Z
                            WK::KeyZ if cmd_or_ctrl && !shift_held => {
                                if self.undo() {
                                    self.sync_hierarchy_tree();
                                    self.sync_inspector_panel();
                                }
                                true
                            }
                            // Redo: Ctrl+Y or Ctrl+Shift+Z / Cmd+Y or Cmd+Shift+Z
                            WK::KeyY if cmd_or_ctrl => {
                                if self.redo() {
                                    self.sync_hierarchy_tree();
                                    self.sync_inspector_panel();
                                }
                                true
                            }
                            WK::KeyZ if cmd_or_ctrl && shift_held => {
                                if self.redo() {
                                    self.sync_hierarchy_tree();
                                    self.sync_inspector_panel();
                                }
                                true
                            }
                            // Open: Ctrl+O / Cmd+O
                            WK::KeyO if cmd_or_ctrl => {
                                self.show_open_dialog();
                                true
                            }
                            // Save: Ctrl+S / Cmd+S
                            WK::KeyS if cmd_or_ctrl && !shift_held => {
                                self.save_scene();
                                true
                            }
                            // Save As: Ctrl+Shift+S / Cmd+Shift+S
                            WK::KeyS if cmd_or_ctrl && shift_held => {
                                self.show_save_as_dialog();
                                true
                            }
                            // New Scene: Ctrl+N / Cmd+N
                            WK::KeyN if cmd_or_ctrl => {
                                self.new_scene();
                                true
                            }
                            // Copy: Ctrl+C / Cmd+C
                            WK::KeyC if cmd_or_ctrl => {
                                self.copy_selected_entities();
                                true
                            }
                            // Paste: Ctrl+V / Cmd+V
                            WK::KeyV if cmd_or_ctrl => {
                                self.paste_entities();
                                true
                            }
                            _ => false,
                        };

                        // If not handled by undo/redo, check other shortcuts
                        if !handled {
                            match code {
                                // Tool mode shortcuts (Q/W/E/R)
                                WK::KeyQ if self.mouse_in_viewport => {
                                    self.set_gizmo_mode(GizmoMode::Select);
                                }
                                WK::KeyW if self.mouse_in_viewport => {
                                    self.set_gizmo_mode(GizmoMode::Translate);
                                }
                                WK::KeyE if self.mouse_in_viewport => {
                                    self.set_gizmo_mode(GizmoMode::Rotate);
                                }
                                WK::KeyR if self.mouse_in_viewport => {
                                    self.set_gizmo_mode(GizmoMode::Scale);
                                }
                                WK::KeyF if self.mouse_in_viewport => {
                                    // Focus on selected entity or origin
                                    self.focus_camera_on_selection();
                                }
                                WK::Home if self.mouse_in_viewport => {
                                    // Reset camera to default position
                                    self.reset_camera();
                                }
                                WK::Backquote => {
                                    // Toggle console visibility
                                    self.toggle_console();
                                }
                                WK::Delete | WK::Backspace => {
                                    // Delete selected entity
                                    self.delete_selected_entity();
                                }
                                _ => {}
                            }
                        }
                    }
                }

                let ui_event = if event.state == ElementState::Pressed {
                    UiEvent::KeyDown { key, modifiers }
                } else {
                    UiEvent::KeyUp { key, modifiers }
                };

                // Handle dialog events first (dialogs are modal)
                if self.handle_create_project_event(&ui_event) {
                    // Event consumed by Create Project dialog
                } else if !self.handle_dialog_event(&ui_event) {
                    self.ui.handle_event(&ui_event);
                }

                // Also send CharInput events for text input (winit provides text in event.text)
                if event.state == ElementState::Pressed {
                    if let Some(text) = &event.text {
                        for c in text.chars() {
                            let char_event = UiEvent::CharInput { char: c };
                            // Route to dialogs first
                            if self.handle_create_project_event(&char_event) {
                                // Consumed by Create Project dialog
                            } else if !self.handle_dialog_event(&char_event) {
                                self.ui.handle_event(&char_event);
                            }
                        }
                    }
                }
            }

            _ => {}
        }
    }
}
