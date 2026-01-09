//! Panel state synchronization.
//!
//! This module handles synchronizing state between the editor and UI panels:
//! - Hierarchy tree ↔ scene entities
//! - Inspector ↔ selected entity properties
//! - Event handling for panel widgets

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use uuid::Uuid;
use vibe_ui::prelude::*;
use vibe_ui::theme::Color;
use vibe_ui::widget::Rect;
use vibe_ui::widgets::{PropertyEvent, TreeEvent};

use crate::commands::{AddAssetToSceneCommand, DroppedAssetKind};
use crate::gizmo::GizmoMode;
use crate::panels::{AssetBrowser, AssetBrowserEvent, AssetType, ConsolePanel, ConsolePanelEvent};
use crate::picking;

use super::project_ops::ProjectState;
use super::EditorApp;

impl EditorApp {
    /// Synchronizes the hierarchy tree widget with the current scene.
    ///
    /// This method converts the scene's entity hierarchy into TreeNode structures
    /// and updates the Tree widget. It should be called after any scene changes.
    pub(crate) fn sync_hierarchy_tree(&mut self) {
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
    /// When multiple entities are selected, it shows a summary message instead.
    pub(crate) fn sync_inspector_panel(&mut self) {
        let property_grid_handle = match self.property_grid {
            Some(handle) => handle,
            None => return,
        };

        let selection = self.state.selection();
        let selection_count = selection.len();

        // Get the first selected entity (for single selection display)
        let selected_entity_id = selection.first().copied();

        // If no entity selected or same entity already displayed (and single selection), skip
        if selection_count == 1
            && selected_entity_id == self.inspected_entity
            && self.inspected_entity.is_some()
        {
            return;
        }

        self.inspected_entity = selected_entity_id;

        // Build property sections based on selection
        let sections = if selection_count > 1 {
            // Multiple entities selected - show summary
            vec![PropertySection::new("Multiple Selection")
                .with_expanded(true)
                .with_property(
                    Property::new(
                        "Count",
                        PropertyValue::String(format!("{} entities selected", selection_count)),
                    )
                    .with_readonly(true),
                )
                .with_property(
                    Property::new(
                        "",
                        PropertyValue::String("Press Delete to remove all".to_string()),
                    )
                    .with_readonly(true),
                )]
        } else if let (Some(entity_id), Some(scene)) = (selected_entity_id, self.state.scene()) {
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
                                        let x = arr.first().and_then(|v| v.as_f64()).unwrap_or(0.0)
                                            as f32;
                                        let y = arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0)
                                            as f32;
                                        let z = arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0)
                                            as f32;
                                        PropertyValue::Vec3([x, y, z])
                                    }
                                    serde_json::Value::Array(arr) if arr.len() == 4 => {
                                        // Likely a Color
                                        let r = arr.first().and_then(|v| v.as_f64()).unwrap_or(0.0)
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

    /// Handles tree selection events and updates the editor state.
    ///
    /// This should be called in the update loop to process tree events.
    pub(crate) fn handle_tree_events(&mut self) {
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
                    // Single selection (backwards compatibility)
                    if let Some(&entity_id) = self.tree_node_to_entity.get(&node_id.0) {
                        log::info!("Hierarchy selection changed: entity {:?}", entity_id);
                        self.state.set_selection(vec![entity_id]);
                    }
                }
                TreeEvent::SelectionChanged(node_ids) => {
                    // Multi-selection
                    let entity_ids: Vec<Uuid> = node_ids
                        .iter()
                        .filter_map(|node_id| self.tree_node_to_entity.get(&node_id.0).copied())
                        .collect();
                    if !entity_ids.is_empty() {
                        log::info!(
                            "Hierarchy multi-selection changed: {} entities",
                            entity_ids.len()
                        );
                        self.state.set_selection(entity_ids);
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
    pub(crate) fn handle_property_events(&mut self) {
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
                                    // Get old name first for undo support
                                    let old_name = self
                                        .state
                                        .scene()
                                        .and_then(|s| s.get_entity(entity_id))
                                        .map(|e| e.name.clone());

                                    if let Some(old_name) = old_name {
                                        // Use command-based rename for undo support
                                        self.rename_entity(entity_id, old_name, new_name);
                                    }
                                }
                            }
                            "Enabled" => {
                                if let PropertyValue::Bool(enabled) = value {
                                    if let Some(scene) = self.state.scene_mut() {
                                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                                            entity.enabled = enabled;
                                            self.state.mark_dirty();
                                            self.update_window_title();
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
                                            self.update_window_title();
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
                                            self.update_window_title();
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
                                            self.update_window_title();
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
    pub(crate) fn handle_tool_button_events(&mut self) {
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
    pub(crate) fn handle_console_events(&mut self) {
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

    /// Handles asset browser events.
    ///
    /// This should be called in the update loop to process asset browser interactions.
    pub(crate) fn handle_asset_browser_events(&mut self) {
        let asset_browser_handle = match self.asset_browser {
            Some(handle) => handle,
            None => return,
        };

        // Take events from the asset browser
        let events = if let Some(browser) = self.ui.get_mut::<AssetBrowser>(asset_browser_handle) {
            browser.take_events()
        } else {
            return;
        };

        // Process events
        for event in events {
            match event {
                AssetBrowserEvent::Selected(path, asset_type) => {
                    log::info!("Asset selected: {:?} ({:?})", path, asset_type);
                }
                AssetBrowserEvent::Opened(path, asset_type) => {
                    log::info!("Asset opened: {:?} ({:?})", path, asset_type);
                    // Handle double-click based on asset type
                    match asset_type {
                        AssetType::VibeScene => {
                            let path_str = path.to_string_lossy().to_string();
                            log::info!("Loading scene from double-click: {}", path_str);
                            if let Err(e) = self.state.open_scene(&path_str) {
                                log::error!("Failed to load scene: {}", e);
                            } else {
                                log::info!("Scene loaded: {}", path_str);
                                self.sync_hierarchy_tree();
                                self.sync_inspector_panel();
                            }
                        }
                        _ => {
                            log::debug!(
                                "Double-click not handled for asset type: {:?}",
                                asset_type
                            );
                        }
                    }
                }
                AssetBrowserEvent::FolderExpanded(path) => {
                    log::debug!("Folder expanded: {:?}", path);
                }
                AssetBrowserEvent::FolderCollapsed(path) => {
                    log::debug!("Folder collapsed: {:?}", path);
                }
                AssetBrowserEvent::SearchChanged(query) => {
                    log::debug!("Asset search: {}", query);
                }
                AssetBrowserEvent::FilterChanged(filter) => {
                    log::debug!("Asset filter changed: {:?}", filter);
                }
                AssetBrowserEvent::DragStart { path, asset_type } => {
                    log::debug!("Asset drag started: {:?} ({:?})", path, asset_type);
                }
                AssetBrowserEvent::DragMove {
                    path,
                    asset_type,
                    position,
                } => {
                    // Could show drop zone feedback here
                    log::trace!(
                        "Asset drag move: {:?} ({:?}) at {:?}",
                        path,
                        asset_type,
                        position
                    );
                }
                AssetBrowserEvent::DragEnd {
                    path,
                    asset_type,
                    position,
                } => {
                    log::info!(
                        "Asset drag ended: {:?} ({:?}) at {:?}",
                        path,
                        asset_type,
                        position
                    );
                    // Check if dropped on viewport and create entity
                    self.handle_asset_drop_on_viewport(path, asset_type, position);
                }
                AssetBrowserEvent::DragCancelled => {
                    log::debug!("Asset drag cancelled");
                }
            }
        }
    }

    /// Polls the thumbnail cache for background thumbnail loading.
    ///
    /// This should be called each frame to process completed thumbnail generations
    /// and transfer ready thumbnails to the asset browser widget.
    pub(crate) fn poll_thumbnail_cache(&mut self) {
        let asset_browser_handle = match self.asset_browser {
            Some(handle) => handle,
            None => return,
        };

        // First, request thumbnails for any images that need them
        let paths_needing_thumbnails =
            if let Some(browser) = self.ui.get::<AssetBrowser>(asset_browser_handle) {
                browser.get_image_paths_needing_thumbnails()
            } else {
                Vec::new()
            };

        for path in paths_needing_thumbnails {
            self.thumbnail_cache.request_thumbnail(&path);
        }

        // Poll for ready thumbnails and collect them
        let ready_thumbnails = self.thumbnail_cache.poll();

        // Transfer ready thumbnails to the asset browser widget
        if !ready_thumbnails.is_empty() {
            if let Some(browser) = self.ui.get_mut::<AssetBrowser>(asset_browser_handle) {
                for (path, entry) in ready_thumbnails {
                    if entry.status == crate::thumbnails::ThumbnailStatus::Ready {
                        browser.set_thumbnail(path, entry.width, entry.height, entry.texture_data);
                    }
                }
            }
        }
    }

    /// Handles an asset being dropped on the viewport.
    ///
    /// Behavior by asset type:
    /// - Scene files: Loads the scene (replaces current scene)
    /// - GLTF/GLB: Creates entity with Mesh component (placeholder until mesh loading)
    /// - PNG/JPG: Not supported for 3D viewport drops
    fn handle_asset_drop_on_viewport(
        &mut self,
        path: PathBuf,
        asset_type: AssetType,
        screen_position: glam::Vec2,
    ) {
        // Check if a project is loaded
        if self.current_project.is_none() {
            log::warn!("Cannot drop asset: no project loaded");
            return;
        }

        // Check if drop position is within the viewport
        if !self.is_point_in_viewport(screen_position) {
            log::debug!("Asset dropped outside viewport, ignoring");
            return;
        }

        match asset_type {
            // Scene files: Load the scene
            AssetType::VibeScene => {
                let path_str = path.to_string_lossy().to_string();
                log::info!("Loading scene from drop: {}", path_str);
                if let Err(e) = self.state.open_scene(&path_str) {
                    log::error!("Failed to load scene: {}", e);
                } else {
                    log::info!("Scene loaded: {}", path_str);
                    self.sync_hierarchy_tree();
                    self.sync_inspector_panel();
                }
            }

            // 3D meshes: Create entity (placeholder for now)
            AssetType::Gltf | AssetType::Glb => {
                // Check if we have an active scene
                if self.state.scene().is_none() {
                    log::warn!(
                        "Cannot drop mesh: no scene loaded. Press 'T' or drop a scene file first."
                    );
                    return;
                }

                let world_position = self.screen_to_world_position(screen_position);
                log::info!("Dropping mesh {:?} at {:?}", path, world_position);

                let command = Box::new(AddAssetToSceneCommand::new(
                    path.clone(),
                    DroppedAssetKind::Mesh,
                    world_position,
                ));

                if self.execute_command(command) {
                    self.sync_hierarchy_tree();
                    self.sync_inspector_panel();
                    log::info!("Created mesh entity from: {:?}", path);
                } else {
                    log::error!("Failed to create mesh entity from: {:?}", path);
                }
            }

            // Textures: Not useful in 3D viewport
            AssetType::Png | AssetType::Jpg => {
                log::debug!("Texture drops not supported in 3D viewport");
            }

            // Other types: Not droppable
            _ => {
                log::debug!("Asset type {:?} cannot be dropped to viewport", asset_type);
            }
        }
    }

    /// Converts a screen position to a world position for entity placement.
    ///
    /// This casts a ray from the camera through the screen point and intersects it
    /// with the ground plane (Y=0). If the ray doesn't hit the ground plane (camera
    /// looking up), it places the entity at a fixed distance from the camera.
    fn screen_to_world_position(&self, screen_pos: glam::Vec2) -> [f32; 3] {
        // Get viewport bounds
        let viewport_bounds = match self.find_viewport_bounds() {
            Some(bounds) => bounds,
            None => return [0.0, 0.0, 0.0],
        };

        // Calculate position relative to viewport
        let viewport_x = screen_pos.x - viewport_bounds.x;
        let viewport_y = screen_pos.y - viewport_bounds.y;

        // Get view-projection matrix from camera
        let (view_proj, camera_pos) = match &self.viewport {
            Some(viewport) => {
                let aspect = viewport_bounds.width / viewport_bounds.height.max(1.0);
                (
                    viewport.camera().view_projection_matrix(aspect),
                    viewport.camera().position(),
                )
            }
            None => return [0.0, 0.0, 0.0],
        };

        // Create ray from screen position
        let ray = picking::screen_to_ray(
            viewport_x,
            viewport_y,
            viewport_bounds.width,
            viewport_bounds.height,
            view_proj,
        );

        // Try to intersect with the ground plane (Y = 0)
        // Ray-plane intersection: t = (plane_d - dot(plane_n, ray_origin)) / dot(plane_n, ray_dir)
        let plane_normal = glam::Vec3::Y;
        let plane_d = 0.0; // Y = 0 plane

        let denom = plane_normal.dot(ray.direction);
        if denom.abs() > 1e-6 {
            let t = (plane_d - plane_normal.dot(ray.origin)) / denom;
            if t > 0.0 && t < 100.0 {
                // Reasonable range
                let hit_point = ray.origin + ray.direction * t;
                return [hit_point.x, hit_point.y, hit_point.z];
            }
        }

        // Fallback: place at a fixed distance in front of the camera
        let default_distance = 5.0;
        let position = camera_pos + ray.direction.normalize() * default_distance;
        [position.x, position.y, position.z]
    }

    /// Draws the menu bar dropdown overlay on top of all UI elements.
    ///
    /// This populates the separate overlay_draw_list which gets rendered
    /// after the main UI to ensure menus appear on top of everything.
    pub(crate) fn draw_menu_bar_overlay(&mut self) {
        use vibe_ui::draw::DrawContext;
        use vibe_ui::widgets::menu::MenuBar;

        // Clear the overlay draw list
        self.overlay_draw_list.clear();

        let menu_bar_handle = match self.menu_bar {
            Some(h) => h,
            None => return,
        };

        // Draw menu overlay to the separate overlay draw list
        let theme = self.ui.theme().clone();
        if let Some(menu_bar) = self.ui.get::<MenuBar>(menu_bar_handle) {
            if menu_bar.is_menu_open() {
                let mut ctx = DrawContext::new(&mut self.overlay_draw_list, &theme);
                menu_bar.draw_overlay(&mut ctx);
            }
        }
    }

    /// Returns a reference to the overlay draw list.
    pub(crate) fn overlay_draw_list(&self) -> &vibe_ui::draw::DrawList {
        &self.overlay_draw_list
    }

    /// Handles menu events directly (for dropdown interaction).
    ///
    /// Returns true if the event was handled by the menu system.
    pub(crate) fn handle_menu_event(&mut self, event: &vibe_ui::event::UiEvent) -> bool {
        use vibe_ui::event::{ButtonState, MouseButton, UiEvent};
        use vibe_ui::widgets::menu::MenuBar;

        let menu_bar_handle = match self.menu_bar {
            Some(h) => h,
            None => return false,
        };

        // Check if a menu is open
        let is_menu_open = if let Some(menu_bar) = self.ui.get::<MenuBar>(menu_bar_handle) {
            menu_bar.is_menu_open()
        } else {
            return false;
        };

        if !is_menu_open {
            return false;
        }

        // Get theme and menu bar rect for calculations
        let theme = self.ui.theme().clone();
        let font_size = theme.font_size;

        let (menu_bar_rect, active_idx, dropdown_pos, _dropdown_rect) = {
            if let Some(menu_bar) = self.ui.get::<MenuBar>(menu_bar_handle) {
                let rect = menu_bar.base().rect;
                let active_idx = menu_bar.active_menu();

                if let Some(idx) = active_idx {
                    // Calculate dropdown position
                    let char_width = font_size * 0.6;
                    let mut dropdown_x = menu_bar.title_spacing();
                    for (i, (title, _)) in menu_bar.menus().iter().enumerate() {
                        if i == idx {
                            break;
                        }
                        let title_width =
                            title.len() as f32 * char_width + menu_bar.title_padding() * 2.0;
                        dropdown_x += title_width + menu_bar.title_spacing();
                    }
                    let pos = glam::Vec2::new(rect.x + dropdown_x, rect.y + menu_bar.bar_height());

                    // Get dropdown rect
                    let dropdown_rect = menu_bar
                        .menus()
                        .get(idx)
                        .map(|(_, menu)| menu.dropdown_rect_at(pos, font_size));

                    (rect, Some(idx), Some(pos), dropdown_rect)
                } else {
                    (rect, None, None, None)
                }
            } else {
                return false;
            }
        };

        match event {
            UiEvent::MouseMove { position: _ } => {
                // Forward hover to dropdown menu
                if let (Some(idx), Some(pos)) = (active_idx, dropdown_pos) {
                    if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
                        if let Some((_, menu)) = menu_bar.menus_mut().get_mut(idx) {
                            menu.handle_event_at(event, pos, &theme);
                        }
                    }
                }
                false // Don't consume move events - let UI also handle them
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                // Always forward click to menu if one is open - let it handle submenu clicks too
                if let (Some(idx), Some(pos)) = (active_idx, dropdown_pos) {
                    if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
                        if let Some((_, menu)) = menu_bar.menus_mut().get_mut(idx) {
                            if menu.handle_event_at(event, pos, &theme) {
                                // Menu item clicked (including submenu items) - close menu
                                menu_bar.close_menu();
                                return true;
                            }
                        }
                    }
                }

                // Check if click is in menu bar
                if menu_bar_rect.contains(*position) {
                    // Let the normal UI handle menu bar clicks
                    return false;
                }

                // Click outside menu dropdown and submenu - close menu
                if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
                    menu_bar.close_menu();
                }
                true // Consume the event
            }

            _ => false,
        }
    }

    /// Draws the drag overlay when an asset is being dragged.
    ///
    /// This renders a visual preview of the dragged asset at the cursor position.
    pub(crate) fn draw_drag_overlay(&mut self) {
        // Get drag state from asset browser
        let drag_info = if let Some(handle) = self.asset_browser {
            if let Some(browser) = self.ui.get::<AssetBrowser>(handle) {
                browser
                    .drag_state()
                    .map(|state| (state.name.clone(), state.asset_type, state.current_position))
            } else {
                None
            }
        } else {
            None
        };

        // If dragging, draw overlay
        if let Some((name, asset_type, position)) = drag_info {
            // Check viewport before borrowing draw_list mutably
            let is_over_viewport = self.is_point_in_viewport(position);

            let draw_list = self.ui.draw_list_mut();

            // Draw semi-transparent background
            let overlay_width = 150.0;
            let overlay_height = 24.0;
            let padding = 8.0;

            // Position overlay to the right and below cursor
            let overlay_x = position.x + 12.0;
            let overlay_y = position.y + 12.0;

            let overlay_rect = Rect::new(overlay_x, overlay_y, overlay_width, overlay_height);

            // Background with shadow effect
            let shadow_rect = Rect::new(
                overlay_x + 2.0,
                overlay_y + 2.0,
                overlay_width,
                overlay_height,
            );
            draw_list.rounded_rect(shadow_rect, Color::from_rgba8(0, 0, 0, 80), 4.0);

            // Main background
            draw_list.rounded_rect(overlay_rect, Color::from_rgba8(60, 60, 60, 230), 4.0);

            // Border
            draw_list.rounded_rect_outline(
                overlay_rect,
                Color::from_rgba8(100, 100, 100, 255),
                1.0,
                4.0,
            );

            // Icon
            let icon = asset_type.icon();
            draw_list.text(
                icon,
                glam::Vec2::new(overlay_x + padding, overlay_y + 4.0),
                14.0,
                Color::WHITE,
            );

            // Asset name (truncate if too long)
            let display_name = if name.len() > 15 {
                format!("{}...", &name[..12])
            } else {
                name
            };
            draw_list.text(
                display_name,
                glam::Vec2::new(overlay_x + padding + 20.0, overlay_y + 5.0),
                12.0,
                Color::WHITE,
            );

            // Draw drop indicator if over viewport
            if is_over_viewport {
                let indicator_size = 8.0;
                let indicator_rect = Rect::new(
                    overlay_x + overlay_width - indicator_size - 4.0,
                    overlay_y + (overlay_height - indicator_size) / 2.0,
                    indicator_size,
                    indicator_size,
                );

                // Green for droppable types (scenes, meshes), red for non-droppable (textures)
                let indicator_color = match asset_type {
                    AssetType::VibeScene | AssetType::Gltf | AssetType::Glb => {
                        Color::from_rgba8(80, 200, 80, 255) // Green
                    }
                    _ => Color::from_rgba8(200, 80, 80, 255), // Red
                };
                draw_list.rounded_rect(indicator_rect, indicator_color, 4.0);
            }
        }
    }

    /// Draws a "No Scene" overlay in the viewport when no scene is loaded.
    ///
    /// This helps users understand they need to create or open a scene first.
    pub(crate) fn draw_no_scene_overlay(&mut self) {
        // Only show if no scene is loaded
        if self.state.scene().is_some() {
            return;
        }

        // Get viewport bounds
        let viewport_bounds = self.find_viewport_bounds();
        let bounds = match viewport_bounds {
            Some(b) => b,
            None => return,
        };

        // Draw to the main UI draw list
        let draw_list = self.ui.draw_list_mut();

        // Semi-transparent dark overlay over the viewport
        let overlay_color = Color::from_rgba8(30, 30, 30, 200);
        draw_list.rect(bounds, overlay_color);

        // Calculate center position for text
        let center_x = bounds.x + bounds.width / 2.0;
        let center_y = bounds.y + bounds.height / 2.0;

        // Draw "No Scene" title
        let title = "No Scene Loaded";
        let title_width = title.len() as f32 * 10.0; // Approximate width
        draw_list.text(
            title,
            glam::Vec2::new(center_x - title_width / 2.0, center_y - 30.0),
            18.0,
            Color::from_rgba8(180, 180, 180, 255),
        );

        // Draw instructions
        let instruction = "File > New  or  Ctrl+N";
        let instruction_width = instruction.len() as f32 * 7.0;
        draw_list.text(
            instruction,
            glam::Vec2::new(center_x - instruction_width / 2.0, center_y + 5.0),
            14.0,
            Color::from_rgba8(140, 140, 140, 255),
        );
    }

    /// Handles events from the context menu widget.
    ///
    /// This should be called each frame to process menu item selections.
    pub(crate) fn handle_context_menu_events(&mut self) {
        use vibe_ui::widgets::menu::Menu;

        let menu_handle = match self.context_menu_widget {
            Some(handle) => handle,
            None => return,
        };

        // Take events from the menu widget
        let events = if let Some(menu) = self.ui.get_mut::<Menu>(menu_handle) {
            menu.take_events()
        } else {
            return;
        };

        // Process events
        for event in events {
            log::debug!("Context menu item selected: {}", event.item_id);
            self.handle_context_menu_selection(&event.item_id);
        }
    }

    /// Forwards mouse events to the context menu for submenu handling.
    ///
    /// Returns true if the event was consumed (menu item clicked).
    pub(crate) fn forward_context_menu_event(&mut self, event: &UiEvent) -> bool {
        use vibe_ui::widgets::menu::Menu;

        let menu_handle = match self.context_menu_widget {
            Some(handle) => handle,
            None => return false,
        };

        if !self.context_menu.is_open() {
            return false;
        }

        // Get theme first to avoid borrow issues
        let theme = self.ui.theme().clone();
        let mouse_position = self.mouse_position;

        // Forward the event to the menu widget for submenu handling
        if let Some(menu) = self.ui.get_mut::<Menu>(menu_handle) {
            use vibe_ui::event::EventResponse;
            use vibe_ui::widget::EventContext;

            // Create a minimal event context
            let mut ctx = EventContext {
                target: menu_handle,
                focus: None,
                hover: Some(menu_handle),
                dragging: false,
                drag_start: None,
                mouse_position,
                theme: &theme,
            };

            let response = menu.handle_event(&mut ctx, event);

            // Check if menu generated any events (item was clicked)
            if !menu.pending_events().is_empty() {
                log::debug!(
                    "Context menu generated {} events",
                    menu.pending_events().len()
                );
                for evt in menu.pending_events() {
                    log::debug!("  Event item_id: {}", evt.item_id);
                }
                return true;
            }

            matches!(response, EventResponse::Handled)
        } else {
            false
        }
    }

    // =========================================================================
    // Dialog system integration
    // =========================================================================

    /// Updates the dialog manager's screen size.
    pub(crate) fn update_dialog_screen_size(&mut self) {
        let size = self.ui.size();
        self.dialog_manager.set_screen_size(size);
    }

    /// Handles events for active dialogs.
    /// Returns true if the event was consumed by a dialog.
    pub(crate) fn handle_dialog_event(&mut self, event: &vibe_ui::event::UiEvent) -> bool {
        self.dialog_manager.handle_event(event, &mut self.ui)
    }

    /// Draws the active dialog overlay.
    pub(crate) fn draw_dialog_overlay(&mut self) {
        use vibe_ui::draw::DrawContext;
        use vibe_ui::widgets::Dialog;

        if let Some(active) = self.dialog_manager.active_dialog() {
            let theme = self.ui.theme().clone();
            let screen_size = self.ui.size();
            let mut ctx = DrawContext::new(&mut self.overlay_draw_list, &theme);

            if let Some(dialog) = self.ui.get::<Dialog>(active) {
                dialog.draw_overlay(&mut ctx, screen_size);
            }
        }
    }

    /// Returns true if a dialog is currently open.
    pub(crate) fn has_active_dialog(&self) -> bool {
        self.dialog_manager.has_active_dialog()
            || self.create_project_dialog.is_visible()
            || self.project_browser.is_visible()
    }

    // ========================================
    // Project Dialog Operations
    // ========================================

    /// Shows the Create Project dialog.
    pub(crate) fn show_create_project_dialog(&mut self) {
        let screen_size = self.ui.size();
        self.create_project_dialog.show_centered(screen_size);
    }

    /// Shows the Open Project dialog (Project Browser).
    ///
    /// This will show a project browser dialog allowing the user to select
    /// an existing project to open, or create a new one.
    pub(crate) fn show_open_project_dialog(&mut self) {
        self.show_project_browser();
    }

    /// Handles events for the Create Project dialog.
    /// Returns true if the event was consumed.
    pub(crate) fn handle_create_project_event(&mut self, event: &vibe_ui::event::UiEvent) -> bool {
        if !self.create_project_dialog.is_visible() {
            return false;
        }

        let screen_size = self.ui.size();
        let theme = self.ui.theme().clone();
        self.create_project_dialog
            .handle_event(event, screen_size, &theme)
    }

    /// Draws the Create Project dialog overlay.
    pub(crate) fn draw_create_project_dialog(&mut self) {
        use vibe_ui::draw::DrawContext;

        if !self.create_project_dialog.is_visible() {
            return;
        }

        let theme = self.ui.theme().clone();
        let screen_size = self.ui.size();
        let mut ctx = DrawContext::new(&mut self.overlay_draw_list, &theme);
        self.create_project_dialog
            .draw_overlay(&mut ctx, screen_size);
    }

    /// Checks for Create Project dialog results and handles them.
    ///
    /// When the user confirms the Create Project dialog, this method:
    /// 1. Creates the project directory structure
    /// 2. Initializes vibe.project.toml
    /// 3. Sets the project as current
    /// 4. Updates the asset browser to show project content
    /// 5. Creates a new empty scene
    pub(crate) fn check_create_project_result(&mut self) {
        let Some(result) = self.create_project_dialog.take_result() else {
            return;
        };

        log::info!(
            "Create Project: name='{}', path='{}'",
            result.name,
            result.path
        );

        // Build the full project path
        let project_path = std::path::PathBuf::from(&result.path).join(&result.name);

        // Create the project
        match ProjectState::create(&project_path, &result.name) {
            Ok(project) => {
                let project_name = project.name().to_string();

                // Update recent projects
                self.recent_projects
                    .add_project(project_name.clone(), project_path.clone());
                self.save_recent_projects();

                // Update preferences with last project path
                self.preferences.project.last_project_path = Some(project_path.clone());
                if let Err(e) = self.preferences.save() {
                    log::warn!("Failed to save preferences after creating project: {e}");
                }

                // Store the project state
                self.current_project = Some(project);

                // Initialize asset registry (will be empty for new project)
                self.initialize_asset_registry();

                // Update asset browser to show project content
                self.update_asset_browser_for_project();

                // Update the window title
                self.update_window_title();

                // Create a new empty scene
                self.new_scene();

                // Log to console
                self.log_to_console(
                    crate::panels::LogLevel::Info,
                    &format!(
                        "Created project '{}' at {}",
                        project_name,
                        project_path.display()
                    ),
                );

                log::info!("Project created successfully: {}", project_path.display());
            }
            Err(e) => {
                log::error!("Failed to create project: {e}");
                self.log_to_console(
                    crate::panels::LogLevel::Error,
                    &format!("Failed to create project: {e}"),
                );
            }
        }
    }
}
