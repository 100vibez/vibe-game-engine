//! Editor application and main loop.

use std::collections::HashMap;
use std::sync::Arc;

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

use vibe_ui::prelude::*;
use vibe_ui::event::{ButtonState, MouseButton};
use vibe_ui::render::{UiPipeline, TextRenderer};

use crate::entity_renderer::EntityRenderer;
use crate::grid::GridRenderer;
use crate::picking;
use crate::state::EditorState;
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
        let adapter = pollster::block_on(self.instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("Failed to find GPU adapter");

        log::info!("Using GPU: {}", adapter.get_info().name);

        // Create device and queue
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("Editor Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
                trace: Default::default(),
                experimental_features: Default::default(),
            },
        ))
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
        let alpha_mode = if surface_caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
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

        // Create depth texture for 3D rendering
        let (depth_texture, depth_view) = Self::create_depth_texture(&device, size.width, size.height);

        self.render_state = Some(RenderState {
            surface,
            device,
            queue,
            config,
            ui_pipeline,
            text_renderer,
            grid_renderer,
            entity_renderer,
            depth_texture,
            depth_view,
        });
        self.viewport = Some(viewport);

        // Build initial UI
        self.build_ui();
    }

    /// Creates a depth texture for 3D rendering.
    fn create_depth_texture(device: &wgpu::Device, width: u32, height: u32) -> (wgpu::Texture, wgpu::TextureView) {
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
    fn find_widget_by_name_recursive(&self, handle: vibe_ui::handle::WidgetHandle, name: &str) -> Option<vibe_ui::widget::Rect> {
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
            Container::new()
                .with_name("Root")
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .width(Dimension::Percent(1.0))
                        .height(Dimension::Percent(1.0))
                )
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
                        .items_center()
                )
        );

        // Toolbar buttons - compact
        self.ui.add_child(
            toolbar,
            Button::new("New")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(22.0))
        );

        self.ui.add_child(
            toolbar,
            Button::new("Open")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(22.0))
        );

        self.ui.add_child(
            toolbar,
            Button::new("Save")
                .with_layout(LayoutStyle::new().width_px(50.0).height_px(22.0))
        );

        // Separator
        self.ui.add_child(
            toolbar,
            Text::new("|")
                .with_color(border_color)
        );

        // Scene name indicator
        self.ui.add_child(
            toolbar,
            Text::new("Scene: (none)")
                .with_color(Color::from_hex("#858585").unwrap())
        );

        // Main content area
        let content = self.ui.add_child(
            root,
            Container::new()
                .with_name("Content")
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0))
                )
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
                        .height(Dimension::Percent(1.0))
                )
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
                        .items_center()
                )
        );

        self.ui.add_child(
            _hierarchy_header,
            Text::new("Hierarchy")
        );

        // Hierarchy content area
        let hierarchy_content = self.ui.add_child(
            hierarchy,
            Container::new()
                .with_name("HierarchyContent")
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0))
                        .padding_px(4.0)
                )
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
                        .width(Dimension::Percent(1.0))
                )
                .with_row_height(20.0)
                .with_indent(14.0)
        );
        self.hierarchy_tree = Some(tree);

        // Sync tree with scene (if any)
        self.sync_hierarchy_tree();

        // Center - Viewport (transparent container, 3D content is rendered behind)
        let _viewport_panel = self.ui.add_child(
            content,
            Container::new()
                .with_name("Viewport")
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .height(Dimension::Percent(1.0))
                )
        );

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
                        .height(Dimension::Percent(1.0))
                )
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
                        .items_center()
                )
        );

        self.ui.add_child(
            _inspector_header,
            Text::new("Inspector")
        );

        // Inspector content area
        let inspector_content = self.ui.add_child(
            inspector,
            Container::new()
                .with_name("InspectorContent")
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .column()
                        .flex_grow(1.0)
                        .width(Dimension::Percent(1.0))
                        .padding_px(4.0)
                )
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
                        .min_height(Dimension::Length(100.0)) // Ensure minimum visibility
                )
                .with_row_height(22.0)
                .with_header_height(26.0)
                .with_label_ratio(0.35)
                .with_section(
                    PropertySection::new("No Selection")
                        .with_expanded(true)
                        .with_property(
                            Property::new("", PropertyValue::String("Select an entity to inspect".to_string()))
                                .with_readonly(true)
                        )
                )
        );
        self.property_grid = Some(property_grid);

        // Bottom panel - Status bar (thinner, professional)
        let status = self.ui.add_child(
            root,
            Panel::new()
                .with_name("StatusBar")
                .with_background(toolbar_bg)
                .with_border(border_color)
                .with_corner_radius(0.0)
                .with_layout(
                    LayoutStyle::new()
                        .flex()
                        .row()
                        .width(Dimension::Percent(1.0))
                        .height_px(22.0)
                        .padding_horizontal_px(8.0)
                        .items_center()
                )
        );

        // Status bar text
        self.ui.add_child(
            status,
            Text::new("Ready | Press T to load test scene, N for new scene")
                .with_color(Color::from_hex("#858585").unwrap())
        );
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
        let sections = if let (Some(entity_id), Some(scene)) = (selected_entity_id, self.state.scene()) {
            if let Some(entity) = scene.get_entity(entity_id) {
                let transform = &entity.transform;

                // Build sections
                let mut sections = Vec::new();

                // Entity section - name and enabled
                sections.push(
                    PropertySection::new("Entity")
                        .with_expanded(true)
                        .with_property(Property::new("Name", PropertyValue::String(entity.name.clone())))
                        .with_property(Property::new("Enabled", PropertyValue::Bool(entity.enabled)))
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
                        ))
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
                                    serde_json::Value::String(s) => PropertyValue::String(s.clone()),
                                    serde_json::Value::Array(arr) if arr.len() == 3 => {
                                        // Likely a Vec3
                                        let x = arr.get(0).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                        let y = arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                        let z = arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                        PropertyValue::Vec3([x, y, z])
                                    }
                                    serde_json::Value::Array(arr) if arr.len() == 4 => {
                                        // Likely a Color
                                        let r = arr.get(0).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                        let g = arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                        let b = arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                        let a = arr.get(3).and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                                        PropertyValue::Color([r, g, b, a])
                                    }
                                    _ => PropertyValue::String(value.to_string()),
                                };
                                comp_section = comp_section.with_property(Property::new(key, prop_value));
                            }
                        }

                        sections.push(comp_section);
                    }
                }

                sections
            } else {
                // Entity not found - show placeholder
                vec![
                    PropertySection::new("No Selection")
                        .with_expanded(true)
                        .with_property(
                            Property::new("", PropertyValue::String("Entity not found".to_string()))
                                .with_readonly(true)
                        )
                ]
            }
        } else {
            // No entity selected - show placeholder
            vec![
                PropertySection::new("No Selection")
                    .with_expanded(true)
                    .with_property(
                        Property::new("", PropertyValue::String("Select an entity to inspect".to_string()))
                            .with_readonly(true)
                    )
            ]
        };

        // Update the property grid
        if let Some(grid) = self.ui.get_mut::<PropertyGrid>(property_grid_handle) {
            grid.sections = sections;
        }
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
                PropertyEvent::Changed { section, name, value } => {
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
                                            entity.transform.position = glam::Vec3::new(pos[0], pos[1], pos[2]);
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
                                            entity.transform.scale = glam::Vec3::new(scale[0], scale[1], scale[2]);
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
                viewport.camera_mut().orbit(delta.x, -delta.y, ORBIT_SENSITIVITY);
            } else if self.middle_mouse_held {
                // Pan: middle mouse drag
                viewport.camera_mut().pan(-delta.x, delta.y, PAN_SENSITIVITY);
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

    /// Loads the test scene from assets/scenes/test_scene.json.
    fn load_test_scene(&mut self) {
        let path = "assets/scenes/test_scene.json";
        match self.state.open_scene(path) {
            Ok(()) => {
                log::info!("Loaded test scene from {}", path);
                // Sync hierarchy tree with new scene
                self.sync_hierarchy_tree();
            }
            Err(e) => {
                log::error!("Failed to load test scene: {}", e);
            }
        }
    }

    /// Creates a new empty scene.
    fn new_scene(&mut self) {
        self.state.new_scene();
        log::info!("Created new scene");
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
            render_state.surface.configure(&render_state.device, &render_state.config);

            // Recreate depth texture
            let (depth_texture, depth_view) = Self::create_depth_texture(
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

    /// Renders a frame.
    fn render(&mut self) {
        // Handle tree selection events before rendering
        self.handle_tree_events();

        // Handle property grid events
        self.handle_property_events();

        // Sync inspector panel with selection
        self.sync_inspector_panel();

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
                render_state.surface.configure(&render_state.device, &render_state.config);
                return;
            }
            Err(e) => {
                log::error!("Surface error: {:?}", e);
                return;
            }
        };

        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Update UI pipeline screen size (logical pixels for coords, physical for scissor)
        render_state.ui_pipeline.set_screen_size(logical_width, logical_height);
        render_state.ui_pipeline.set_physical_size(physical_width, physical_height);
        render_state.ui_pipeline.prepare(
            &render_state.device,
            &render_state.queue,
            self.ui.draw_list(),
        );

        // Update text renderer screen size (physical pixels), scale factor, and prepare
        render_state.text_renderer.set_screen_size(physical_width, physical_height);
        render_state.text_renderer.set_scale_factor(self.scale_factor as f32);
        render_state.text_renderer.prepare(
            &render_state.device,
            &render_state.queue,
            self.ui.draw_list(),
        );

        // Update grid camera uniform
        render_state.grid_renderer.update_camera(&render_state.queue, view_proj);

        // Update entity renderer camera uniform
        render_state.entity_renderer.update_camera(&render_state.queue, view_proj);

        // Prepare entity data for rendering (must be done BEFORE the render pass)
        if let Some(ref scene) = scene_clone {
            render_state.entity_renderer.prepare(&render_state.queue, scene, &selection);
        }

        // Create encoder
        let mut encoder = render_state.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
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
            render_state.text_renderer.render(&mut render_pass)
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

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window_id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                log::info!("Close requested");
                event_loop.exit();
            }

            WindowEvent::Resized(size) => {
                self.resize(size);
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
                let new_position = Vec2::new(
                    position.x as f32 / scale,
                    position.y as f32 / scale,
                );
                let delta = new_position - self.last_mouse_position;
                self.last_mouse_position = new_position;
                self.mouse_position = new_position;

                // Update whether mouse is in viewport
                self.mouse_in_viewport = self.is_point_in_viewport(new_position);

                // Handle camera controls if mouse is in viewport and a camera button is held
                if self.mouse_in_viewport && (self.right_mouse_held || self.middle_mouse_held) {
                    self.handle_camera_input(delta);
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

                // Handle viewport picking on left click press
                if button == WinitMouseButton::Left && state == ElementState::Pressed {
                    self.handle_viewport_pick(self.mouse_position);
                }
            }

            WindowEvent::MouseWheel { delta, .. } => {
                let scroll_delta = match delta {
                    winit::event::MouseScrollDelta::LineDelta(x, y) => Vec2::new(x * 20.0, y * 20.0),
                    winit::event::MouseScrollDelta::PixelDelta(p) => Vec2::new(p.x as f32, p.y as f32),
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
                            WK::KeyF if self.mouse_in_viewport => {
                                // Focus on selected entity or origin
                                self.focus_camera_on_selection();
                            }
                            WK::KeyR if self.mouse_in_viewport => {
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
