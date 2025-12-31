//! Editor application and main loop.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec2;
use uuid::Uuid;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, MouseButton as WinitMouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::PhysicalKey,
    window::{Window, WindowId},
};

use vibe_ui::event::{ButtonState, MouseButton};
use vibe_ui::prelude::*;
use vibe_ui::render::{TextRenderer, UiPipeline};

use crate::entity_renderer::EntityRenderer;
use crate::gizmo::{GizmoMode, GizmoRenderer};
use crate::grid::GridRenderer;
use crate::panels::{AssetBrowser, ConsolePanel, ConsolePanelEvent, LogLevel};
use crate::picking;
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

    /// Editor state (scene, selection, etc.).
    state: EditorState,

    /// 3D viewport.
    viewport: Option<Viewport3D>,

    /// Current mouse position.
    mouse_position: Vec2,

    /// Last mouse position (for delta calculation).
    last_mouse_position: Vec2,

    /// Whether the right mouse button is held (for orbit).
    right_mouse_held: bool,

    /// Whether the middle mouse button is held (for pan).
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
}

/// GPU render state.
struct RenderState {
    surface: wgpu::Surface<'static>,
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    config: wgpu::SurfaceConfiguration,
    ui_pipeline: UiPipeline,
    text_renderer: TextRenderer,
    grid_renderer: GridRenderer,
    entity_renderer: EntityRenderer,
    gizmo_renderer: GizmoRenderer,
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
}

impl EditorApp {
    /// Creates a new editor application.
    pub fn new() -> Self {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        Self {
            window: None,
            instance,
            render_state: None,
            ui: UiContext::new(),
            state: EditorState::new(),
            viewport: None,
            mouse_position: Vec2::ZERO,
            last_mouse_position: Vec2::ZERO,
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
            Self::create_depth_texture(&device, size.width, size.height);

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

    /// Creates a depth texture for 3D rendering.
    fn create_depth_texture(
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Editor Depth Texture"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// Finds the viewport widget and returns its bounds.
    fn find_viewport_bounds(&self) -> Option<vibe_ui::widget::Rect> {
        // Find the viewport panel by iterating through widgets
        // Look for the panel named "Viewport"
        let root = self.ui.root();
        self.find_widget_by_name_recursive(root, "Viewport")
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

    /// Builds the initial UI layout.
    /// Styled to match professional game editors (Unity/Godot/Unreal).
    fn build_ui(&mut self) {
        use vibe_ui::layout::*;
        use vibe_ui::theme::Color;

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

        // File operations button group
        let file_group = self.ui.add_child(
            toolbar,
            Container::new().with_name("FileGroup").with_layout(
                LayoutStyle::new()
                    .flex()
                    .row()
                    .gap_px(4.0)
                    .items_center(),
            ),
        );

        self.ui.add_child(
            file_group,
            Button::new("New")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(button_bg)
                .with_text_color(button_text),
        );

        self.ui.add_child(
            file_group,
            Button::new("Open")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(button_bg)
                .with_text_color(button_text),
        );

        self.ui.add_child(
            file_group,
            Button::new("Save")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(button_height))
                .with_background(button_bg)
                .with_text_color(button_text),
        );

        // Separator
        self.ui
            .add_child(toolbar, Text::new("|").with_color(border_color));

        // Scene name indicator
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
            Container::new().with_name("ToolGroup").with_layout(
                LayoutStyle::new()
                    .flex()
                    .row()
                    .gap_px(4.0)
                    .items_center(),
            ),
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
            Container::new().with_name("PlayGroup").with_layout(
                LayoutStyle::new()
                    .flex()
                    .row()
                    .gap_px(4.0)
                    .items_center(),
            ),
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

        // Main content area
        let content = self.ui.add_child(
            root,
            Container::new().with_name("Content").with_layout(
                LayoutStyle::new()
                    .flex()
                    .row()
                    .flex_grow(1.0)
                    .width(Dimension::Percent(1.0)),
            ),
        );

        // Left panel - Hierarchy (with header)
        let hierarchy = self.ui.add_child(
            content,
            Panel::new()
                .with_name("HierarchyPanel")
                .with_background(panel_bg)
                .with_border(border_color)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width_px(220.0)
                        .height(Dimension::Percent(1.0)),
                ),
        );

        // Hierarchy header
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

        // Hierarchy content area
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

        // Hierarchy tree widget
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

        // Sync tree with scene (if any)
        self.sync_hierarchy_tree();

        // Center area - contains Viewport and Console in vertical split
        let center_area = self.ui.add_child(
            content,
            Container::new().with_name("CenterArea").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .flex_grow(1.0)
                    .height(Dimension::Percent(1.0)),
            ),
        );

        // Viewport (upper portion, takes most space)
        let viewport_panel = self.ui.add_child(
            center_area,
            Container::new().with_name("Viewport").with_layout(
                LayoutStyle::new()
                    .flex()
                    .column()
                    .flex_grow(1.0)
                    .width(Dimension::Percent(1.0)),
            ),
        );

        // Tool mode indicator overlay in viewport (top-left corner)
        // Note: This is placed as a simple text at the start of the viewport container
        // since vibe_ui doesn't support absolute positioning with insets yet
        let tool_mode_text = self.ui.add_child(
            viewport_panel,
            Text::new("Move (W)")
                .with_color(Color::from_hex("#ffffff").unwrap())
                .with_layout(LayoutStyle::new().padding_px(8.0)),
        );
        self.tool_mode_text = Some(tool_mode_text);

        // Console panel container (lower portion, ~180px height)
        let console_container = self.ui.add_child(
            center_area,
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
                        .height_px(180.0),
                ),
        );
        self.console_panel_container = Some(console_container);

        // Console header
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

        // Console content area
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

        // Console panel widget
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

        // Add initial welcome message to console
        if let Some(cp) = self.ui.get_mut::<ConsolePanel>(console_panel) {
            cp.info("Vibe Editor initialized");
            cp.debug("Console panel ready");
        }

        // Right panel - Inspector (with header)
        let inspector = self.ui.add_child(
            content,
            Panel::new()
                .with_name("InspectorPanel")
                .with_background(panel_bg)
                .with_border(border_color)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width_px(280.0)
                        .height(Dimension::Percent(1.0)),
                ),
        );

