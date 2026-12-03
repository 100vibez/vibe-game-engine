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

// Internal modules (extracted from this file)
mod context_menus;
mod input;
mod menus;
mod playmode;
mod prefs;
pub mod project_ops;
mod project_state;
mod scene_ops;
mod tools;
mod window_events;

// Re-export RenderState for use in this module
use render_state::RenderState;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec2;
use uuid::Uuid;
use winit::{
    dpi::PhysicalSize,
    event::Modifiers as WinitModifiers,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

use vibe_ui::prelude::*;
use vibe_ui::render::{TextRenderer, UiPipeline};

use crate::commands::{Command, TransformChangeCommand};
use crate::context_menu::ContextMenuState;
use crate::dialogs::{ConfirmSaveDialog, ConfirmSaveResult, ProjectBrowserDialog};
use crate::entity_renderer::EntityRenderer;
use crate::gizmo::{GizmoMode, GizmoRenderer};
use crate::grid::GridRenderer;
use crate::layout::LayoutManager;
use crate::mesh_thumbnails::MeshThumbnailRenderer;
use crate::picking;
use crate::preferences::EditorPreferences;
use crate::recent_projects::RecentProjectsManager;
use crate::scene::{OpenScene, SceneManager};
use crate::thumbnails::ThumbnailCache;
use crate::viewport::Viewport3D;

use project_ops::ProjectState;
use vibe_assets::AssetRegistry;

/// Action deferred until confirm save dialog is resolved.
///
/// When an action would discard unsaved changes, we store it here
/// and show the confirm save dialog. The action is executed after
/// the user chooses Save, Don't Save, or Cancel.
#[derive(Debug, Clone)]
pub enum PendingAction {
    /// Close a specific scene by index.
    CloseScene(usize),
    /// Open a scene file.
    #[allow(dead_code)] // Reserved for file open workflow with save check
    OpenScene(std::path::PathBuf),
    /// Create a new scene.
    NewScene,
    /// Exit the editor.
    ExitEditor,
}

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

    /// Scene manager for multiple open scenes.
    scene_manager: SceneManager,

    /// Current play state (Editing, Playing, Paused).
    play_state: playmode::PlayState,

    /// Saved state for restoring after play mode ends.
    saved_play_state: Option<playmode::SavedPlayState>,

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

    /// Mapping from `TreeNodeId` to entity `Uuid` (for selection sync).
    tree_node_to_entity: HashMap<u64, Uuid>,

    /// Currently displayed entity in the inspector.
    inspected_entity: Option<Uuid>,

    /// Currently selected asset path in the asset browser (for inspector display).
    /// This is mutually exclusive with entity selection - when an asset is selected,
    /// the inspector shows asset info; when an entity is selected, it shows entity properties.
    selected_asset_path: Option<std::path::PathBuf>,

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

    /// Handle to the scene tab bar widget in the viewport panel.
    scene_tabs: Option<WidgetHandle>,

    /// Dialog manager for modal dialogs.
    dialog_manager: vibe_ui::widgets::DialogManager,

    /// Create Project dialog.
    create_project_dialog: crate::dialogs::CreateProjectDialog,

    /// Project Browser dialog.
    project_browser: ProjectBrowserDialog,

    /// Confirm Save dialog (shown when closing dirty scenes).
    confirm_save_dialog: ConfirmSaveDialog,

    /// Pending action waiting for confirm save dialog resolution.
    pending_action: Option<PendingAction>,

    /// Currently loaded project state.
    current_project: Option<ProjectState>,

    /// Asset registry for the current project.
    /// Contains all discovered assets with their GUIDs and metadata.
    asset_registry: Option<AssetRegistry>,

    /// Manager for recently opened projects.
    recent_projects: RecentProjectsManager,

    /// Whether the project browser should be shown on startup.
    show_project_browser_on_startup: bool,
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

        // Load recent projects from disk
        let recent_projects = Self::load_recent_projects(&preferences);

        // Determine if we should show the project browser on startup
        // (show if no auto-load preference or no last project path)
        let show_project_browser_on_startup = !preferences.project.auto_load_last_project
            || preferences.project.last_project_path.is_none();

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        Self {
            window: None,
            instance,
            render_state: None,
            ui: UiContext::new(),
            overlay_draw_list: vibe_ui::draw::DrawList::new(),
            scene_manager: SceneManager::new(),
            play_state: playmode::PlayState::default(),
            saved_play_state: None,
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
            selected_asset_path: None,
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
            keyboard_modifiers: WinitModifiers::default(),
            context_menu: ContextMenuState::new(),
            context_menu_widget: None,
            menu_bar: None,
            exit_requested: false,
            last_autosave_time: None,
            layout_manager: Self::create_layout_manager(&preferences),
            preferences,
            dock_container: None,
            scene_tabs: None,
            dialog_manager: vibe_ui::widgets::DialogManager::new(),
            create_project_dialog: crate::dialogs::CreateProjectDialog::new(),
            project_browser: ProjectBrowserDialog::new(),
            confirm_save_dialog: ConfirmSaveDialog::new(),
            pending_action: None,
            current_project: None,
            asset_registry: None,
            recent_projects,
            show_project_browser_on_startup,
        }
    }

    /// Loads recent projects from the configured location.
    fn load_recent_projects(preferences: &EditorPreferences) -> RecentProjectsManager {
        // Get the recent projects file path (relative to config dir)
        let config_dir = EditorPreferences::preferences_path()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let recent_projects_path = config_dir.join(&preferences.project.recent_projects_path);

        match RecentProjectsManager::load(&recent_projects_path) {
            Ok(mut manager) => {
                // Prune missing projects on load
                let pruned = manager.prune_missing();
                if pruned > 0 {
                    log::info!("Pruned {} missing projects from recent list", pruned);
                }
                manager
            }
            Err(e) => {
                log::debug!("Could not load recent projects: {}", e);
                RecentProjectsManager::default()
            }
        }
    }

    /// Creates a `LayoutManager` from saved preferences.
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
                apply_limit_buckets: false,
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
            color_space: wgpu::SurfaceColorSpace::Auto,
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

        // Initialize mesh thumbnail renderer before transferring ownership
        let mesh_renderer = MeshThumbnailRenderer::new(&device);
        self.thumbnail_cache.set_mesh_renderer(mesh_renderer);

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

        let selection = self.active_selection();
        if selection.is_empty() {
            return false;
        }
        let entity_id = selection[0];

        let (ray, camera_distance) = match self.create_viewport_ray(screen_pos) {
            Some(r) => r,
            None => return false,
        };

        // Get selected entity's transform - use bridge method
        let scene = match self.active_scene() {
            Some(s) => s.clone(),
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

        // Get first selected entity ID - use bridge method
        let selection = self.active_selection();
        if selection.is_empty() {
            return;
        }
        let entity_id = selection[0];

        // First: Check if dragging and calculate deltas (releases borrow after block)
        let (new_position, new_rotation, new_scale) = {
            let render_state = match &mut self.render_state {
                Some(rs) => rs,
                None => return,
            };

            if !render_state.gizmo_renderer.is_dragging() {
                return;
            }

            match self.gizmo_mode {
                GizmoMode::Translate => {
                    let pos = render_state
                        .gizmo_renderer
                        .calculate_translate_delta(&ray, camera_pos);
                    (pos, None, None)
                }
                GizmoMode::Rotate => {
                    let rot = render_state
                        .gizmo_renderer
                        .calculate_rotate_delta(&ray, camera_pos);
                    (None, rot, None)
                }
                GizmoMode::Scale => {
                    let scale = render_state
                        .gizmo_renderer
                        .calculate_scale_delta(&ray, camera_pos);
                    (None, None, scale)
                }
                GizmoMode::Select => return,
            }
        }; // render_state borrow released here

        // Second: Update scene (separate borrow)
        if let Some(new_pos) = new_position {
            if let Some(scene) = self.active_scene_mut() {
                if let Some(entity) = scene.get_entity_mut(entity_id) {
                    entity.transform.position = new_pos;
                }
            }
            // Update gizmo position to follow entity (separate borrow)
            if let Some(render_state) = &mut self.render_state {
                render_state
                    .gizmo_renderer
                    .set_transform(new_pos, glam::Quat::IDENTITY);
            }
        }

        if let Some(new_rot) = new_rotation {
            if let Some(scene) = self.active_scene_mut() {
                if let Some(entity) = scene.get_entity_mut(entity_id) {
                    entity.transform.rotation = new_rot;
                }
            }
        }

        if let Some(new_scl) = new_scale {
            if let Some(scene) = self.active_scene_mut() {
                if let Some(entity) = scene.get_entity_mut(entity_id) {
                    entity.transform.scale = new_scl;
                }
            }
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
        let selection = self.active_selection();
        if selection.is_empty() {
            if let Some(render_state) = &mut self.render_state {
                render_state.gizmo_renderer.end_drag();
            }
            return;
        }
        let entity_id = selection[0];

        // Get current (final) transform values from the scene - use bridge method
        let scene = match self.active_scene() {
            Some(s) => s.clone(),
            None => {
                if let Some(render_state) = &mut self.render_state {
                    render_state.gizmo_renderer.end_drag();
                }
                return;
            }
        };
        let (entity_name, new_position, new_rotation, new_scale) = {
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

            // Execute through per-scene command history (enables merging for rapid drags)
            let executed = if let Some(scene) = self.scene_manager.active_scene_mut() {
                scene.execute_command(Box::new(cmd))
            } else {
                false
            };

            if executed {
                self.mark_active_scene_dirty();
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
            .is_some_and(|rs| rs.gizmo_renderer.is_dragging())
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

        // Get scene - use bridge method to check both SceneManager and legacy state
        let scene = match self.active_scene() {
            Some(s) => s.clone(), // Clone to avoid borrow issues
            None => {
                log::debug!("No scene loaded, clearing selection");
                self.clear_active_selection();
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
        match picking::pick_entity(&ray, &scene) {
            Some(result) => {
                // Get entity name for logging
                let entity_name = scene
                    .get_entity(result.entity_id)
                    .map_or("Unknown", |e| e.name.as_str());

                log::info!(
                    "Picked entity '{}' (id: {:?}) at distance {:.2}, hit point: {:?}",
                    entity_name,
                    result.entity_id,
                    result.distance,
                    result.hit_point
                );

                // Update selection using unified method (also clears asset selection)
                self.set_active_selection(vec![result.entity_id]);

                // Sync inspector to show entity properties
                self.sync_inspector_panel();
            }
            None => {
                log::debug!("No entity under cursor, clearing selection");
                self.clear_active_selection();
                self.sync_inspector_panel();
            }
        }
    }

    // NOTE: handle_tree_events, handle_property_events, handle_tool_button_events,
    //       and handle_console_events have been moved to panel_sync.rs

    // NOTE: Context menu methods moved to context_menus.rs
    // NOTE: focus_on_entity moved to context_menus.rs

    // NOTE: set_gizmo_mode, update_tool_mode_text, update_tool_button_highlighting
    //       moved to tools.rs

    // NOTE: Play mode functions moved to playmode.rs

    // -------------------------------------------------------------------------
    // Undo/Redo helper methods
    // -------------------------------------------------------------------------

    /// Undoes the last command.
    ///
    /// # Returns
    ///
    /// `true` if a command was undone.
    pub fn undo(&mut self) -> bool {
        let result = if let Some(scene) = self.scene_manager.active_scene_mut() {
            scene.undo()
        } else {
            false
        };

        if result {
            self.mark_active_scene_dirty();
            self.update_window_title();
        }
        result
    }

    /// Redoes the last undone command.
    ///
    /// # Returns
    ///
    /// `true` if a command was redone.
    pub fn redo(&mut self) -> bool {
        let result = if let Some(scene) = self.scene_manager.active_scene_mut() {
            scene.redo()
        } else {
            false
        };

        if result {
            self.mark_active_scene_dirty();
            self.update_window_title();
        }
        result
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
        let result = if let Some(scene) = self.scene_manager.active_scene_mut() {
            scene.execute_command(command)
        } else {
            false
        };

        if result {
            self.mark_active_scene_dirty();
            self.update_window_title();
        }
        result
    }

    /// Returns whether there are commands that can be undone.
    #[allow(dead_code)] // Used for menu state querying
    pub fn can_undo(&self) -> bool {
        self.scene_manager
            .active_scene()
            .is_some_and(OpenScene::can_undo)
    }

    /// Returns whether there are commands that can be redone.
    #[allow(dead_code)] // Used for menu state querying
    pub fn can_redo(&self) -> bool {
        self.scene_manager
            .active_scene()
            .is_some_and(OpenScene::can_redo)
    }

    // NOTE: Entity operations moved to scene_ops.rs
    // NOTE: Preferences methods moved to prefs.rs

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
    // NOTE: ApplicationHandler impl has been moved to window_events.rs

    // -------------------------------------------------------------------------
    // Scene Bridge Methods
    // -------------------------------------------------------------------------

    /// Returns a reference to the active scene document.
    pub fn active_scene(&self) -> Option<&vibe_scene::SceneDocument> {
        self.scene_manager.active_scene().map(OpenScene::document)
    }

    /// Returns a mutable reference to the active scene document.
    pub fn active_scene_mut(&mut self) -> Option<&mut vibe_scene::SceneDocument> {
        self.scene_manager
            .active_scene_mut()
            .map(OpenScene::document_mut)
    }

    /// Returns the selection for the active scene.
    pub fn active_selection(&self) -> &[uuid::Uuid] {
        static EMPTY: &[uuid::Uuid] = &[];
        self.scene_manager
            .active_scene()
            .map_or(EMPTY, OpenScene::selection)
    }

    /// Sets the selection for the active scene.
    ///
    /// Also clears any asset selection since entity and asset selection are mutually exclusive.
    pub fn set_active_selection(&mut self, selection: Vec<uuid::Uuid>) {
        // Clear asset selection - entity and asset selection are mutually exclusive
        self.selected_asset_path = None;

        if let Some(scene) = self.scene_manager.active_scene_mut() {
            scene.set_selection(selection);
        }
    }

    /// Clears the selection for the active scene.
    pub fn clear_active_selection(&mut self) {
        if let Some(scene) = self.scene_manager.active_scene_mut() {
            scene.clear_selection();
        }
    }

    /// Returns whether the active scene has unsaved changes.
    pub fn is_active_scene_dirty(&self) -> bool {
        self.scene_manager
            .active_scene()
            .is_some_and(OpenScene::is_dirty)
    }

    /// Marks the active scene as dirty (has unsaved changes).
    pub fn mark_active_scene_dirty(&mut self) {
        if let Some(scene) = self.scene_manager.active_scene_mut() {
            scene.mark_dirty();
        }
    }

    // -------------------------------------------------------------------------
    // Confirm Save Dialog Methods
    // -------------------------------------------------------------------------

    /// Processes the confirm save dialog result.
    ///
    /// This should be called each frame to check if the dialog has been resolved.
    /// Returns true if a pending action was executed.
    pub fn process_confirm_save_dialog(&mut self, screen_size: vibe_ui::widget::Size) -> bool {
        // Check for dialog result
        let result = self.confirm_save_dialog.take_result();
        let result = match result {
            Some(r) => r,
            None => return false,
        };

        // Take the pending action
        let action = match self.pending_action.take() {
            Some(a) => a,
            None => return false,
        };

        match result {
            ConfirmSaveResult::Save => {
                // Save the active scene, then execute the action
                // Note: save_scene() handles errors internally via logging
                self.save_scene();
                // Execute action after save attempt
                // TODO: Ideally we'd check save success, but save_scene doesn't return a result
                self.execute_pending_action(action, screen_size);
                true
            }
            ConfirmSaveResult::DontSave => {
                // Execute action without saving
                self.execute_pending_action(action, screen_size);
                true
            }
            ConfirmSaveResult::Cancel => {
                // Action cancelled, do nothing
                log::debug!("Action cancelled by user");
                false
            }
        }
    }

    /// Executes a pending action after confirm save dialog resolves.
    fn execute_pending_action(
        &mut self,
        action: PendingAction,
        screen_size: vibe_ui::widget::Size,
    ) {
        match action {
            PendingAction::CloseScene(idx) => {
                self.scene_manager.close_scene(idx);
                self.update_window_title();
                self.sync_hierarchy_tree();
                self.sync_inspector_panel();
            }
            PendingAction::OpenScene(path) => {
                // Load the scene file
                let path_str = path.to_string_lossy().to_string();
                self.open_scene(&path_str);
            }
            PendingAction::NewScene => {
                self.new_scene();
            }
            PendingAction::ExitEditor => {
                // Check if there are more dirty scenes
                if self.scene_manager.has_unsaved_changes() {
                    // Show dialog for next dirty scene
                    self.request_exit_with_save_check(screen_size);
                } else {
                    self.exit_requested = true;
                }
            }
        }
    }

    /// Requests closing a scene, showing confirm save dialog if dirty.
    ///
    /// Returns true if the scene can be closed immediately (not dirty).
    pub fn request_close_scene_with_save_check(
        &mut self,
        idx: usize,
        screen_size: vibe_ui::widget::Size,
    ) -> bool {
        if let Some(scene) = self.scene_manager.get(idx) {
            if scene.is_dirty() {
                let name = scene.display_name();
                self.pending_action = Some(PendingAction::CloseScene(idx));
                self.confirm_save_dialog.show(screen_size, &name);
                return false;
            }
        }
        // Scene is not dirty or doesn't exist - can close immediately
        true
    }

    /// Requests creating a new scene, showing confirm save dialog if active scene is dirty.
    ///
    /// Returns true if the new scene can be created immediately.
    pub fn request_new_scene_with_save_check(
        &mut self,
        screen_size: vibe_ui::widget::Size,
    ) -> bool {
        if let Some(scene) = self.scene_manager.active_scene() {
            if scene.is_dirty() {
                let name = scene.display_name();
                self.pending_action = Some(PendingAction::NewScene);
                self.confirm_save_dialog.show(screen_size, &name);
                return false;
            }
        }
        true
    }

    /// Requests opening a scene, showing confirm save dialog if active scene is dirty.
    ///
    /// Returns true if the scene can be opened immediately.
    #[allow(dead_code)] // Reserved for file open workflow with save check
    pub fn request_open_scene_with_save_check(
        &mut self,
        path: std::path::PathBuf,
        screen_size: vibe_ui::widget::Size,
    ) -> bool {
        if let Some(scene) = self.scene_manager.active_scene() {
            if scene.is_dirty() {
                let name = scene.display_name();
                self.pending_action = Some(PendingAction::OpenScene(path));
                self.confirm_save_dialog.show(screen_size, &name);
                return false;
            }
        }
        true
    }

    /// Requests exiting the editor, showing confirm save dialog if there are dirty scenes.
    ///
    /// Returns true if the editor can exit immediately.
    pub fn request_exit_with_save_check(&mut self, screen_size: vibe_ui::widget::Size) -> bool {
        // Find the first dirty scene
        let dirty_scenes = self.scene_manager.dirty_scenes();
        if let Some((idx, scene)) = dirty_scenes.first() {
            let name = scene.display_name();
            self.pending_action = Some(PendingAction::ExitEditor);
            self.confirm_save_dialog.show(screen_size, &name);
            // Store the index for when we need to save this specific scene
            // For now, we rely on active scene for saving
            let _ = idx; // silence unused warning
            return false;
        }
        true
    }

    /// Returns whether the confirm save dialog is currently visible.
    #[allow(dead_code)] // Public API for querying dialog state
    pub fn is_confirm_save_dialog_visible(&self) -> bool {
        self.confirm_save_dialog.is_visible()
    }
}
