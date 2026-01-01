//! Panel state synchronization.
//!
//! This module handles synchronizing state between the editor and UI panels:
//! - Hierarchy tree ↔ scene entities
//! - Inspector ↔ selected entity properties
//! - Event handling for panel widgets

use std::collections::HashMap;
use uuid::Uuid;
use vibe_ui::prelude::*;
use vibe_ui::widgets::{PropertyEvent, TreeEvent};

use crate::gizmo::GizmoMode;
use crate::panels::{AssetBrowser, AssetBrowserEvent, ConsolePanel, ConsolePanelEvent};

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
    pub(crate) fn sync_inspector_panel(&mut self) {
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
                    // Check if it's a scene file and open it
                    if let Some(ext) = path.extension() {
                        if ext == "scene" || ext == "json" {
                            log::info!("TODO: Load scene file: {:?}", path);
                            // Scene loading would go here once implemented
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
                    // TODO: Check if dropped on viewport and create entity
                }
                AssetBrowserEvent::DragCancelled => {
                    log::debug!("Asset drag cancelled");
                }
            }
        }
    }

    /// Polls the thumbnail cache for background thumbnail loading.
    ///
    /// This should be called each frame to process completed thumbnail generations.
    pub(crate) fn poll_thumbnail_cache(&mut self) {
        // Poll for ready thumbnails (updates internal cache)
        self.thumbnail_cache.poll();
    }
}