        // Inspector header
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

        // Inspector content area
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

        // Property grid for entity inspection - initialize with placeholder section
        let property_grid = self.ui.add_child(
            inspector_content,
            PropertyGrid::new()
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0))
                        .min_height(Dimension::Length(100.0)), // Ensure minimum visibility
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
        self.ui.add_child(
            status,
            Text::new("|").with_color(separator_color),
        );

        // Entity count text
        let status_entity_count_text = self.ui.add_child(
            status,
            Text::new("Entities: 0")
                .with_color(status_text_color)
                .with_layout(LayoutStyle::new().width_px(100.0)),
        );
        self.status_entity_count_text = Some(status_entity_count_text);

        // Separator
        self.ui.add_child(
            status,
            Text::new("|").with_color(separator_color),
        );

        // Camera position text
        let status_camera_text = self.ui.add_child(
            status,
            Text::new("Cam: (0.0, 0.0, 0.0)")
                .with_color(status_text_color)
                .with_layout(LayoutStyle::new().width_px(180.0)),
        );
        self.status_camera_text = Some(status_camera_text);

        // Separator
        self.ui.add_child(
            status,
            Text::new("|").with_color(separator_color),
        );

        // Frame time / FPS text
        let status_fps_text = self.ui.add_child(
            status,
            Text::new("16.7ms (60 FPS)")
                .with_color(status_text_color)
                .with_layout(LayoutStyle::new().width_px(120.0)),
        );
        self.status_fps_text = Some(status_fps_text);
    }

    /// Synchronizes the hierarchy tree widget with the current scene.
    ///
    /// This method converts the scene's entity hierarchy into TreeNode structures
    /// and updates the Tree widget. It should be called after any scene changes.
    fn sync_hierarchy_tree(&mut self) {
        // Clear the entity mapping
        self.tree_node_to_entity.clear();

        // Get the tree widget handle
        let tree_handle = match self.hierarchy_tree {
            Some(handle) => handle,
            None => return,
        };

        // Build tree nodes from scene
        let nodes = if let Some(scene) = self.state.scene() {
            let mut node_id_counter: u64 = 1;

            // Recursive function to build tree nodes for an entity and its children
            fn build_tree_node(
                scene: &vibe_scene::SceneDocument,
                entity_id: Uuid,
                node_id_counter: &mut u64,
                tree_node_to_entity: &mut HashMap<u64, Uuid>,
            ) -> Option<TreeNode> {
                let entity = scene.get_entity(entity_id)?;

                // Assign a node ID and store the mapping
                let node_id = *node_id_counter;
                *node_id_counter += 1;
                tree_node_to_entity.insert(node_id, entity_id);

                // Build children
                let children: Vec<TreeNode> = scene
                    .children_of(entity_id)
                    .filter_map(|child| {
                        build_tree_node(scene, child.id, node_id_counter, tree_node_to_entity)
                    })
                    .collect();

                // Create the tree node
                let has_children = !children.is_empty();
                let mut node = TreeNode::new(node_id, &entity.name);
                if has_children {
                    node = node.with_children(children).with_expanded(true);
                }

                Some(node)
            }

            // Build nodes for all root entities
            let root_entities: Vec<Uuid> = scene.root_entities().map(|e| e.id).collect();
            root_entities
                .into_iter()
                .filter_map(|id| {
                    build_tree_node(
                        scene,
                        id,
                        &mut node_id_counter,
                        &mut self.tree_node_to_entity,
                    )
                })
                .collect()
        } else {
            Vec::new()
        };

        // Update the tree widget with the new nodes
        if let Some(tree) = self.ui.get_mut::<Tree>(tree_handle) {
            tree.nodes = nodes;
        }

        log::debug!(
            "Synced hierarchy tree: {} entities mapped",
            self.tree_node_to_entity.len()
        );
    }

    /// Synchronizes the inspector panel with the currently selected entity.
    ///
    /// This method updates the PropertyGrid to show the selected entity's properties.
    fn sync_inspector_panel(&mut self) {
        let property_grid_handle = match self.property_grid {
            Some(handle) => handle,
            None => return,
        };

        // Get the first selected entity
        let selected_entity_id = self.state.selection().first().copied();

        // If no entity selected or same entity already displayed, skip
        if selected_entity_id == self.inspected_entity && self.inspected_entity.is_some() {
            return;
        }

        self.inspected_entity = selected_entity_id;

        // Build property sections based on selected entity
        let sections = if let (Some(entity_id), Some(scene)) =
            (selected_entity_id, self.state.scene())
        {
            if let Some(entity) = scene.get_entity(entity_id) {
                let transform = &entity.transform;

                // Build sections
                let mut sections = Vec::new();

                // Entity section - name and enabled
                sections.push(
                    PropertySection::new("Entity")
                        .with_expanded(true)
                        .with_property(Property::new(
                            "Name",
                            PropertyValue::String(entity.name.clone()),
                        ))
                        .with_property(Property::new(
                            "Enabled",
                            PropertyValue::Bool(entity.enabled),
                        )),
                );

                // Transform section - convert rotation quaternion to Euler angles (degrees)
                let euler = transform.rotation.to_euler(glam::EulerRot::XYZ);
                let rotation_degrees = [
                    euler.0.to_degrees(),
                    euler.1.to_degrees(),
                    euler.2.to_degrees(),
                ];

                sections.push(
                    PropertySection::new("Transform")
                        .with_expanded(true)
                        .with_property(Property::new(
                            "Position",
                            PropertyValue::Vec3([
                                transform.position.x,
                                transform.position.y,
                                transform.position.z,
                            ]),
                        ))
                        .with_property(Property::new(
                            "Rotation",
                            PropertyValue::Vec3(rotation_degrees),
                        ))
                        .with_property(Property::new(
                            "Scale",
                            PropertyValue::Vec3([
                                transform.scale.x,
                                transform.scale.y,
                                transform.scale.z,
                            ]),
                        )),
                );

                // Components section - show each component
                if !entity.components.is_empty() {
                    for (comp_name, comp_data) in &entity.components {
                        let mut comp_section = PropertySection::new(comp_name).with_expanded(true);

                        // Extract properties from component data
                        if let Some(obj) = comp_data.as_json().as_object() {
                            for (key, value) in obj {
                                let prop_value = match value {
                                    serde_json::Value::Bool(b) => PropertyValue::Bool(*b),
                                    serde_json::Value::Number(n) => {
                                        PropertyValue::Float(n.as_f64().unwrap_or(0.0) as f32)
                                    }
                                    serde_json::Value::String(s) => {
                                        PropertyValue::String(s.clone())
                                    }
                                    serde_json::Value::Array(arr) if arr.len() == 3 => {
                                        // Likely a Vec3
                                        let x = arr.get(0).and_then(|v| v.as_f64()).unwrap_or(0.0)
                                            as f32;
                                        let y = arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0)
                                            as f32;
                                        let z = arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0)
                                            as f32;
                                        PropertyValue::Vec3([x, y, z])
                                    }
                                    serde_json::Value::Array(arr) if arr.len() == 4 => {
                                        // Likely a Color
                                        let r = arr.get(0).and_then(|v| v.as_f64()).unwrap_or(0.0)
                                            as f32;
                                        let g = arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0)
                                            as f32;
                                        let b = arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0)
                                            as f32;
                                        let a = arr.get(3).and_then(|v| v.as_f64()).unwrap_or(1.0)
                                            as f32;
                                        PropertyValue::Color([r, g, b, a])
                                    }
                                    _ => PropertyValue::String(value.to_string()),
                                };
                                comp_section =
                                    comp_section.with_property(Property::new(key, prop_value));
                            }
                        }

                        sections.push(comp_section);
                    }
                }

                sections
            } else {
                // Entity not found - show placeholder
                vec![PropertySection::new("No Selection")
                    .with_expanded(true)
                    .with_property(
                        Property::new("", PropertyValue::String("Entity not found".to_string()))
                            .with_readonly(true),
                    )]
            }
        } else {
            // No entity selected - show placeholder
            vec![PropertySection::new("No Selection")
                .with_expanded(true)
                .with_property(
                    Property::new(
                        "",
                        PropertyValue::String("Select an entity to inspect".to_string()),
                    )
                    .with_readonly(true),
                )]
        };

        // Update the property grid
        if let Some(grid) = self.ui.get_mut::<PropertyGrid>(property_grid_handle) {
            grid.sections = sections;
        }
    }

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
                if let Some(new_position) =
                    render_state.gizmo_renderer.calculate_translate_delta(&ray, camera_pos)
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
                if let Some(new_rotation) =
                    render_state.gizmo_renderer.calculate_rotate_delta(&ray, camera_pos)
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
                if let Some(new_scale) =
                    render_state.gizmo_renderer.calculate_scale_delta(&ray, camera_pos)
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

    /// Ends gizmo drag operation.
    fn end_gizmo_drag(&mut self) {
        if let Some(render_state) = &mut self.render_state {
            if render_state.gizmo_renderer.is_dragging() {
                render_state.gizmo_renderer.end_drag();
                log::debug!("Ended gizmo drag");
                // Sync inspector to show updated values
                self.sync_inspector_panel();
            }
        }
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

    /// Handles tree selection events and updates the editor state.
    ///
    /// This should be called in the update loop to process tree events.
    fn handle_tree_events(&mut self) {
        let tree_handle = match self.hierarchy_tree {
            Some(handle) => handle,
            None => return,
        };

        // Take events from the tree
        let events = if let Some(tree) = self.ui.get_mut::<Tree>(tree_handle) {
            tree.take_events()
        } else {
            return;
        };

        // Process events
        for event in events {
            match event {
                TreeEvent::Selected(node_id) => {
                    // Look up the entity UUID from the node ID
                    if let Some(&entity_id) = self.tree_node_to_entity.get(&node_id.0) {
                        log::info!("Hierarchy selection changed: entity {:?}", entity_id);
                        self.state.set_selection(vec![entity_id]);
                    }
                }
                TreeEvent::Expanded(node_id) => {
                    log::debug!("Tree node expanded: {:?}", node_id);
                }
                TreeEvent::Collapsed(node_id) => {
                    log::debug!("Tree node collapsed: {:?}", node_id);
                }
            }
        }
    }

    /// Handles property grid events and updates the scene accordingly.
    ///
    /// This should be called in the update loop to process property changes.
    fn handle_property_events(&mut self) {
        let property_grid_handle = match self.property_grid {
            Some(handle) => handle,
            None => return,
        };

        // Take events from the property grid
        let events = if let Some(grid) = self.ui.get_mut::<PropertyGrid>(property_grid_handle) {
            grid.take_events()
        } else {
            return;
        };

        // Get the currently inspected entity
        let entity_id = match self.inspected_entity {
            Some(id) => id,
            None => return,
        };

        // Process events
        for event in events {
            match event {
                PropertyEvent::Changed {
                    section,
                    name,
                    value,
                } => {
                    log::info!("Property changed: {}.{} = {:?}", section, name, value);

                    // Update the scene based on which property changed
                    if section == "Entity" {
                        match name.as_str() {
                            "Name" => {
                                if let PropertyValue::String(new_name) = value {
                                    if let Some(scene) = self.state.scene_mut() {
                                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                                            entity.name = new_name;
                                            self.state.mark_dirty();
                                            // Re-sync hierarchy tree to update names
                                            self.sync_hierarchy_tree();
                                        }
                                    }
                                }
                            }
                            "Enabled" => {
                                if let PropertyValue::Bool(enabled) = value {
                                    if let Some(scene) = self.state.scene_mut() {
                                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                                            entity.enabled = enabled;
                                            self.state.mark_dirty();
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    } else if section == "Transform" {
                        match name.as_str() {
                            "Position" => {
                                if let PropertyValue::Vec3(pos) = value {
                                    if let Some(scene) = self.state.scene_mut() {
                                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                                            entity.transform.position =
                                                glam::Vec3::new(pos[0], pos[1], pos[2]);
                                            self.state.mark_dirty();
                                        }
                                    }
                                }
                            }
                            "Rotation" => {
                                if let PropertyValue::Vec3(rot_degrees) = value {
                                    if let Some(scene) = self.state.scene_mut() {
                                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                                            // Convert Euler angles (degrees) back to quaternion
                                            let rot_radians = [
                                                rot_degrees[0].to_radians(),
                                                rot_degrees[1].to_radians(),
                                                rot_degrees[2].to_radians(),
                                            ];
                                            entity.transform.rotation = glam::Quat::from_euler(
                                                glam::EulerRot::XYZ,
                                                rot_radians[0],
                                                rot_radians[1],
                                                rot_radians[2],
                                            );
                                            self.state.mark_dirty();
                                        }
                                    }
                                }
                            }
                            "Scale" => {
                                if let PropertyValue::Vec3(scale) = value {
                                    if let Some(scene) = self.state.scene_mut() {
                                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                                            entity.transform.scale =
                                                glam::Vec3::new(scale[0], scale[1], scale[2]);
                                            self.state.mark_dirty();
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                PropertyEvent::SectionExpanded(section) => {
                    log::debug!("Section expanded: {}", section);
                }
                PropertyEvent::SectionCollapsed(section) => {
                    log::debug!("Section collapsed: {}", section);
                }
                PropertyEvent::Selected { section, name } => {
                    log::debug!("Property selected: {}.{}", section, name);
                }
            }
        }
    }

    /// Handles tool button clicks from the toolbar.
    fn handle_tool_button_events(&mut self) {
        // Check Select button
        if let Some(handle) = self.select_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.set_gizmo_mode(GizmoMode::Select);
                }
            }
        }

        // Check Move button
        if let Some(handle) = self.move_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.set_gizmo_mode(GizmoMode::Translate);
                }
            }
        }

        // Check Rotate button
        if let Some(handle) = self.rotate_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.set_gizmo_mode(GizmoMode::Rotate);
                }
            }
        }

        // Check Scale button
        if let Some(handle) = self.scale_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.set_gizmo_mode(GizmoMode::Scale);
                }
            }
        }
    }

    /// Handles console panel events.
    fn handle_console_events(&mut self) {
        let console_handle = match self.console_panel {
            Some(handle) => handle,
            None => return,
        };

        // Take events from the console panel
        let events = if let Some(console) = self.ui.get_mut::<ConsolePanel>(console_handle) {
            console.take_events()
        } else {
            return;
        };

        // Process events
        for event in events {
            match event {
                ConsolePanelEvent::Clear => {
                    log::info!("Console cleared");
                }
                ConsolePanelEvent::FilterChanged(filter) => {
                    log::debug!("Console filter changed: {:?}", filter);
                }
                ConsolePanelEvent::MessageClicked(index) => {
                    log::debug!("Console message clicked: {}", index);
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
                        Color::from_hex("#858585").unwrap(), // Gray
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

    /// Handles camera input from mouse movement.
    fn handle_camera_input(&mut self, delta: Vec2) {
        // Sensitivity values
        const ORBIT_SENSITIVITY: f32 = 0.01;
        const PAN_SENSITIVITY: f32 = 0.05;

        if let Some(viewport) = &mut self.viewport {
            if self.right_mouse_held {
                // Orbit: right mouse drag
                viewport
                    .camera_mut()
                    .orbit(delta.x, -delta.y, ORBIT_SENSITIVITY);
            } else if self.middle_mouse_held {
                // Pan: middle mouse drag
                viewport
                    .camera_mut()
                    .pan(-delta.x, delta.y, PAN_SENSITIVITY);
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
            self.smoothed_frame_time_ms =
                self.smoothed_frame_time_ms * 0.9 + frame_time_ms * 0.1;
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
                let entity_count = self
                    .state
                    .scene()
                    .map(|s| s.entities.len())
                    .unwrap_or(0);
                text.set_text(&format!("Entities: {}", entity_count));
            }
        }

        // Update camera position
        if let Some(handle) = self.status_camera_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                if let Some(viewport) = &self.viewport {
                    let pos = viewport.camera().position();
                    text.set_text(&format!(
                        "Cam: ({:.1}, {:.1}, {:.1})",
                        pos.x, pos.y, pos.z
                    ));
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

    /// Loads the test scene from assets/scenes/test_scene.json.
    fn load_test_scene(&mut self) {
        let path = "assets/scenes/test_scene.json";
        match self.state.open_scene(path) {
            Ok(()) => {
                let msg = format!("Loaded test scene from {}", path);
                log::info!("{}", msg);
                self.log_to_console(LogLevel::Info, &msg);
                // Sync hierarchy tree with new scene
                self.sync_hierarchy_tree();
            }
            Err(e) => {
                let msg = format!("Failed to load test scene: {}", e);
                log::error!("{}", msg);
                self.log_to_console(LogLevel::Error, &msg);
            }
        }
    }

    /// Creates a new empty scene.
    fn new_scene(&mut self) {
        self.state.new_scene();
        log::info!("Created new scene");
        self.log_to_console(LogLevel::Info, "Created new scene");
        // Sync hierarchy tree with new scene
        self.sync_hierarchy_tree();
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
            let (depth_texture, depth_view) =
                Self::create_depth_texture(&render_state.device, new_size.width, new_size.height);
            render_state.depth_texture = depth_texture;
            render_state.depth_view = depth_view;

            // Resize viewport
            if let Some(viewport) = &mut self.viewport {
                viewport.resize(&render_state.device, new_size.width, new_size.height);
            }
        }
    }

    /// Renders a frame.
    fn render(&mut self) {
        // Handle tree selection events before rendering
        self.handle_tree_events();

        // Handle property grid events
        self.handle_property_events();

        // Handle tool button events
        self.handle_tool_button_events();

        // Handle console panel events
        self.handle_console_events();

        // Handle play mode button events
        self.handle_play_mode_buttons();

        // Sync inspector panel with selection
        self.sync_inspector_panel();

        // Update status bar with current info (selection, entity count, camera, FPS)
        self.update_status_bar();

        // Get screen size first (physical pixels)
        let (physical_width, physical_height) = if let Some(rs) = &self.render_state {
            (rs.config.width, rs.config.height)
        } else {
            return;
        };

        // Convert to logical pixels for UI layout (account for HiDPI scaling)
        let logical_width = physical_width as f32 / self.scale_factor as f32;
        let logical_height = physical_height as f32 / self.scale_factor as f32;

        // Layout UI using logical pixels
        let size = vibe_ui::widget::Size::new(logical_width, logical_height);
        self.ui.layout(size);

        // Find viewport bounds for 3D rendering (before borrowing render_state)
        let viewport_bounds = self.find_viewport_bounds();

        // Draw UI to draw list
        self.ui.draw();

        // Get viewport camera matrices (before borrowing render_state)
        let view_proj = if let Some(viewport) = &self.viewport {
            let aspect = if let Some(bounds) = &viewport_bounds {
                bounds.width / bounds.height.max(1.0)
            } else {
                viewport.aspect_ratio()
            };
            viewport.camera().view_projection_matrix(aspect)
        } else {
            glam::Mat4::IDENTITY
        };

        // Get scene and selection for entity rendering (clone scene to avoid borrow issues)
        let scene_clone = self.state.scene().cloned();
        let selection = self.state.selection().to_vec();

        let render_state = match &mut self.render_state {
            Some(rs) => rs,
            None => return,
        };

        // Get surface texture
        let output = match render_state.surface.get_current_texture() {
            Ok(t) => t,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                // Reconfigure surface
                render_state
                    .surface
                    .configure(&render_state.device, &render_state.config);
                return;
            }
            Err(e) => {
                log::error!("Surface error: {:?}", e);
                return;
            }
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Update UI pipeline screen size (logical pixels for coords, physical for scissor)
        render_state
            .ui_pipeline
            .set_screen_size(logical_width, logical_height);
        render_state
            .ui_pipeline
            .set_physical_size(physical_width, physical_height);
        render_state.ui_pipeline.prepare(
            &render_state.device,
            &render_state.queue,
            self.ui.draw_list(),
        );

        // Update text renderer screen size (physical pixels), scale factor, and prepare
        render_state
            .text_renderer
            .set_screen_size(physical_width, physical_height);
        render_state
            .text_renderer
            .set_scale_factor(self.scale_factor as f32);
        render_state.text_renderer.prepare(
            &render_state.device,
            &render_state.queue,
            self.ui.draw_list(),
        );

        // Update grid camera uniform
        render_state
            .grid_renderer
            .update_camera(&render_state.queue, view_proj);

        // Update entity renderer camera uniform
        render_state
            .entity_renderer
            .update_camera(&render_state.queue, view_proj);

        // Prepare entity data for rendering (must be done BEFORE the render pass)
        if let Some(ref scene) = scene_clone {
            render_state
                .entity_renderer
                .prepare(&render_state.queue, scene, &selection);
        }

        // Prepare gizmo for rendering
        let camera_distance = if let Some(viewport) = &self.viewport {
            viewport.camera().distance
        } else {
            10.0
        };

        // Set gizmo mode and visibility based on selection
        render_state.gizmo_renderer.set_mode(self.gizmo_mode);

        if !selection.is_empty() && self.gizmo_mode != GizmoMode::Select {
            // Get first selected entity's position
            if let Some(ref scene) = scene_clone {
                if let Some(entity) = scene.get_entity(selection[0]) {
                    let position = entity.transform.position;
                    let rotation = entity.transform.rotation;
                    render_state.gizmo_renderer.set_transform(position, rotation);
                    render_state.gizmo_renderer.set_visible(true);
                } else {
                    render_state.gizmo_renderer.set_visible(false);
                }
            } else {
                render_state.gizmo_renderer.set_visible(false);
            }
        } else {
            render_state.gizmo_renderer.set_visible(false);
        }

        // Prepare gizmo geometry (must be done BEFORE the render pass)
        render_state
            .gizmo_renderer
            .prepare(&render_state.queue, view_proj, camera_distance);

        // Create encoder
        let mut encoder =
            render_state
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Editor Render Encoder"),
                });

        // Clear pass - always clear the entire screen first
        {
            let _clear_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Clear Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.118, // #1e1e1e - editor background
                            g: 0.118,
                            b: 0.118,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &render_state.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // Pass dropped - nothing to draw in clear pass
        }

        // 3D Viewport render pass (render grid and entities in viewport area)
        if let Some(bounds) = &viewport_bounds {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Viewport 3D Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load, // Load the cleared background
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &render_state.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load, // Load cleared depth
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Set viewport and scissor for the viewport panel area
            // Convert from logical pixels to physical pixels for rendering
            let scale = self.scale_factor as f32;
            render_pass.set_viewport(
                bounds.x * scale,
                bounds.y * scale,
                bounds.width * scale,
                bounds.height * scale,
                0.0,
                1.0,
            );
            render_pass.set_scissor_rect(
                (bounds.x * scale) as u32,
                (bounds.y * scale) as u32,
                (bounds.width * scale) as u32,
                (bounds.height * scale) as u32,
            );

            // Render grid
            render_state.grid_renderer.render(&mut render_pass);

            // Render scene entities (data was prepared before the render pass)
            render_state.entity_renderer.render(&mut render_pass);

            // Render gizmo (on top of entities)
            render_state.gizmo_renderer.render(&mut render_pass);
        }

        // UI Render pass
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Editor UI Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Load (don't clear) to preserve the 3D viewport content
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Render UI shapes
            render_state.ui_pipeline.render(&mut render_pass);

            // Render text
            render_state
                .text_renderer
                .render(&mut render_pass)
                .expect("Failed to render text");
        }

        // Trim text atlas to free unused glyphs
        render_state.text_renderer.trim();

        render_state.queue.submit(std::iter::once(encoder.finish()));
        output.present();
    }
}

impl ApplicationHandler for EditorApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        // Create window with logical size (same on all DPI scales)
        let window_attrs = Window::default_attributes()
            .with_title("Vibe Editor")
            .with_inner_size(LogicalSize::new(1280.0, 720.0));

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
                log::info!("Close requested");
                event_loop.exit();
            }

            WindowEvent::Resized(size) => {
                self.resize(size);
            }

            WindowEvent::ScaleFactorChanged {
                scale_factor,
                ..
            } => {
                log::info!("Scale factor changed: {} -> {}", self.scale_factor, scale_factor);
                self.scale_factor = scale_factor;

                // Get new physical size from the window
                if let Some(window) = &self.window {
                    let new_size = window.inner_size();
                    self.resize(new_size);
                }
            }

            WindowEvent::RedrawRequested => {
                self.render();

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
                    // Handle camera controls if a camera button is held
                    if self.right_mouse_held || self.middle_mouse_held {
                        self.handle_camera_input(delta);
                    } else {
                        // Update gizmo hover state
                        self.handle_gizmo_hover(new_position);
                    }
                }

                let event = UiEvent::MouseMove {
                    position: self.mouse_position,
                };
                self.ui.handle_event(&event);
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

                // Track right and middle mouse button state for camera controls
                match button {
                    WinitMouseButton::Right => {
                        self.right_mouse_held = state == ElementState::Pressed;
                        // Reset last mouse position when starting camera control
                        // to avoid jump on first movement
                        if self.right_mouse_held {
                            self.last_mouse_position = self.mouse_position;
                        }
                    }
                    WinitMouseButton::Middle => {
                        self.middle_mouse_held = state == ElementState::Pressed;
                        if self.middle_mouse_held {
                            self.last_mouse_position = self.mouse_position;
                        }
                    }
                    _ => {}
                }

                let event = UiEvent::MouseButton {
                    button: ui_button,
                    state: ui_state,
                    position: self.mouse_position,
                };
                self.ui.handle_event(&event);

                // Handle gizmo and viewport interactions on left click
                if button == WinitMouseButton::Left {
                    if state == ElementState::Pressed {
                        // Try to start gizmo drag first
                        if self.mouse_in_viewport && !self.try_start_gizmo_drag(self.mouse_position)
                        {
                            // If gizmo drag didn't start, do entity picking
                            self.handle_viewport_pick(self.mouse_position);
                        }
                    } else {
                        // End gizmo drag on release
                        self.end_gizmo_drag();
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

            WindowEvent::KeyboardInput { event, .. } => {
                let key = match event.physical_key {
                    PhysicalKey::Code(code) => convert_key_code(code),
                    _ => vibe_ui::event::KeyCode::Unknown,
                };

                let modifiers = vibe_ui::event::Modifiers::default(); // TODO: Track modifiers

                // Handle keyboard shortcuts
                if event.state == ElementState::Pressed {
                    use winit::keyboard::KeyCode as WK;
                    if let PhysicalKey::Code(code) = event.physical_key {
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
                            WK::KeyT => {
                                // Load test scene
                                self.load_test_scene();
                            }
                            WK::KeyN => {
                                // Create new scene
                                self.new_scene();
                            }
                            WK::Backquote => {
                                // Toggle console visibility
                                self.toggle_console();
                            }
                            _ => {}
                        }
                    }
                }

                let ui_event = if event.state == ElementState::Pressed {
                    UiEvent::KeyDown { key, modifiers }
                } else {
                    UiEvent::KeyUp { key, modifiers }
                };
                self.ui.handle_event(&ui_event);
            }

            _ => {}
        }
    }
}

