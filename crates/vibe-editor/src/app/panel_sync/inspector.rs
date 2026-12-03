//! Inspector panel synchronization and property grid event handling.

use crate::panels::AssetType;
use vibe_ui::prelude::*;
use vibe_ui::widgets::PropertyEvent;

use super::super::EditorApp;

impl EditorApp {
    /// Synchronizes the inspector panel with the currently selected entity or asset.
    ///
    /// This method updates the `PropertyGrid` to show either:
    /// - Asset properties when an asset is selected in the asset browser
    /// - Entity properties when an entity is selected in the hierarchy
    /// - A summary message when multiple entities are selected
    ///
    /// Asset and entity selection are mutually exclusive.
    pub(crate) fn sync_inspector_panel(&mut self) {
        let property_grid_handle = match self.property_grid {
            Some(handle) => handle,
            None => return,
        };

        // Check if an asset is selected - asset takes priority for inspector display
        if let Some(asset_path) = &self.session.selected_asset_path {
            let sections = self.build_asset_inspector_sections(asset_path.clone());
            if let Some(grid) = self.ui.get_mut::<PropertyGrid>(property_grid_handle) {
                grid.sections = sections;
            }
            return;
        }

        let selection = self.active_selection();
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
        } else if let (Some(entity_id), Some(scene)) = (selected_entity_id, self.active_scene()) {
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
                                        let x = arr
                                            .first()
                                            .and_then(serde_json::Value::as_f64)
                                            .unwrap_or(0.0)
                                            as f32;
                                        let y = arr
                                            .get(1)
                                            .and_then(serde_json::Value::as_f64)
                                            .unwrap_or(0.0)
                                            as f32;
                                        let z = arr
                                            .get(2)
                                            .and_then(serde_json::Value::as_f64)
                                            .unwrap_or(0.0)
                                            as f32;
                                        PropertyValue::Vec3([x, y, z])
                                    }
                                    serde_json::Value::Array(arr) if arr.len() == 4 => {
                                        // Likely a Color
                                        let r = arr
                                            .first()
                                            .and_then(serde_json::Value::as_f64)
                                            .unwrap_or(0.0)
                                            as f32;
                                        let g = arr
                                            .get(1)
                                            .and_then(serde_json::Value::as_f64)
                                            .unwrap_or(0.0)
                                            as f32;
                                        let b = arr
                                            .get(2)
                                            .and_then(serde_json::Value::as_f64)
                                            .unwrap_or(0.0)
                                            as f32;
                                        let a = arr
                                            .get(3)
                                            .and_then(serde_json::Value::as_f64)
                                            .unwrap_or(1.0)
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
                        self.handle_entity_property_change(&name, value, entity_id);
                    } else if section == "Transform" {
                        self.handle_transform_property_change(&name, value, entity_id);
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

    /// Handles changes to entity properties (name, enabled).
    fn handle_entity_property_change(
        &mut self,
        name: &str,
        value: PropertyValue,
        entity_id: uuid::Uuid,
    ) {
        match name {
            "Name" => {
                if let PropertyValue::String(new_name) = value {
                    // Get old name first for undo support
                    let old_name = self
                        .active_scene()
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
                    if let Some(scene) = self.active_scene_mut() {
                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                            entity.enabled = enabled;
                            self.mark_active_scene_dirty();
                            self.update_window_title();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Handles changes to transform properties (position, rotation, scale).
    fn handle_transform_property_change(
        &mut self,
        name: &str,
        value: PropertyValue,
        entity_id: uuid::Uuid,
    ) {
        match name {
            "Position" => {
                if let PropertyValue::Vec3(pos) = value {
                    if let Some(scene) = self.active_scene_mut() {
                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                            entity.transform.position = glam::Vec3::new(pos[0], pos[1], pos[2]);
                            self.mark_active_scene_dirty();
                            self.update_window_title();
                        }
                    }
                }
            }
            "Rotation" => {
                if let PropertyValue::Vec3(rot_degrees) = value {
                    if let Some(scene) = self.active_scene_mut() {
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
                            self.mark_active_scene_dirty();
                            self.update_window_title();
                        }
                    }
                }
            }
            "Scale" => {
                if let PropertyValue::Vec3(scale) = value {
                    if let Some(scene) = self.active_scene_mut() {
                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                            entity.transform.scale = glam::Vec3::new(scale[0], scale[1], scale[2]);
                            self.mark_active_scene_dirty();
                            self.update_window_title();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Builds property sections for displaying asset information in the inspector.
    ///
    /// This shows asset metadata including GUID, source path, and asset type.
    /// All properties are read-only since they are derived from the asset registry.
    fn build_asset_inspector_sections(
        &self,
        asset_path: std::path::PathBuf,
    ) -> Vec<PropertySection> {
        // Determine asset type from extension
        let asset_type = asset_path
            .extension()
            .and_then(|ext| ext.to_str())
            .map_or(AssetType::Unknown, AssetType::from_extension);

        // Get the display path (relative to project content directory if possible)
        let display_path = if let Some(project) = &self.session.project {
            // Try to make path relative to project content directory
            if let Some(content_dir) = project.paths.primary_content_dir() {
                asset_path.strip_prefix(content_dir).map_or_else(
                    |_| asset_path.to_string_lossy().to_string(),
                    |p| p.to_string_lossy().to_string(),
                )
            } else {
                asset_path.strip_prefix(&project.root).map_or_else(
                    |_| asset_path.to_string_lossy().to_string(),
                    |p| p.to_string_lossy().to_string(),
                )
            }
        } else {
            asset_path.to_string_lossy().to_string()
        };

        // Try to look up GUID from asset registry
        let guid_string = if let Some(registry) = &self.session.asset_registry {
            // Look up by the relative path stored in the registry
            registry.get_by_path(&display_path).map_or_else(
                || "Not in registry".to_string(),
                |entry| entry.guid.to_string(),
            )
        } else {
            "No registry loaded".to_string()
        };

        // Build the Asset section
        let asset_section = PropertySection::new("Asset")
            .with_expanded(true)
            .with_property(
                Property::new("GUID", PropertyValue::String(guid_string)).with_readonly(true),
            )
            .with_property(
                Property::new("Source Path", PropertyValue::String(display_path))
                    .with_readonly(true),
            )
            .with_property(
                Property::new(
                    "Asset Type",
                    PropertyValue::String(asset_type.display_name().to_string()),
                )
                .with_readonly(true),
            );

        vec![asset_section]
    }
}