/// Converts winit key codes to vibe-ui key codes.
fn convert_key_code(code: winit::keyboard::KeyCode) -> vibe_ui::event::KeyCode {
    use vibe_ui::event::KeyCode;
    use winit::keyboard::KeyCode as WK;

    match code {
        WK::KeyA => KeyCode::A,
        WK::KeyB => KeyCode::B,
        WK::KeyC => KeyCode::C,
        WK::KeyD => KeyCode::D,
        WK::KeyE => KeyCode::E,
        WK::KeyF => KeyCode::F,
        WK::KeyG => KeyCode::G,
        WK::KeyH => KeyCode::H,
        WK::KeyI => KeyCode::I,
        WK::KeyJ => KeyCode::J,
        WK::KeyK => KeyCode::K,
        WK::KeyL => KeyCode::L,
        WK::KeyM => KeyCode::M,
        WK::KeyN => KeyCode::N,
        WK::KeyO => KeyCode::O,
        WK::KeyP => KeyCode::P,
        WK::KeyQ => KeyCode::Q,
        WK::KeyR => KeyCode::R,
        WK::KeyS => KeyCode::S,
        WK::KeyT => KeyCode::T,
        WK::KeyU => KeyCode::U,
        WK::KeyV => KeyCode::V,
        WK::KeyW => KeyCode::W,
        WK::KeyX => KeyCode::X,
        WK::KeyY => KeyCode::Y,
        WK::KeyZ => KeyCode::Z,
        WK::Digit0 => KeyCode::Key0,
        WK::Digit1 => KeyCode::Key1,
        WK::Digit2 => KeyCode::Key2,
        WK::Digit3 => KeyCode::Key3,
        WK::Digit4 => KeyCode::Key4,
        WK::Digit5 => KeyCode::Key5,
        WK::Digit6 => KeyCode::Key6,
        WK::Digit7 => KeyCode::Key7,
        WK::Digit8 => KeyCode::Key8,
        WK::Digit9 => KeyCode::Key9,
        WK::ArrowUp => KeyCode::Up,
        WK::ArrowDown => KeyCode::Down,
        WK::ArrowLeft => KeyCode::Left,
        WK::ArrowRight => KeyCode::Right,
        WK::Escape => KeyCode::Escape,
        WK::Enter => KeyCode::Enter,
        WK::Tab => KeyCode::Tab,
        WK::Space => KeyCode::Space,
        WK::Backspace => KeyCode::Backspace,
        WK::Delete => KeyCode::Delete,
        _ => KeyCode::Unknown,
    }
}
